//! 服务端插件系统：扫描 + 常驻服务（daemon）管理。
//!
//! 目录优先级：`PUSA_EXTENSIONS_DIR` > `<data_dir>/extensions`。
//! Docker 部署把宿主机 `~/.local/share/pusa/extensions` 挂到 `<data_dir>/extensions`。

use base64::Engine as _;
use protocol::LocalPluginDto;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::{info, warn};

/// manifest.json 完整字段（内部解析用）。
#[derive(Debug, Default, Clone, Deserialize)]
pub(crate) struct InternalManifest {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub language: String,
    #[serde(default)]
    pub homepage: String,
    #[serde(default)]
    pub icon: String,
    // —— daemon 相关 ——
    #[serde(default)]
    pub can_daemon: bool,
    #[serde(default)]
    pub daemon_port: Option<u16>,
    #[serde(default)]
    pub entry: String,          // 入口脚本，如 "pcb_panel/panelizer.py"
    #[serde(default)]
    pub runtime: String,        // 解释器，如 "python3"
    #[serde(default)]
    pub daemon_args: Vec<String>, // daemon 启动参数
    // 下面两个字段只做 manifest 解析与文档化，暂未被服务端消费（健康检查在 UI 侧轮询）。
    #[allow(dead_code)]
    #[serde(default)]
    pub health_check: String,   // 健康检查 URL，如 "http://127.0.0.1:18270/health"
    #[allow(dead_code)]
    #[serde(default)]
    pub icon_url: String,
    /// 经 Pusa 同源代理访问的内部服务声明。
    #[serde(default)]
    pub access: Option<PluginAccessManifest>,
    /// 插件暴露 MCP 工具的声明（通过插件代理的 JSON-RPC 端点）。
    #[serde(default)]
    pub mcp: Option<PluginMcpManifest>,
}

/// 插件暴露 MCP 工具的声明（通过插件代理的 JSON-RPC 端点）。
#[derive(Debug, Default, Clone, Deserialize)]
pub(crate) struct PluginMcpManifest {
    #[serde(default)]
    pub enabled: bool,
    /// 相对插件代理根的路径，如 `mcp`。
    #[serde(default = "default_mcp_path")]
    pub path: String,
    /// 工具对所有登录用户可用；false 时沿用 access.roles。
    #[serde(default)]
    pub allow_all_users: bool,
}

fn default_mcp_path() -> String {
    "mcp".to_string()
}

/// manifest 中 `access` 字段。
#[derive(Debug, Default, Clone, Deserialize)]
pub(crate) struct PluginAccessManifest {
    /// 目前只支持 `pusa_proxy`。
    #[serde(default)]
    pub mode: String,
    /// `host:port`，host 必须在 PUSA_PLUGIN_UPSTREAM_HOSTS 白名单内。
    #[serde(default)]
    pub upstream: String,
    /// 必须为 false：插件不允许不经 Pusa 直接对外访问。
    #[serde(default)]
    pub public: bool,
    /// `admin` 表示仅管理员可访问；空表示所有登录用户。
    #[serde(default)]
    pub roles: Vec<String>,
}

/// 校验后的插件代理配置。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PluginAccess {
    pub id: String,
    pub base_path: String,
    pub upstream: String,
    pub admin_only: bool,
    pub mcp_enabled: bool,
    pub mcp_path: String,
    pub mcp_allow_all_users: bool,
}

#[derive(Debug, Default, Deserialize)]
struct VscodePackage {
    #[serde(default)]
    name: String,
    #[serde(default)]
    display_name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    publisher: String,
    #[serde(default)]
    icon: String,
}

fn nonempty(value: String) -> Option<String> {
    let value = value.trim().to_string();
    (!value.is_empty()).then_some(value)
}

pub(crate) fn read_full_manifest(dir: &Path) -> Option<InternalManifest> {
    let raw = fs::read_to_string(dir.join("manifest.json")).ok()?;
    serde_json::from_str(&raw).ok()
}

fn valid_plugin_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn allowed_upstream_hosts() -> HashSet<String> {
    std::env::var("PUSA_PLUGIN_UPSTREAM_HOSTS")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

/// 插件服务凭证：仅标识插件，不携带用户身份。
/// 格式：`PUSA_PLUGIN_SERVICE_TOKENS=plugin-id:token,plugin-id2:token2`
pub(crate) fn plugin_service_token(plugin_id: &str) -> Option<String> {
    if !valid_plugin_id(plugin_id) {
        return None;
    }
    std::env::var("PUSA_PLUGIN_SERVICE_TOKENS")
        .ok()?
        .split(',')
        .filter_map(|kv| kv.split_once(':'))
        .find(|(id, _)| *id == plugin_id)
        .map(|(_, token)| token.trim().to_string())
        .filter(|token| !token.is_empty())
}

fn split_upstream(raw: &str) -> Option<(String, u16)> {
    if raw.contains("://") || raw.contains('/') {
        return None;
    }
    let (host, port) = raw.rsplit_once(':')?;
    if host.is_empty()
        || !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
    {
        return None;
    }
    let port: u16 = port.parse().ok()?;
    (port > 0).then(|| (host.to_string(), port))
}

fn access_from_manifest(plugin_id: &str, m: &InternalManifest) -> Option<PluginAccess> {
    let a = m.access.as_ref()?;
    if !valid_plugin_id(plugin_id) || a.mode != "pusa_proxy" || a.public {
        return None;
    }
    let (host, port) = split_upstream(&a.upstream)?;
    if !allowed_upstream_hosts().contains(&host) {
        return None;
    }
    Some(PluginAccess {
        id: plugin_id.to_string(),
        base_path: format!("/v1/plugins/{plugin_id}/ui"),
        upstream: format!("{host}:{port}"),
        admin_only: a.roles.iter().any(|r| r == "admin"),
        mcp_enabled: m.mcp.as_ref().is_some_and(|x| x.enabled),
        mcp_path: m
            .mcp
            .as_ref()
            .map(|x| {
                let p = x.path.trim().trim_matches('/');
                if p.is_empty() {
                    "mcp".to_string()
                } else {
                    p.to_string()
                }
            })
            .unwrap_or_else(|| "mcp".to_string()),
        mcp_allow_all_users: m.mcp.as_ref().is_some_and(|x| x.allow_all_users),
    })
}

/// 按插件 id 读取并校验代理配置；未声明或配置不合法时返回 None。
pub(crate) fn plugin_access(root: &Path, plugin_id: &str) -> Option<PluginAccess> {
    let dir = resolve_plugin_dir(root, plugin_id).ok()?;
    let manifest = read_full_manifest(&dir)?;
    access_from_manifest(plugin_id, &manifest)
}

fn mcp_function_name(plugin_id: &str, tool: &str) -> String {
    let clean = |s: &str| -> String {
        s.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect()
    };
    format!("mcp__{}__{}", clean(plugin_id), clean(tool))
}

/// 校验插件 MCP 可用性，返回服务配置与凭证。
fn mcp_target(root: &Path, plugin_id: &str, is_admin: bool) -> Result<(PluginAccess, String), &'static str> {
    let access = plugin_access(root, plugin_id).ok_or("unavailable")?;
    if !access.mcp_enabled {
        return Err("disabled");
    }
    if access.admin_only && !access.mcp_allow_all_users && !is_admin {
        return Err("unauthorized");
    }
    let token = plugin_service_token(plugin_id).ok_or("unauthorized")?;
    Ok((access, token))
}

fn mcp_endpoint(access: &PluginAccess) -> String {
    format!("http://{}/{}", access.upstream, access.mcp_path)
}

fn mcp_http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .no_proxy()
        .timeout(std::time::Duration::from_secs(3))
        .build()
        .map_err(|e| e.to_string())
}

/// 向插件 MCP 端点发一次 `tools/list`，并转为 core 可用的工具描述。
async fn fetch_mcp_tools(
    client: &reqwest::Client,
    plugin_id: &str,
    endpoint: &str,
    token: &str,
    user: &str,
    is_admin: bool,
    seen: &mut HashSet<String>,
) -> Result<Vec<protocol::ChatMcpToolDto>, String> {
    let resp = client
        .post(endpoint)
        .header("x-pusa-user", user)
        .header("x-pusa-roles", if is_admin { "admin" } else { "user" })
        .header("x-pusa-plugin-token", token)
        .json(&serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/list",
            "params": {}
        }))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let value = resp.json::<serde_json::Value>().await.map_err(|e| e.to_string())?;
    let tools = value
        .get("result")
        .and_then(|r| r.get("tools"))
        .and_then(|t| t.as_array())
        .ok_or_else(|| "invalid tools/list response".to_string())?;
    let mut out = Vec::new();
    for tool in tools {
        let Some(name) = tool.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        if name.is_empty() {
            continue;
        }
        let function_name = mcp_function_name(plugin_id, name);
        if !seen.insert(function_name.clone()) {
            continue;
        }
        out.push(protocol::ChatMcpToolDto {
            name: function_name,
            description: tool
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or(name)
                .to_string(),
            input_schema: tool
                .get("inputSchema")
                .cloned()
                .unwrap_or_else(|| serde_json::json!({"type": "object"})),
            plugin_id: plugin_id.to_string(),
            endpoint: endpoint.to_string(),
            tool: name.to_string(),
        });
    }
    Ok(out)
}

/// 发现当前用户可用的插件 MCP 工具，并把指定插件的工具排在最前面。
///
/// 只访问 manifest 声明的 mcp 路径，携带 server 注入的真实用户名与服务凭证；
/// 工具描述里的 endpoint / plugin_id 只回流到本进程 core，不发给浏览器。
pub(crate) async fn discover_mcp_tools_preferred(
    root: &Path,
    user: &str,
    is_admin: bool,
    preferred: Option<&str>,
) -> Vec<protocol::ChatMcpToolDto> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let Ok(client) = mcp_http_client() else {
        return Vec::new();
    };
    let mut plugins: Vec<(String, std::path::PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(manifest) = read_full_manifest(&path) else {
            continue;
        };
        let dir_id = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        let id = if manifest.id.trim().is_empty() {
            dir_id
        } else {
            manifest.id.trim().to_string()
        };
        if valid_plugin_id(&id) {
            plugins.push((id, path));
        }
    }
    plugins.sort_by_key(|(id, _)| if preferred == Some(id.as_str()) { 0 } else { 1 });

    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for (id, _) in plugins {
        let Ok((access, token)) = mcp_target(root, &id, is_admin) else {
            continue;
        };
        let endpoint = mcp_endpoint(&access);
        match fetch_mcp_tools(&client, &id, &endpoint, &token, user, is_admin, &mut seen).await {
            Ok(tools) => out.extend(tools),
            Err(e) => warn!(plugin = %id, error = %e, "discover plugin MCP tools failed"),
        }
    }
    out
}

/// 预览插件前单独读取该插件的 MCP 协议，返回给 UI 的安全摘要。
pub(crate) async fn discover_plugin_mcp_preview(
    root: &Path,
    plugin_id: &str,
    user: &str,
    is_admin: bool,
) -> protocol::PluginPreviewMcpDto {
    let (access, token) = match mcp_target(root, plugin_id, is_admin) {
        Ok(v) => v,
        Err(status) => {
            return protocol::PluginPreviewMcpDto {
                status: status.to_string(),
                ..Default::default()
            }
        }
    };
    let client = match mcp_http_client() {
        Ok(c) => c,
        Err(e) => {
            return protocol::PluginPreviewMcpDto {
                status: "unreachable".to_string(),
                message: e,
                ..Default::default()
            }
        }
    };
    let endpoint = mcp_endpoint(&access);
    let mut seen = HashSet::new();
    match fetch_mcp_tools(&client, plugin_id, &endpoint, &token, user, is_admin, &mut seen).await {
        Ok(tools) => {
            let message = if tools.is_empty() {
                "插件未声明 MCP 工具".to_string()
            } else {
                String::new()
            };
            protocol::PluginPreviewMcpDto {
                status: "ready".to_string(),
                tools: tools
                    .into_iter()
                    .map(|t| protocol::PluginPreviewToolDto {
                        name: t.name,
                        tool: t.tool,
                        description: t.description,
                        input_schema: t.input_schema,
                    })
                    .collect(),
                message,
            }
        }
        Err(e) => protocol::PluginPreviewMcpDto {
            status: "unreachable".to_string(),
            message: e,
            ..Default::default()
        },
    }
}

/// 把 manifest 里的图标读成 data URL：浏览器侧 `<img>` 无法带插件票据，
/// 走同源代理会被 401。内联返回即可在「我的扩展」里直接展示。
fn manifest_icon_url(dir: &Path, icon: String) -> Option<String> {
    let icon = icon.trim();
    if icon.is_empty() {
        return None;
    }
    if icon.starts_with("http://") || icon.starts_with("https://") || icon.starts_with("data:") {
        return Some(icon.to_string());
    }
    let file_name = Path::new(icon).file_name()?;
    let candidates = [dir.join(file_name), dir.join(icon.trim_start_matches('/'))];
    for path in candidates {
        let Ok(bytes) = fs::read(&path) else {
            continue;
        };
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let mime = match ext.as_str() {
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "gif" => "image/gif",
            "svg" => "image/svg+xml",
            "webp" => "image/webp",
            _ => "application/octet-stream",
        };
        return Some(format!(
            "data:{mime};base64,{}",
            base64::engine::general_purpose::STANDARD.encode(bytes)
        ));
    }
    None
}

fn read_manifest(dir: &Path) -> Option<LocalPluginDto> {
    let m = read_full_manifest(dir)?;
    let dirname = dir.file_name()?.to_string_lossy().into_owned();
    let id = nonempty(m.id.clone()).unwrap_or_else(|| dirname.clone());
    let proxy_url = access_from_manifest(&id, &m).map(|a| format!("{}/", a.base_path));
    Some(LocalPluginDto {
        id,
        name: nonempty(m.name.clone()).unwrap_or_else(|| dirname.clone()),
        description: m.description.trim().to_string(),
        version: nonempty(m.version),
        language: nonempty(m.language),
        homepage: m.homepage.clone(),
        icon_url: manifest_icon_url(dir, m.icon.clone()),
        can_daemon: m.can_daemon,
        daemon_port: m.daemon_port,
        proxy_url,
    })
}

fn read_vscode_package(dir: &Path) -> Option<LocalPluginDto> {
    let path = dir.join("package.json");
    if !path.is_file() {
        return None;
    }
    let raw = fs::read_to_string(&path).ok()?;
    let p: VscodePackage = serde_json::from_str(&raw).ok()?;
    let dirname = dir.file_name()?.to_str()?.to_string();
    let publisher = nonempty(p.publisher).unwrap_or_default();
    let name = nonempty(p.name).unwrap_or(dirname.clone());
    Some(LocalPluginDto {
        id: if publisher.is_empty() {
            name.clone()
        } else {
            format!("{publisher}.{name}")
        },
        name: nonempty(p.display_name).unwrap_or(name),
        description: p.description.trim().to_string(),
        version: nonempty(p.version),
        language: None,
        homepage: String::new(),
        icon_url: nonempty(p.icon).map(|icon| {
            if icon.starts_with("http") || icon.starts_with("data:") {
                icon
            } else {
                format!("/plugin-icon/{dirname}/{icon}")
            }
        }),
        can_daemon: false,
        daemon_port: None,
        proxy_url: None,
    })
}

/// 扫描插件根目录。
pub fn list_local_plugins(root: &Path) -> Vec<LocalPluginDto> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut plugins = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(dirname) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if dirname.starts_with('.') {
            continue;
        }
        let Some(plugin) = read_manifest(&path).or_else(|| read_vscode_package(&path)) else {
            continue;
        };
        if plugins.iter().any(|p: &LocalPluginDto| p.id == plugin.id) {
            continue;
        }
        plugins.push(plugin);
    }
    plugins.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    plugins
}

/// 插件根目录：显式环境变量优先，否则用数据目录下的 extensions。
pub fn extensions_root(data_root: &Path) -> PathBuf {
    std::env::var_os("PUSA_EXTENSIONS_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| data_root.join("extensions"))
}

pub fn log_scan(root: &Path, count: usize) {
    if count == 0 {
        warn!(
            dir = %root.display(),
            "扫描本地插件目录未发现插件（确认已挂载 extensions）"
        );
    }
}

// ———————————————————————— Daemon 管理 ————————————————————————

/// 单个 daemon 进程的跟踪信息。
pub struct DaemonEntry {
    pub child: Child,
    pub port: Option<u16>,
    pub started_at: u64, // unix secs
    pub log_path: PathBuf,
}

/// 服务端插件 daemon 管理器。进程保活在 Mutex<HashMap> 里。
#[derive(Clone, Default)]
pub struct PluginDaemonManager {
    entries: Arc<StdMutex<HashMap<String, DaemonEntry>>>,
}

impl PluginDaemonManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn start(
        &self,
        extensions_dir: &Path,
        plugin_id: &str,
    ) -> Result<DaemonStatus, String> {
        // 已运行 → 直接返回
        if let Some(status) = self.status(plugin_id) {
            if status.running {
                return Ok(status);
            }
        }

        // 找插件目录（按 id 匹配目录名或 manifest.id）
        let plugin_dir = resolve_plugin_dir(extensions_dir, plugin_id)?;
        let manifest = read_full_manifest(&plugin_dir)
            .ok_or_else(|| format!("「{plugin_id}」没有 manifest.json"))?;
        if !manifest.can_daemon {
            return Err(format!("「{}」未声明 can_daemon: true", manifest.name));
        }
        if manifest.entry.is_empty() {
            return Err(format!("「{}」manifest.json 缺少 entry 字段", manifest.name));
        }

        let id = nonempty(manifest.id.clone()).unwrap_or_else(|| {
            plugin_dir
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        });
        let port = manifest.daemon_port;
        let mut entries = self.entries.lock().unwrap();
        if let Some(entry) = entries.get_mut(&id) {
            if matches!(entry.child.try_wait(), Ok(None)) {
                return Ok(DaemonStatus { running: true, port: entry.port, pid: None, uptime_secs: None, health_ok: None });
            }
            entries.remove(&id);
        }

        // 解释器 + 入口
        let runtime = if manifest.runtime.is_empty() {
            "python3".to_string()
        } else {
            manifest.runtime.clone()
        };
        let entry_path = plugin_dir.join(&manifest.entry);
        if !entry_path.is_file() {
            return Err(format!(
                "入口脚本不存在：{}",
                entry_path.display()
            ));
        }

        // 日志路径：放 /tmp 下（插件源码目录可能只读挂载）
        let log_dir = std::env::temp_dir().join("pusa-daemon");
        fs::create_dir_all(&log_dir)
            .map_err(|e| format!("创建 daemon 日志目录失败：{e}"))?;
        let log_path = log_dir.join(format!("{id}.log"));

        // 拼 argv：runtime + entry + daemon_args
        let mut argv: Vec<String> = Vec::new();
        argv.push(entry_path.to_string_lossy().into_owned());
        // 过滤掉 --exit-on-stdin-eof 之类参数：daemon 管理器有自己的 stop 机制，
        // 不应让进程因 stdin EOF（我们设 stdin=null）而秒退
        for arg in manifest.daemon_args.iter() {
            if arg.contains("exit-on-stdin") || arg.contains("exit-on-eof") {
                continue;
            }
            argv.push(arg.clone());
        }

        // 打开日志文件（append）
        let log_file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .map_err(|e| format!("打开日志文件失败：{e}"))?;

        let mut cmd = Command::new(&runtime);
        cmd.args(&argv)
            .current_dir(&plugin_dir)
            .env("PUSA_PLUGIN_ID", &id)
            .env("PUSA_PLUGIN_DIR", &plugin_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::from(log_file.try_clone().map_err(|e| e.to_string())?))
            .stderr(Stdio::from(log_file.try_clone().map_err(|e| e.to_string())?));
        if let Some(p) = port {
            cmd.env("PUSA_PLUGIN_PORT", p.to_string());
        }

        // 补常见解释器路径（容器里 /usr/bin/python3 肯定有，但保险起见）
        let child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && !runtime.contains('/') => {
                let mut fallback = None;
                for p in ["/usr/bin", "/usr/local/bin"] {
                    let candidate = Path::new(p).join(&runtime);
                    if candidate.is_file() {
                        fallback = Some(candidate);
                        break;
                    }
                }
                let Some(runtime_path) = fallback else {
                    return Err(format!("找不到解释器：{runtime}（e={e}）"));
                };
                let mut cmd2 = Command::new(&runtime_path);
                cmd2.args(&argv)
                    .current_dir(&plugin_dir)
                    .env("PUSA_PLUGIN_ID", &id)
                    .env("PUSA_PLUGIN_DIR", &plugin_dir)
                    .stdin(Stdio::null())
                    .stdout(Stdio::from(log_file.try_clone().map_err(|e| e.to_string())?))
                    .stderr(Stdio::from(log_file.try_clone().map_err(|e| e.to_string())?));
                if let Some(p) = port {
                    cmd2.env("PUSA_PLUGIN_PORT", p.to_string());
                }
                cmd2.spawn().map_err(|e| format!("启动失败：{e}"))?
            }
            Err(e) => return Err(format!("启动失败：{e}")),
        };

        let started_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        info!(plugin = %id, port = port, "插件 daemon 启动");

        entries.insert(
            id.clone(),
            DaemonEntry {
                child,
                port,
                started_at,
                log_path: log_path.clone(),
            },
        );

        Ok(DaemonStatus {
            running: true,
            port,
            pid: None,
            uptime_secs: Some(0),
            health_ok: None,
        })
    }

    pub fn stop(&self, plugin_id: &str) -> Result<DaemonStatus, String> {
        let mut entries = self.entries.lock().unwrap();
        let Some(mut entry) = entries.remove(plugin_id) else {
            return Err(format!("「{plugin_id}」未运行"));
        };
        let _ = entry.child.kill();
        let _ = entry.child.wait();
        info!(plugin = %plugin_id, "插件 daemon 已停止");
        Ok(DaemonStatus {
            running: false,
            port: entry.port,
            pid: None,
            uptime_secs: None,
            health_ok: None,
        })
    }

    pub fn status(&self, plugin_id: &str) -> Option<DaemonStatus> {
        let mut entries = self.entries.lock().unwrap();
        let entry = entries.get_mut(plugin_id)?;

        // 轮询一下，看进程是否还活着
        // try_wait() 返回 Result<Option<ExitStatus>>：Ok(None)=运行中，Ok(Some)=已退出
        let exited = entry.child.try_wait();
        let running = match exited {
            Ok(None) => true,
            _ => false,
        };

        if !running {
            // 进程已退出，清理掉
            let port = entry.port;
            entries.remove(plugin_id);
            Some(DaemonStatus {
                running: false,
                port,
                pid: None,
                uptime_secs: None,
                health_ok: None,
            })
        } else {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let uptime = now.saturating_sub(entry.started_at);
            Some(DaemonStatus {
                running: true,
                port: entry.port,
                pid: None,
                uptime_secs: Some(uptime),
                health_ok: None,
            })
        }
    }

    /// 读 daemon 日志（返回最后 n 行）。
    pub fn logs(&self, plugin_id: &str, n: usize) -> Result<String, String> {
        let entries = self.entries.lock().unwrap();
        let entry = entries
            .get(plugin_id)
            .ok_or_else(|| format!("「{plugin_id}」未运行"))?;
        let file = fs::File::open(&entry.log_path)
            .map_err(|e| format!("打开日志失败：{e}"))?;
        let reader = BufReader::new(file);
        let mut lines: Vec<String> = reader
            .lines()
            .filter_map(|l| l.ok())
            .collect();
        let total = lines.len();
        let start = if total > n { total - n } else { 0 };
        Ok(lines.drain(start..).collect::<Vec<_>>().join("\n"))
    }
}

/// daemon 状态返回。
#[derive(Debug, Clone, serde::Serialize)]
pub struct DaemonStatus {
    pub running: bool,
    pub port: Option<u16>,
    pub pid: Option<u32>,
    pub uptime_secs: Option<u64>,
    pub health_ok: Option<bool>,
}

fn resolve_plugin_dir(extensions_dir: &Path, plugin_id: &str) -> Result<PathBuf, String> {
    let Ok(entries) = fs::read_dir(extensions_dir) else {
        return Err(format!("插件目录不存在：{}", extensions_dir.display()));
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        // 先匹配目录名
        if path.file_name().and_then(|s| s.to_str()) == Some(plugin_id) {
            return Ok(path);
        }
        // 再匹配 manifest.id
        if let Some(m) = read_full_manifest(&path) {
            if m.id == plugin_id {
                return Ok(path);
            }
        }
    }
    Err(format!("找不到插件：{plugin_id}"))
}
