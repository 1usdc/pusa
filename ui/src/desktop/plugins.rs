//! 扩展市场：Open VSX（VS Code 开源扩展）与内部插件；含插件常驻服务运行时。
//! 本地脚手架应用仍写入 `applications/`（首页「创建应用」等）。

use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::files::{bundled_extensions_dir, extensions_scan_dirs, user_extensions_dir, workspace_root};

const OPEN_VSX_API: &str = "https://open-vsx.org/api";
const USER_AGENT: &str = "PusaPluginMarket/0.2 (OpenVSX)";
/// 内部插件清单文件名（`extensions/{目录}/manifest.json`）。
const LOCAL_MANIFEST: &str = "manifest.json";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginItem {
    pub id: String,
    pub name: String,
    pub description: String,
    pub source: PluginSource,
    pub language: Option<String>,
    pub stars: Option<u64>,
    pub mentions: Option<u64>,
    pub homepage: String,
    /// Open VSX 下载 URL（.vsix）；本地脚手架可为空。
    pub git_url: String,
    pub installed: bool,
    /// 是否偏向语法高亮 / 语言 Grammar（用于排序与徽章）。
    pub highlight_priority: bool,
    pub version: Option<String>,
    /// Open VSX `files.icon` / `icon`，或由 namespace/name/version 拼出的图标 URL。
    pub icon_url: Option<String>,
    /// `manifest.json` 声明了 `can_daemon` 时的常驻服务信息（其余插件为 `None`）。
    pub daemon: Option<PluginDaemonSpec>,
}

/// 插件 `manifest.json` 里的常驻服务声明（前端据此渲染「启动 / 关闭」）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginDaemonSpec {
    /// 常驻服务监听的本地端口（0 表示由插件自行决定）。
    #[serde(default)]
    pub port: Option<u16>,
    /// 健康检查 URL；缺省时只按进程存活判断。
    #[serde(default)]
    pub health_check: Option<String>,
    /// 启动常驻模式时追加的参数。
    #[serde(default)]
    pub args: Vec<String>,
}

/// 常驻服务状态快照（`state` 取值：stopped / starting / running / failed）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PluginDaemonStatus {
    pub state: String,
    pub pid: Option<u32>,
    pub port: Option<u16>,
    pub message: String,
    pub log_path: String,
}

impl PluginDaemonStatus {
    pub fn stopped(log_path: &Path) -> Self {
        Self {
            state: "stopped".into(),
            pid: None,
            port: None,
            message: String::new(),
            log_path: log_path.to_string_lossy().into_owned(),
        }
    }

    pub fn is_running(&self) -> bool {
        matches!(self.state.as_str(), "running" | "starting")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginSource {
    OpenVsx,
    Local,
    /// 随 App 发布的官方内置插件（只读，不可卸载）。
    Bundled,
}

impl PluginSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OpenVsx => "openvsx",
            Self::Local => "local",
            Self::Bundled => "bundled",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::OpenVsx => "Open VSX",
            Self::Local => "本地",
            Self::Bundled => "内置",
        }
    }

    fn from_meta(raw: &str) -> Self {
        match raw.trim() {
            "openvsx" | "official" | "github" | "ai" => Self::OpenVsx,
            "bundled" => Self::Bundled,
            _ => Self::Local,
        }
    }
}

/// 解析「应用库」目录（容纳各已安装本地应用的父目录）。
///
/// - 工作区本身是 `…/applications/{app}`：返回上一级 `applications/`
/// - 工作区本身叫 `applications`（或旧名 `application`）：直接返回它
/// - 工作区下存在 `applications/`（或旧名 `application/`）：返回该目录
/// - 否则回退为 `工作区/applications`
///
/// 注意：不向上穿越到文件系统根去找 `applications/`，避免在 macOS 上误命中系统 `/Applications`。
pub fn application_root() -> PathBuf {
    let ws = workspace_root();
    resolve_application_root(&ws)
}

fn is_applications_dirname(name: &str) -> bool {
    name.eq_ignore_ascii_case("applications") || name.eq_ignore_ascii_case("application")
}

fn resolve_application_root(ws: &Path) -> PathBuf {
    if ws
        .file_name()
        .and_then(|s| s.to_str())
        .is_some_and(is_applications_dirname)
    {
        return ws.to_path_buf();
    }
    if let Some(parent) = ws.parent() {
        if parent
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(is_applications_dirname)
        {
            return parent.to_path_buf();
        }
    }
    let nested = ws.join("applications");
    if nested.is_dir() {
        return nested;
    }
    let legacy = ws.join("application");
    if legacy.is_dir() {
        return legacy;
    }
    nested
}

pub fn ensure_application_root() -> Result<PathBuf, String> {
    let root = application_root();
    fs::create_dir_all(&root).map_err(|e| format!("无法创建 applications 目录：{e}"))?;
    Ok(root)
}

/// 插件安装目标：用户插件目录（打包后唯一可写）。
pub fn ensure_extension_root() -> Result<PathBuf, String> {
    let root = user_extensions_dir();
    fs::create_dir_all(&root).map_err(|e| format!("无法创建 extensions 目录：{e}"))?;
    Ok(root)
}

/// 「我的扩展」扫描的两类根目录：用户目录优先，其次是随包内置目录。
fn plugin_scan_roots() -> Vec<(PathBuf, PluginSource)> {
    let bundled = bundled_extensions_dir();
    extensions_scan_dirs()
        .into_iter()
        .map(|dir| {
            let is_bundled = bundled
                .as_ref()
                .is_some_and(|b| same_dir(&dir, b));
            (dir, if is_bundled { PluginSource::Bundled } else { PluginSource::Local })
        })
        .collect()
}

fn same_dir(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => false,
    }
}

fn validate_plugin_id(id: &str) -> Result<String, String> {
    let id = id.trim();
    if id.is_empty() {
        return Err("插件 id 无效".into());
    }
    if id.contains('/') || id.contains('\\') || id.contains("..") {
        return Err("插件 id 非法".into());
    }
    Ok(id.to_string())
}

fn sanitize_dir_name(raw: &str) -> String {
    let trimmed = raw.trim();
    let base = trimmed
        .rsplit('/')
        .next()
        .unwrap_or(trimmed)
        .trim_end_matches(".git");
    let mut out = String::with_capacity(base.len());
    for ch in base.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' || ch == '.' {
            out.push(ch);
        } else if ch == ' ' {
            out.push('-');
        }
    }
    if out.is_empty() {
        "ext".into()
    } else {
        out
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct InstallMeta {
    id: String,
    name: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    git_url: String,
    #[serde(default)]
    homepage: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    icon_url: Option<String>,
}

fn read_install_meta(dir: &Path) -> Option<InstallMeta> {
    let path = dir.join(".pusa-plugin.json");
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

/// 内部插件清单：`extensions/{目录}/manifest.json`（由「创建插件」脚手架或手写生成）。
///
/// 新增的 `can_daemon` 等字段全部 `#[serde(default)]`，老清单不受影响。
#[derive(Clone, Debug, Default, Deserialize)]
struct LocalManifest {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    description: String,
    #[serde(default)]
    homepage: Option<String>,
    #[serde(default)]
    entry: Option<String>,
    #[serde(rename = "type", default)]
    kind: Option<String>,
    /// 运行入口类型：python3 / node / bash；缺省按 entry 后缀推断。
    #[serde(default)]
    runtime: Option<String>,
    /// 是否支持作为常驻服务启动（true 时前端展示「启动 / 关闭」）。
    #[serde(default)]
    can_daemon: bool,
    /// 常驻模式追加参数。
    #[serde(default)]
    daemon_args: Vec<String>,
    /// 常驻服务端口。
    #[serde(default)]
    daemon_port: Option<u16>,
    /// 健康检查 URL。
    #[serde(default)]
    health_check: Option<String>,
}

impl LocalManifest {
    fn daemon_spec(&self) -> Option<PluginDaemonSpec> {
        if !self.can_daemon {
            return None;
        }
        Some(PluginDaemonSpec {
            port: self.daemon_port.filter(|p| *p != 0),
            health_check: self
                .health_check
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string),
            args: self.daemon_args.clone(),
        })
    }
}

/// 读取并校验内部插件清单；只有 `id` / `name` 至少一个非空才算有效插件。
fn read_local_manifest(dir: &Path) -> Option<LocalManifest> {
    let raw = fs::read_to_string(dir.join(LOCAL_MANIFEST)).ok()?;
    let manifest: LocalManifest = serde_json::from_str(&raw).ok()?;
    let named = !manifest.id.trim().is_empty() || !manifest.name.trim().is_empty();
    let has_entry = manifest.entry.as_deref().map(str::trim).is_some_and(|s| !s.is_empty());
    if !named && !has_entry {
        return None;
    }
    Some(manifest)
}

/// 内部插件的能力标签：优先 `type`，其次按入口文件后缀推断。
fn local_manifest_label(manifest: &LocalManifest) -> Option<String> {
    if let Some(kind) = manifest.kind.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        return Some(kind.to_ascii_uppercase());
    }
    let entry = manifest.entry.as_deref().unwrap_or("").to_ascii_lowercase();
    let label = if entry.ends_with(".py") {
        "python"
    } else if entry.ends_with(".js") || entry.ends_with(".ts") {
        "node"
    } else if entry.ends_with(".sh") {
        "shell"
    } else {
        return None;
    };
    Some(label.to_string())
}

/// 内部插件缺少描述时，用 README 首行标题兜底。
fn readme_summary(dir: &Path) -> Option<String> {
    let readme = ["README.md", "readme.md", "Readme.md"]
        .iter()
        .map(|name| dir.join(name))
        .find(|path| path.is_file())?;
    let raw = fs::read_to_string(&readme).ok()?;
    let line = raw
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())?
        .trim_start_matches('#')
        .trim();
    if line.is_empty() {
        return None;
    }
    Some(line.chars().take(120).collect())
}

fn write_install_meta(target: &Path, item: &PluginItem) -> Result<(), String> {
    let meta = InstallMeta {
        id: item.id.clone(),
        name: item.name.clone(),
        source: item.source.as_str().into(),
        git_url: item.git_url.clone(),
        homepage: item.homepage.clone(),
        description: item.description.clone(),
        version: item.version.clone(),
        icon_url: item.icon_url.clone(),
    };
    let path = target.join(".pusa-plugin.json");
    let raw = serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?;
    fs::write(path, raw).map_err(|e| format!("写入安装元数据失败：{e}"))
}

/// 解析 VS Code 扩展 `package.json` 中的 `contributes.grammars` / `languages`。
///
/// 安装后写入 `.pusa-grammars.json`。编辑器在打开文件时通过
/// [`list_installed_grammar_contributes`] 取回扩展目录与贡献，再加载 tmLanguage
///（见 `shell/textmate`）。无匹配时回退 `shell/syntax.rs` 内置分词。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct GrammarContribution {
    pub language: Option<String>,
    pub scope_name: Option<String>,
    pub path: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct LanguageContribution {
    pub id: Option<String>,
    pub extensions: Vec<String>,
    pub aliases: Vec<String>,
    /// 无扩展名的文件名（如 `Dockerfile`）。旧缓存缺省为空。
    #[serde(default)]
    pub filenames: Vec<String>,
}

/// `.pusa-grammars.json` 结构版本。低于此值时重新解析 `package.json`。
const GRAMMAR_CACHE_SCHEMA: u32 = 2;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExtensionContributes {
    pub extension_id: String,
    pub grammars: Vec<GrammarContribution>,
    pub languages: Vec<LanguageContribution>,
    /// 缓存结构版本；旧文件缺省为 0，触发重新解析。
    #[serde(default)]
    pub schema: u32,
}

/// 已安装扩展目录及其语法贡献。
#[derive(Clone, Debug)]
pub struct InstalledGrammarContributes {
    pub dir: PathBuf,
    pub contributes: ExtensionContributes,
}

const GRAMMARS_CACHE: &str = ".pusa-grammars.json";

/// 从已解压扩展目录读取 `package.json` 的 contributes 摘要。
pub fn parse_extension_contributes(dir: &Path) -> Result<ExtensionContributes, String> {
    let pkg_path = dir.join("package.json");
    let raw = fs::read_to_string(&pkg_path).map_err(|e| format!("读取 package.json 失败：{e}"))?;
    let v: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| format!("解析 package.json 失败：{e}"))?;

    let publisher = v.get("publisher").and_then(|x| x.as_str()).unwrap_or("");
    let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("");
    let extension_id = if !publisher.is_empty() && !name.is_empty() {
        format!("{publisher}.{name}")
    } else {
        dir.file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown")
            .to_string()
    };

    let contributes = v
        .get("contributes")
        .cloned()
        .unwrap_or(serde_json::json!({}));
    let mut grammars = Vec::new();
    if let Some(arr) = contributes.get("grammars").and_then(|x| x.as_array()) {
        for g in arr {
            grammars.push(GrammarContribution {
                language: g
                    .get("language")
                    .and_then(|x| x.as_str())
                    .map(|s| s.to_string()),
                scope_name: g
                    .get("scopeName")
                    .and_then(|x| x.as_str())
                    .map(|s| s.to_string()),
                path: g
                    .get("path")
                    .and_then(|x| x.as_str())
                    .map(|s| s.to_string()),
            });
        }
    }
    let mut languages = Vec::new();
    if let Some(arr) = contributes.get("languages").and_then(|x| x.as_array()) {
        for lang in arr {
            let extensions = lang
                .get("extensions")
                .and_then(|x| x.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            let aliases = lang
                .get("aliases")
                .and_then(|x| x.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            let filenames = lang
                .get("filenames")
                .and_then(|x| x.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            languages.push(LanguageContribution {
                id: lang
                    .get("id")
                    .and_then(|x| x.as_str())
                    .map(|s| s.to_string()),
                extensions,
                aliases,
                filenames,
            });
        }
    }

    Ok(ExtensionContributes {
        extension_id,
        grammars,
        languages,
        schema: GRAMMAR_CACHE_SCHEMA,
    })
}

fn write_grammars_cache(dir: &Path, contributes: &ExtensionContributes) -> Result<(), String> {
    let path = dir.join(GRAMMARS_CACHE);
    let raw = serde_json::to_string_pretty(contributes).map_err(|e| e.to_string())?;
    fs::write(path, raw).map_err(|e| format!("写入语法贡献缓存失败：{e}"))
}

/// 扫描已安装扩展的 Grammar 贡献（用户目录 + 内置目录；
/// 目录内读 `.pusa-grammars.json` 或 `package.json`）。
///
/// 编辑器按返回的 `dir` 与 `grammars[].path` 加载 TextMate。
pub fn list_installed_grammar_contributes() -> Vec<InstalledGrammarContributes> {
    let mut out: Vec<InstalledGrammarContributes> = Vec::new();
    for (root, _) in plugin_scan_roots() {
        for item in list_grammar_contributes_in(&root) {
            if out
                .iter()
                .any(|existing| existing.contributes.extension_id == item.contributes.extension_id)
            {
                continue;
            }
            out.push(item);
        }
    }
    out.sort_by(|a, b| a.contributes.extension_id.cmp(&b.contributes.extension_id));
    out
}

fn list_grammar_contributes_in(root: &Path) -> Vec<InstalledGrammarContributes> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let cache = path.join(GRAMMARS_CACHE);
        if cache.is_file() {
            if let Ok(raw) = fs::read_to_string(&cache) {
                if let Ok(c) = serde_json::from_str::<ExtensionContributes>(&raw) {
                    if c.schema >= GRAMMAR_CACHE_SCHEMA {
                        out.push(InstalledGrammarContributes {
                            dir: path,
                            contributes: c,
                        });
                        continue;
                    }
                }
            }
        }
        if let Ok(c) = parse_extension_contributes(&path) {
            let _ = write_grammars_cache(&path, &c);
            out.push(InstalledGrammarContributes {
                dir: path,
                contributes: c,
            });
        }
    }
    out.sort_by(|a, b| a.contributes.extension_id.cmp(&b.contributes.extension_id));
    out
}

fn looks_like_vscode_extension(dir: &Path) -> bool {
    dir.join("package.json").is_file()
}

fn path_to_file_url(path: &Path) -> String {
    let abs = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    #[cfg(windows)]
    {
        let s = abs.to_string_lossy().replace('\\', "/");
        if s.starts_with('/') {
            format!("file://{s}")
        } else {
            format!("file:///{s}")
        }
    }
    #[cfg(not(windows))]
    {
        format!("file://{}", abs.to_string_lossy())
    }
}

/// 已安装扩展图标：优先 `package.json` 的绝对 URL，其次拼 Open VSX file URL，最后本地 `file://`。
fn package_icon_url(dir: &Path) -> Option<String> {
    let raw = fs::read_to_string(dir.join("package.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let icon_rel = v.get("icon").and_then(|x| x.as_str())?.trim();
    if icon_rel.is_empty() {
        return None;
    }
    if icon_rel.starts_with("https://") || icon_rel.starts_with("http://") {
        return Some(icon_rel.to_string());
    }
    let rel = icon_rel.trim_start_matches("./");
    let publisher = v.get("publisher").and_then(|x| x.as_str()).unwrap_or("");
    let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("");
    let version = v.get("version").and_then(|x| x.as_str()).unwrap_or("");
    if !publisher.is_empty() && !name.is_empty() && !version.is_empty() {
        return Some(format!(
            "https://open-vsx.org/api/{publisher}/{name}/{version}/file/{rel}"
        ));
    }
    let local = dir.join(rel);
    if local.is_file() {
        return Some(path_to_file_url(&local));
    }
    None
}

fn resolve_openvsx_icon(
    files_icon: Option<&str>,
    top_icon: Option<&str>,
    namespace: &str,
    name: &str,
    version: Option<&str>,
) -> Option<String> {
    let pick = |raw: Option<&str>| -> Option<String> {
        let u = raw.map(str::trim).filter(|s| !s.is_empty())?;
        if u.starts_with("https://") || u.starts_with("http://") {
            return Some(u.to_string());
        }
        let ver = version.map(str::trim).filter(|s| !s.is_empty())?;
        if namespace.is_empty() || name.is_empty() {
            return None;
        }
        let path = u.trim_start_matches("./");
        Some(format!(
            "https://open-vsx.org/api/{namespace}/{name}/{ver}/file/{path}"
        ))
    };
    pick(files_icon).or_else(|| pick(top_icon))
}

/// 目录是否是一个插件：VS Code 扩展（`package.json`）、已安装元数据（`.pusa-plugin.json`），
/// 或内部插件清单（`manifest.json`）。
fn looks_like_plugin_dir(dir: &Path) -> bool {
    looks_like_vscode_extension(dir)
        || dir.join(".pusa-plugin.json").is_file()
        || read_local_manifest(dir).is_some()
}

/// 扫描两处插件目录（用户目录 + 随包内置目录），按目录名去重（用户目录优先）。
pub fn list_installed_ids() -> Vec<String> {
    list_installed_ids_from(&plugin_scan_roots())
}

fn list_installed_ids_from(roots: &[(PathBuf, PluginSource)]) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for (root, _) in roots {
        for id in list_installed_ids_in(root) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    ids.sort();
    ids
}

fn list_installed_ids_in(root: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut ids = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if name.starts_with('.') || name.eq_ignore_ascii_case("readme.md") {
            continue;
        }
        if looks_like_plugin_dir(&path) {
            ids.push(name.to_string());
        }
    }
    ids.sort();
    ids
}

fn package_display_info(dir: &Path) -> Option<(String, String, bool)> {
    let raw = fs::read_to_string(dir.join("package.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let name = v
        .get("displayName")
        .and_then(|x| x.as_str())
        .or_else(|| v.get("name").and_then(|x| x.as_str()))
        .unwrap_or("")
        .to_string();
    let description = v
        .get("description")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let categories: Vec<String> = v
        .get("categories")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let keywords: Vec<String> = v
        .get("keywords")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let contributes = v.get("contributes");
    let has_grammar = contributes
        .and_then(|c| c.get("grammars"))
        .and_then(|g| g.as_array())
        .map(|a| !a.is_empty())
        .unwrap_or(false);
    let highlight =
        has_grammar || is_highlight_extension(&categories, &keywords, &name, &description);
    Some((name, description, highlight))
}

/// 「我的扩展」列表数据源：用户插件目录 + 随包内置插件目录。
///
/// 依次尝试 `.pusa-plugin.json`（安装元数据）→ `package.json`（VS Code 扩展）
/// → `manifest.json`（内部插件）。同名插件以用户目录版本为准（便于市场更新覆盖内置版本）。
pub fn list_installed_plugins() -> Vec<PluginItem> {
    list_installed_plugins_from(&plugin_scan_roots())
}

fn list_installed_plugins_from(roots: &[(PathBuf, PluginSource)]) -> Vec<PluginItem> {
    let mut items: Vec<PluginItem> = Vec::new();
    for (root, origin) in roots {
        for mut item in list_installed_plugins_in(root) {
            if *origin == PluginSource::Bundled {
                item.source = PluginSource::Bundled;
            }
            if items.iter().any(|existing| existing.id == item.id) {
                continue;
            }
            items.push(item);
        }
    }
    items.sort_by(|a, b| {
        b.highlight_priority
            .cmp(&a.highlight_priority)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    items
}

fn list_installed_plugins_in(root: &Path) -> Vec<PluginItem> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(dirname) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if dirname.starts_with('.') || dirname.eq_ignore_ascii_case("readme.md") {
            continue;
        }
        if !looks_like_plugin_dir(&path) {
            continue;
        }
        let id = dirname.to_string();
        let meta = read_install_meta(&path);
        let stored_icon = meta
            .as_ref()
            .and_then(|m| m.icon_url.clone().filter(|s| !s.trim().is_empty()));
        let icon_url = if stored_icon.is_some() {
            stored_icon
        } else if looks_like_vscode_extension(&path) {
            package_icon_url(&path)
        } else {
            None
        };
        let pkg = package_display_info(&path);
        let manifest = if meta.is_none() && pkg.is_none() {
            read_local_manifest(&path)
        } else {
            None
        };
        let daemon = manifest.as_ref().and_then(|m| m.daemon_spec());
        let (name, description, source, git_url, homepage, version, highlight, label) =
            if let Some(m) = meta {
                let name = if m.name.trim().is_empty() {
                    pkg.as_ref()
                        .map(|(n, _, _)| n.clone())
                        .unwrap_or_else(|| dirname.to_string())
                } else {
                    m.name
                };
                let description = if m.description.trim().is_empty() {
                    pkg.as_ref()
                        .map(|(_, d, _)| d.clone())
                        .unwrap_or_else(|| format!("extensions/{dirname}/"))
                } else {
                    m.description
                };
                let homepage = if m.homepage.trim().is_empty() {
                    format!("https://open-vsx.org/extension/{}", id.replace('.', "/"))
                } else {
                    m.homepage
                };
                let highlight = pkg.as_ref().map(|(_, _, h)| *h).unwrap_or(false);
                (
                    name,
                    description,
                    PluginSource::from_meta(&m.source),
                    m.git_url,
                    homepage,
                    m.version,
                    highlight,
                    None,
                )
            } else if let Some((name, description, highlight)) = pkg {
                (
                    if name.is_empty() {
                        dirname.to_string()
                    } else {
                        name
                    },
                    if description.is_empty() {
                        format!("extensions/{dirname}/")
                    } else {
                        description
                    },
                    PluginSource::OpenVsx,
                    String::new(),
                    format!("https://open-vsx.org/extension/{}", id.replace('.', "/")),
                    None,
                    highlight,
                    None,
                )
            } else if let Some(m) = manifest {
                let name = if m.name.trim().is_empty() {
                    dirname.to_string()
                } else {
                    m.name.clone()
                };
                let description = if m.description.trim().is_empty() {
                    readme_summary(&path).unwrap_or_else(|| format!("extensions/{dirname}/"))
                } else {
                    m.description.clone()
                };
                let homepage = m
                    .homepage
                    .as_deref()
                    .map(str::trim)
                    .filter(|h| !h.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("extensions/{dirname}/"));
                let label = local_manifest_label(&m);
                (
                    name,
                    description,
                    PluginSource::Local,
                    String::new(),
                    homepage,
                    m.version.filter(|v| !v.trim().is_empty()),
                    false,
                    label,
                )
            } else {
                (
                    dirname.to_string(),
                    format!("extensions/{dirname}/"),
                    PluginSource::Local,
                    String::new(),
                    String::new(),
                    None,
                    false,
                    None,
                )
            };
        items.push(PluginItem {
            id,
            name,
            description,
            source,
            language: if highlight {
                Some("语法高亮".into())
            } else {
                label
            },
            stars: None,
            mentions: None,
            homepage,
            git_url,
            installed: true,
            highlight_priority: highlight,
            version,
            icon_url,
            daemon,
        });
    }
    items.sort_by(|a, b| {
        b.highlight_priority
            .cmp(&a.highlight_priority)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    items
}

/// 在系统文件管理器中打开已安装扩展/应用目录。
pub fn open_installed_plugin(id: &str) -> Result<(), String> {
    let path = plugin_dir(id)?;
    #[cfg(target_os = "macos")]
    {
        let status = Command::new("open")
            .arg(&path)
            .status()
            .map_err(|e| format!("打开目录失败：{e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err("打开目录失败".into())
        }
    }
    #[cfg(target_os = "windows")]
    {
        let status = Command::new("explorer")
            .arg(&path)
            .status()
            .map_err(|e| format!("打开目录失败：{e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err("打开目录失败".into())
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let status = Command::new("xdg-open")
            .arg(&path)
            .status()
            .map_err(|e| format!("打开目录失败：{e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err("打开目录失败".into())
        }
    }
}

/// 卸载扩展：用户插件目录 → 内置插件目录（拒绝）→ `applications/`。
pub fn uninstall_plugin(id: &str) -> Result<(), String> {
    let id = validate_plugin_id(id)?;
    // 卸载前停掉常驻服务，避免残留孤儿进程。
    let _ = daemon_stop(&id);
    let mut candidates = vec![(user_extensions_dir(), "用户插件目录", true)];
    if let Some(bundled) = bundled_extensions_dir() {
        candidates.push((bundled, "内置插件目录", false));
    }
    candidates.push((application_root(), "applications", true));
    for (root, label, removable) in candidates {
        let target = root.join(&id);
        if !target.is_dir() {
            continue;
        }
        if !removable {
            return Err(format!(
                "「{id}」是随 App 发布的内置插件，不能卸载；可在用户插件目录安装同名插件覆盖。"
            ));
        }
        let canonical_root = root
            .canonicalize()
            .map_err(|e| format!("无法解析 {label} 目录：{e}"))?;
        let canonical_target = target
            .canonicalize()
            .map_err(|e| format!("无法解析插件目录：{e}"))?;
        if !canonical_target.starts_with(&canonical_root) || canonical_target == canonical_root {
            return Err(format!("拒绝卸载：路径不在 {label} 下"));
        }
        fs::remove_dir_all(&canonical_target).map_err(|e| format!("卸载失败：{e}"))?;
        return Ok(());
    }
    Err(format!("未找到已安装目录：{id}"))
}

// ---------------------------------------------------------------------------
// 插件常驻服务运行时（PluginRuntime）
//
// manifest.json 里 `can_daemon: true` 的插件可以由前端「启动 / 关闭」，
// 进程由本模块托管；状态按需查询（前端轮询 / 打开详情时拉一次）。
// 与 Open VSX 无关：Open VSX 只提供包与元信息，运行完全发生在本地。
// ---------------------------------------------------------------------------

struct DaemonProc {
    child: std::process::Child,
    pid: u32,
    port: Option<u16>,
    log_path: PathBuf,
    started_at_ms: u128,
    /// 保持 stdin 管道打开：App 进程退出时管道关闭，插件读到 EOF 可自行退出，避免孤儿进程。
    _stdin: Option<std::process::ChildStdin>,
}

static DAEMONS: LazyLock<Mutex<HashMap<String, DaemonProc>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// 最近一次异常退出的原因（进程已不在，但要让前端看到 Failed 而不是 Stopped）。
static LAST_FAILURE: LazyLock<Mutex<HashMap<String, String>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// 常驻服务的页面地址：优先取 `health_check` 的 origin，否则用 `daemon_port` 拼本地地址。
/// 插件服务页在中间栏 iframe 里应加载的地址。
///
/// 不能返回 `http://127.0.0.1:<端口>/`：dioxus-desktop 的导航处理器会把这个 URL
/// 交给系统默认浏览器并取消 WebView 内的导航，iframe 只会停在 `about:blank`。
/// 所以统一走 `pusaplugin://`，由 Rust 反向代理到插件自己的 HTTP 服务。
pub fn daemon_page_url(spec: &PluginDaemonSpec) -> Option<String> {
    daemon_service_port(spec).map(crate::desktop::plugin_service::frame_url)
}

/// 插件服务端口：优先取 `health_check` 里的端口，其次 `daemon_port`。
pub fn daemon_service_port(spec: &PluginDaemonSpec) -> Option<u16> {
    spec.health_check
        .as_deref()
        .and_then(port_from_url)
        .or(spec.port)
}

/// `http://127.0.0.1:18260/health` → `18260`。
fn port_from_url(url: &str) -> Option<u16> {
    let rest = url.trim().split_once("://").map_or(url.trim(), |(_, rest)| rest);
    let authority = rest.split('/').next().unwrap_or("");
    match authority.rsplit_once(':') {
        Some((_, port)) => port.parse::<u16>().ok(),
        None => None,
    }
}

fn daemons_lock() -> std::sync::MutexGuard<'static, HashMap<String, DaemonProc>> {
    DAEMONS.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn failures_lock() -> std::sync::MutexGuard<'static, HashMap<String, String>> {
    LAST_FAILURE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// 插件日志文件：`<用户数据目录>/plugin-logs/{id}.log`。
pub fn daemon_log_path(id: &str) -> PathBuf {
    let dir = super::files::app_data_dir().join("plugin-logs");
    let _ = fs::create_dir_all(&dir);
    dir.join(format!("{}.log", sanitize_dir_name(id)))
}

fn daemon_status_of(proc: &mut DaemonProc, state: &str) -> PluginDaemonStatus {
    let uptime = now_ms().saturating_sub(proc.started_at_ms) / 1000;
    PluginDaemonStatus {
        state: state.into(),
        pid: Some(proc.pid),
        port: proc.port,
        message: format!("PID {} · 已运行 {uptime}s", proc.pid),
        log_path: proc.log_path.to_string_lossy().into_owned(),
    }
}

/// 查询常驻服务状态；顺带回收已经退出的子进程。
pub fn daemon_status(id: &str) -> PluginDaemonStatus {
    let Ok(id) = validate_plugin_id(id) else {
        return PluginDaemonStatus::default();
    };
    let log_path = daemon_log_path(&id);

    enum Probe {
        Absent,
        Alive(PluginDaemonStatus),
        Dead(Option<i32>),
        Err(String),
    }

    let probe = {
        let mut map = daemons_lock();
        match map.get_mut(&id) {
            None => Probe::Absent,
            Some(proc) => match proc.child.try_wait() {
                Ok(None) => Probe::Alive(daemon_status_of(proc, "running")),
                Ok(Some(exit)) => Probe::Dead(exit.code()),
                Err(e) => Probe::Err(e.to_string()),
            },
        }
    };

    let log_str = || log_path.to_string_lossy().into_owned();
    match probe {
        Probe::Alive(status) => status,
        Probe::Dead(code) => {
            daemons_lock().remove(&id);
            if code == Some(0) {
                failures_lock().remove(&id);
                PluginDaemonStatus::stopped(&log_path)
            } else {
                let message = format!("进程已退出（code {}）", code.unwrap_or(-1));
                failures_lock().insert(id.clone(), message.clone());
                PluginDaemonStatus {
                    state: "failed".into(),
                    pid: None,
                    port: None,
                    message,
                    log_path: log_str(),
                }
            }
        }
        Probe::Err(e) => PluginDaemonStatus {
            state: "failed".into(),
            pid: None,
            port: None,
            message: format!("无法查询进程状态：{e}"),
            log_path: log_str(),
        },
        Probe::Absent => match failures_lock().get(&id).cloned() {
            Some(message) => PluginDaemonStatus {
                state: "failed".into(),
                pid: None,
                port: None,
                message,
                log_path: log_str(),
            },
            None => PluginDaemonStatus::stopped(&log_path),
        },
    }
}

/// 解析启动命令：显式 `runtime` 优先，其次按 `entry` 后缀推断解释器。
fn daemon_command(
    manifest: &LocalManifest,
    dir: &Path,
    args: &[String],
) -> Result<(String, Vec<String>), String> {
    let entry = manifest
        .entry
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or("manifest.json 缺少 entry，无法作为常驻服务启动")?;
    let ext = Path::new(entry)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let runtime = manifest
        .runtime
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| match ext.as_str() {
            "py" => "python3".to_string(),
            "js" | "mjs" | "cjs" => "node".to_string(),
            "sh" => "bash".to_string(),
            _ => String::new(),
        });

    let entry_path = dir.join(entry);
    if !entry_path.is_file() {
        return Err(format!("入口文件不存在：{}", entry_path.display()));
    }
    let mut argv: Vec<String> = Vec::new();
    let program = if runtime.is_empty() {
        entry_path.to_string_lossy().into_owned()
    } else {
        argv.push(entry_path.to_string_lossy().into_owned());
        runtime
    };
    argv.extend(args.iter().cloned());
    Ok((program, argv))
}

fn spawn_daemon_process(
    program: &str,
    argv: &[String],
    dir: &Path,
    id: &str,
    port: Option<u16>,
    log_path: &Path,
) -> std::io::Result<std::process::Child> {
    let log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)?;
    let mut cmd = Command::new(program);
    cmd.args(argv)
        .current_dir(dir)
        .env("PUSA_PLUGIN_ID", id)
        .env("PUSA_PLUGIN_DIR", dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::from(log.try_clone()?))
        .stderr(Stdio::from(log));
    if let Some(port) = port {
        cmd.env("PUSA_PLUGIN_PORT", port.to_string());
    }
    cmd.spawn()
}

/// 启动插件常驻服务。已在运行时直接返回当前状态。
pub async fn daemon_start(id: &str) -> Result<PluginDaemonStatus, String> {
    let id = validate_plugin_id(id)?;
    let status = daemon_status(&id);
    if status.is_running() {
        return Ok(status);
    }
    let dir = plugin_dir(&id)?;
    let manifest = read_local_manifest(&dir)
        .ok_or_else(|| format!("「{id}」没有 manifest.json，无法启动常驻服务"))?;
    let spec = manifest
        .daemon_spec()
        .ok_or_else(|| format!("「{id}」未声明 can_daemon: true"))?;
    let (program, argv) = daemon_command(&manifest, &dir, &spec.args)?;

    let log_path = daemon_log_path(&id);
    let mut log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .map_err(|e| format!("打开插件日志失败：{e}"))?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let _ = writeln!(
        log,
        "\n--- {stamp} start: {program} {} (cwd: {}) ---",
        argv.join(" "),
        dir.display()
    );

    drop(log);

    // GUI 启动的 App PATH 很短（常常没有 /opt/homebrew/bin），解释器找不到时补几个常见路径。
    let mut child = match spawn_daemon_process(&program, &argv, &dir, &id, spec.port, &log_path) {
        Ok(child) => child,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && !program.contains('/') => {
            let mut spawned = None;
            for prefix in ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"] {
                let candidate = Path::new(prefix).join(&program);
                if !candidate.is_file() {
                    continue;
                }
                if let Ok(child) = spawn_daemon_process(
                    &candidate.to_string_lossy(),
                    &argv,
                    &dir,
                    &id,
                    spec.port,
                    &log_path,
                ) {
                    spawned = Some(child);
                    break;
                }
            }
            spawned.ok_or_else(|| {
                format!("启动失败：找不到解释器 {program}（请安装或改 manifest 的 runtime）")
            })?
        }
        Err(e) => return Err(format!("启动失败：{e}（请确认系统里有可用的 {program}）")),
    };
    let pid = child.id();
    let stdin = child.stdin.take();

    // 给进程 300ms 起步窗口，立刻退出多半是入口参数或依赖问题。
    tokio::time::sleep(Duration::from_millis(300)).await;
    if let Some(exit) = child
        .try_wait()
        .map_err(|e| format!("无法查询启动结果：{e}"))?
    {
        let message = format!(
            "启动后立即退出（code {}），详见日志 {}",
            exit.code().unwrap_or(-1),
            log_path.display()
        );
        failures_lock().insert(id.clone(), message.clone());
        return Ok(PluginDaemonStatus {
            state: "failed".into(),
            pid: None,
            port: None,
            message,
            log_path: log_path.to_string_lossy().into_owned(),
        });
    }

    failures_lock().remove(&id);
    let mut proc = DaemonProc {
        child,
        pid,
        port: spec.port,
        log_path: log_path.clone(),
        started_at_ms: now_ms(),
        _stdin: stdin,
    };
    let status = daemon_status_of(&mut proc, "running");
    daemons_lock().insert(id, proc);
    Ok(status)
}

/// 关闭插件常驻服务（kill + wait）。
pub fn daemon_stop(id: &str) -> Result<PluginDaemonStatus, String> {
    let id = validate_plugin_id(id)?;
    let proc = daemons_lock().remove(&id);
    let log_path = daemon_log_path(&id);
    match proc {
        Some(mut p) => {
            let _ = p.child.kill();
            let _ = p.child.wait();
            failures_lock().remove(&id);
            Ok(PluginDaemonStatus::stopped(&log_path))
        }
        None => Ok(daemon_status(&id)),
    }
}

/// App 退出时统一回收常驻服务（供桌面端关闭流程调用）。
///
/// 当前 `desktop/src/main.rs` 没有窗口关闭钩子，进程退出时子进程通过
/// stdin 管道 EOF 自行退出；保留该入口给后续接入退出事件。
#[allow(dead_code)]
pub fn shutdown_all_daemons() {
    let drained: Vec<(String, DaemonProc)> = daemons_lock().drain().collect();
    for (_, mut proc) in drained {
        let _ = proc.child.kill();
        let _ = proc.child.wait();
    }
}

/// 在系统默认程序中打开插件日志（排查启动失败用）。
pub fn open_daemon_log(id: &str) -> Result<PathBuf, String> {
    let id = validate_plugin_id(id)?;
    let path = daemon_log_path(&id);
    if !path.is_file() {
        return Err("暂无日志，先把插件启动一次".into());
    }
    super::files::open_in_default_app(&path)?;
    Ok(path)
}

pub fn is_highlight_extension(
    categories: &[String],
    tags_or_keywords: &[String],
    name: &str,
    description: &str,
) -> bool {
    let cat_hit = categories.iter().any(|c| {
        let l = c.to_ascii_lowercase();
        l.contains("programming languages") || l == "themes" || l.contains("language")
    });
    if cat_hit {
        return true;
    }
    let blob = format!(
        "{} {} {}",
        name.to_ascii_lowercase(),
        description.to_ascii_lowercase(),
        tags_or_keywords
            .iter()
            .map(|t| t.to_ascii_lowercase())
            .collect::<Vec<_>>()
            .join(" ")
    );
    const KEYS: &[&str] = &[
        "grammar",
        "syntax",
        "highlight",
        "textmate",
        "tmlanguage",
        "language support",
        "syntax highlighting",
    ];
    KEYS.iter().any(|k| blob.contains(k))
}

fn http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| format!("创建 HTTP 客户端失败：{e}"))
}

#[derive(Clone, Debug, Deserialize)]
struct OpenVsxSearchResponse {
    #[serde(default)]
    extensions: Vec<OpenVsxSearchItem>,
}

#[derive(Clone, Debug, Deserialize)]
struct OpenVsxSearchItem {
    #[serde(default)]
    namespace: String,
    #[serde(default)]
    name: String,
    #[serde(default, rename = "displayName")]
    display_name: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    version: Option<String>,
    #[serde(default, rename = "downloadCount")]
    download_count: Option<u64>,
    #[serde(default)]
    files: Option<OpenVsxFiles>,
    #[serde(default)]
    icon: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
struct OpenVsxFiles {
    #[serde(default)]
    download: Option<String>,
    #[serde(default)]
    icon: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[allow(dead_code)]
struct OpenVsxDetail {
    #[serde(default)]
    namespace: String,
    #[serde(default)]
    name: String,
    #[serde(default, rename = "displayName")]
    display_name: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    version: Option<String>,
    #[serde(default, rename = "downloadCount")]
    download_count: Option<u64>,
    #[serde(default)]
    categories: Vec<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    files: Option<OpenVsxFiles>,
    #[serde(default)]
    downloads: Option<std::collections::HashMap<String, String>>,
    #[serde(default)]
    homepage: Option<String>,
    #[serde(default)]
    repository: Option<String>,
    #[serde(default)]
    icon: Option<String>,
}

fn search_item_display_name(item: &OpenVsxSearchItem) -> String {
    item.display_name
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            if item.namespace.is_empty() {
                item.name.clone()
            } else {
                format!("{}.{}", item.namespace, item.name)
            }
        })
}

fn host_platform_key() -> &'static str {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        "darwin-arm64"
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        "darwin-x64"
    }
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        "win32-x64"
    }
    #[cfg(all(target_os = "windows", target_arch = "aarch64"))]
    {
        "win32-arm64"
    }
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    {
        "linux-arm64"
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        "linux-x64"
    }
    #[cfg(not(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "x86_64"),
        all(target_os = "windows", target_arch = "x86_64"),
        all(target_os = "windows", target_arch = "aarch64"),
        all(target_os = "linux", target_arch = "aarch64"),
        all(target_os = "linux", target_arch = "x86_64"),
    )))]
    {
        "universal"
    }
}

fn pick_vsix_url(detail: &OpenVsxDetail) -> Option<String> {
    if let Some(map) = &detail.downloads {
        let key = host_platform_key();
        if let Some(u) = map.get(key) {
            return Some(u.clone());
        }
        // 无本机平台时优先无后缀的 universal（files.download）
    }
    detail
        .files
        .as_ref()
        .and_then(|f| f.download.clone())
        .filter(|u| !u.trim().is_empty())
}

fn openvsx_item_to_plugin(
    namespace: &str,
    name: &str,
    display: String,
    description: String,
    version: Option<String>,
    downloads: Option<u64>,
    download_url: String,
    homepage: String,
    icon_url: Option<String>,
    categories: &[String],
    tags: &[String],
    installed: &[String],
) -> PluginItem {
    let id = sanitize_dir_name(&format!("{namespace}.{name}"));
    let highlight = is_highlight_extension(categories, tags, &display, &description);
    let language = if highlight {
        Some("语法高亮".into())
    } else {
        categories.first().cloned()
    };
    let mut item = PluginItem {
        id: id.clone(),
        name: display,
        description: if description.trim().is_empty() {
            "（无描述）".into()
        } else {
            description
        },
        source: PluginSource::OpenVsx,
        language,
        stars: downloads,
        mentions: None,
        homepage,
        git_url: download_url,
        installed: false,
        highlight_priority: highlight,
        version,
        icon_url,
        daemon: None,
    };
    item.installed = installed.iter().any(|x| x == &id);
    item
}

fn search_item_to_plugin(item: OpenVsxSearchItem, installed: &[String]) -> Option<PluginItem> {
    if item.namespace.trim().is_empty() || item.name.trim().is_empty() {
        return None;
    }
    let namespace = item.namespace.clone();
    let name = item.name.clone();
    let display = search_item_display_name(&item);
    let description = item
        .description
        .clone()
        .filter(|d| !d.trim().is_empty())
        .unwrap_or_else(|| "（无描述）".into());
    let download_url = item
        .files
        .as_ref()
        .and_then(|f| f.download.clone())
        .unwrap_or_default();
    let homepage = format!("https://open-vsx.org/extension/{namespace}/{name}");
    let downloads = item.download_count;
    let version = item.version.clone();
    let icon_url = resolve_openvsx_icon(
        item.files.as_ref().and_then(|f| f.icon.as_deref()),
        item.icon.as_deref(),
        &namespace,
        &name,
        item.version.as_deref(),
    );
    Some(openvsx_item_to_plugin(
        &namespace,
        &name,
        display,
        description,
        version,
        downloads,
        download_url,
        homepage,
        icon_url,
        &[],
        &[],
        installed,
    ))
}

fn sort_highlight_first(items: &mut [PluginItem]) {
    items.sort_by(|a, b| {
        b.highlight_priority
            .cmp(&a.highlight_priority)
            .then_with(|| b.stars.unwrap_or(0).cmp(&a.stars.unwrap_or(0)))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
}

async fn openvsx_search_raw(
    query: &str,
    category: Option<&str>,
    size: u32,
) -> Result<Vec<OpenVsxSearchItem>, String> {
    let client = http_client()?;
    let mut req = client.get(format!("{OPEN_VSX_API}/-/search")).query(&[
        ("size", size.to_string()),
        ("sortBy", "downloadCount".into()),
        ("sortOrder", "desc".into()),
    ]);
    if !query.trim().is_empty() {
        req = req.query(&[("query", query)]);
    }
    if let Some(cat) = category {
        req = req.query(&[("category", cat)]);
    }
    let resp = req
        .send()
        .await
        .map_err(|e| format!("Open VSX 搜索失败：{e}"))?;
    let status = resp.status().as_u16();
    if !(200..300).contains(&status) {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!(
            "Open VSX 搜索失败（HTTP {status}）：{}",
            body.chars().take(120).collect::<String>()
        ));
    }
    let parsed = resp
        .json::<OpenVsxSearchResponse>()
        .await
        .map_err(|e| format!("Open VSX 搜索结果解析失败：{e}"))?;
    Ok(parsed.extensions)
}

/// 默认浏览：优先 Programming Languages 类扩展，并合并语法高亮向查询。
pub async fn browse_openvsx_highlight_catalog() -> Result<Vec<PluginItem>, String> {
    let installed = list_installed_ids();
    let mut by_id = std::collections::HashMap::<String, PluginItem>::new();

    let lang_items = openvsx_search_raw("", Some("Programming Languages"), 24).await?;
    for item in lang_items {
        if let Some(mut p) = search_item_to_plugin(item, &installed) {
            // 分类浏览进来的一律视为高亮优先候选
            p.highlight_priority = true;
            if p.language.is_none() {
                p.language = Some("Programming Languages".into());
            }
            by_id.insert(p.id.clone(), p);
        }
    }

    for q in ["syntax highlight", "grammar", "textmate"] {
        if let Ok(items) = openvsx_search_raw(q, None, 12).await {
            for item in items {
                if let Some(p) = search_item_to_plugin(item, &installed) {
                    by_id.entry(p.id.clone()).or_insert(p);
                }
            }
        }
    }

    let mut out: Vec<PluginItem> = by_id.into_values().collect();
    sort_highlight_first(&mut out);
    out.truncate(40);
    Ok(out)
}

/// Open VSX 关键词搜索；结果按语法高亮相关性优先排序。
pub async fn search_openvsx_extensions(query: &str) -> Result<Vec<PluginItem>, String> {
    let q = query.trim();
    if q.is_empty() {
        return browse_openvsx_highlight_catalog().await;
    }
    let installed = list_installed_ids();
    let mut by_id = std::collections::HashMap::<String, PluginItem>::new();

    // 先按 Programming Languages 分类收窄，再做全库补充。
    if let Ok(items) = openvsx_search_raw(q, Some("Programming Languages"), 20).await {
        for item in items {
            if let Some(mut p) = search_item_to_plugin(item, &installed) {
                p.highlight_priority = true;
                by_id.insert(p.id.clone(), p);
            }
        }
    }
    let items = openvsx_search_raw(q, None, 30).await?;
    for item in items {
        if let Some(p) = search_item_to_plugin(item, &installed) {
            by_id.entry(p.id.clone()).or_insert(p);
        }
    }

    let mut out: Vec<PluginItem> = by_id.into_values().collect();
    sort_highlight_first(&mut out);
    Ok(out)
}

async fn resolve_download_url(item: &PluginItem) -> Result<String, String> {
    if !item.git_url.trim().is_empty() && !item.git_url.contains('@') {
        // 无平台后缀的通用包可直接用
        return Ok(item.git_url.clone());
    }
    let parts: Vec<&str> = item.id.splitn(2, '.').collect();
    if parts.len() != 2 {
        if !item.git_url.trim().is_empty() {
            return Ok(item.git_url.clone());
        }
        return Err("无法解析扩展命名空间".into());
    }
    let (ns, name) = (parts[0], parts[1]);
    let client = http_client()?;
    let url = format!("{OPEN_VSX_API}/{ns}/{name}/latest");
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("查询扩展详情失败：{e}"))?;
    if !resp.status().is_success() {
        if !item.git_url.trim().is_empty() {
            return Ok(item.git_url.clone());
        }
        return Err(format!("查询扩展详情失败（HTTP {}）", resp.status()));
    }
    let detail = resp
        .json::<OpenVsxDetail>()
        .await
        .map_err(|e| format!("解析扩展详情失败：{e}"))?;
    pick_vsix_url(&detail)
        .or_else(|| {
            if item.git_url.trim().is_empty() {
                None
            } else {
                Some(item.git_url.clone())
            }
        })
        .ok_or_else(|| "该扩展没有可用的 .vsix 下载地址".into())
}

fn extract_vsix(vsix_path: &Path, dest: &Path) -> Result<(), String> {
    fs::create_dir_all(dest).map_err(|e| format!("创建目标目录失败：{e}"))?;
    #[cfg(target_os = "windows")]
    {
        // Expand-Archive 需要 .zip 后缀
        let zip_path = vsix_path.with_extension("zip");
        if zip_path != vsix_path {
            fs::copy(vsix_path, &zip_path).map_err(|e| format!("准备 zip 失败：{e}"))?;
        }
        let status = Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                &format!(
                    "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
                    zip_path.display(),
                    dest.display()
                ),
            ])
            .status()
            .map_err(|e| format!("解压 .vsix 失败：{e}"))?;
        if zip_path != vsix_path {
            let _ = fs::remove_file(&zip_path);
        }
        if !status.success() {
            return Err("解压 .vsix 失败".into());
        }
        return Ok(());
    }
    #[cfg(not(target_os = "windows"))]
    {
        let status = Command::new("unzip")
            .args([
                "-oq",
                vsix_path.to_str().ok_or("路径无效")?,
                "-d",
                dest.to_str().ok_or("路径无效")?,
            ])
            .status()
            .map_err(|e| format!("解压 .vsix 失败（需要 unzip）：{e}"))?;
        if !status.success() {
            return Err("解压 .vsix 失败".into());
        }
        Ok(())
    }
}

/// 下载 Open VSX `.vsix` 并解压到 `extensions/{id}/`，解析 grammars 贡献。
pub async fn install_plugin(item: &PluginItem) -> Result<PathBuf, String> {
    let root = ensure_extension_root()?;
    let target = root.join(&item.id);
    if target.exists() {
        return Err(format!("已存在：{}", target.display()));
    }

    let download_url = resolve_download_url(item).await?;
    let client = http_client()?;
    let resp = client
        .get(&download_url)
        .send()
        .await
        .map_err(|e| format!("下载 .vsix 失败：{e}"))?;
    if !resp.status().is_success() {
        return Err(format!("下载 .vsix 失败（HTTP {}）", resp.status()));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("读取 .vsix 内容失败：{e}"))?;

    let tmp_dir = std::env::temp_dir().join(format!(
        "pusa-vsix-{}-{}",
        std::process::id(),
        item.id.replace('.', "_")
    ));
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).map_err(|e| format!("创建临时目录失败：{e}"))?;
    let vsix_path = tmp_dir.join("ext.vsix");
    {
        let mut f = fs::File::create(&vsix_path).map_err(|e| format!("写入临时文件失败：{e}"))?;
        f.write_all(&bytes)
            .map_err(|e| format!("写入临时文件失败：{e}"))?;
    }

    let extract_tmp = tmp_dir.join("unpacked");
    if let Err(e) = extract_vsix(&vsix_path, &extract_tmp) {
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err(e);
    }

    // 部分包在 zip 根目录，部分在 extension/ 子目录
    let content_root = if extract_tmp.join("package.json").is_file() {
        extract_tmp.clone()
    } else if extract_tmp.join("extension").join("package.json").is_file() {
        extract_tmp.join("extension")
    } else {
        extract_tmp.clone()
    };

    if let Err(e) = fs::rename(&content_root, &target) {
        // 跨设备 rename 失败时改为递归复制
        if let Err(copy_err) = copy_dir_recursive(&content_root, &target) {
            let _ = fs::remove_dir_all(&tmp_dir);
            let _ = fs::remove_dir_all(&target);
            return Err(format!("安装失败：{e} / {copy_err}"));
        }
    }
    let _ = fs::remove_dir_all(&tmp_dir);

    write_install_meta(&target, item)?;
    match parse_extension_contributes(&target) {
        Ok(c) => {
            let _ = write_grammars_cache(&target, &c);
        }
        Err(e) => {
            // 非致命：仍算安装成功
            let _ = e;
        }
    }
    Ok(target.canonicalize().unwrap_or(target))
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(src).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_dir_recursive(&from, &to)?;
        } else {
            fs::copy(&from, &to).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// 是否为 Open VSX / VS Code 扩展（智能 UI 扫描应跳过）。
pub fn is_vscode_extension_install(id: &str) -> bool {
    let Ok(id) = validate_plugin_id(id) else {
        return false;
    };
    let Ok(dir) = plugin_dir(&id) else {
        return false;
    };
    if looks_like_vscode_extension(&dir) {
        return true;
    }
    if let Some(m) = read_install_meta(&dir) {
        return PluginSource::from_meta(&m.source) == PluginSource::OpenVsx;
    }
    false
}

/// 本地新建插件目录名：保留 Unicode 字母数字，空白变 `-`，去掉路径不安全字符。
fn sanitize_local_app_name(raw: &str) -> String {
    let trimmed = raw.trim();
    let mut out = String::with_capacity(trimmed.len());
    for ch in trimmed.chars() {
        if ch.is_alphanumeric() || ch == '-' || ch == '_' || ch == '.' {
            out.push(ch);
        } else if ch.is_whitespace() {
            if !out.ends_with('-') {
                out.push('-');
            }
        }
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() {
        "my-app".into()
    } else {
        out
    }
}

/// 在工作区 `applications/{id}/` 脚手架本地应用（README + `.pusa-plugin.json`）。
pub fn scaffold_local_application(display_name: &str) -> Result<PathBuf, String> {
    let name = display_name.trim();
    let name = if name.is_empty() { "my-app" } else { name };
    let id = sanitize_local_app_name(name);
    let root = ensure_application_root()?;
    let target = root.join(&id);
    if target.exists() {
        return Err(format!("已存在：{}", target.display()));
    }
    fs::create_dir_all(&target).map_err(|e| format!("创建应用目录失败：{e}"))?;

    let readme = format!(
        "# {name}\n\n本地脚手架应用，位于工作区 `applications/{id}/`。\n\n包格式与加载逻辑见仓库 `applications/README.md`。\n"
    );
    fs::write(target.join("README.md"), readme).map_err(|e| format!("写入 README 失败：{e}"))?;

    let meta = InstallMeta {
        id: id.clone(),
        name: name.to_string(),
        source: "local".into(),
        git_url: String::new(),
        homepage: String::new(),
        description: format!("本地脚手架应用，位于工作区 applications/{id}/"),
        version: None,
        icon_url: None,
    };
    let meta_path = target.join(".pusa-plugin.json");
    let raw = serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?;
    if let Err(e) = fs::write(&meta_path, raw) {
        let _ = fs::remove_dir_all(&target);
        return Err(format!("写入安装元数据失败：{e}"));
    }
    Ok(target.canonicalize().unwrap_or(target))
}

const SMART_UI_FILENAME: &str = ".pusa-smart-ui.json";
const SMART_UI_SCAN_BUDGET: usize = 18_000;

/// 已安装扩展/应用目录：优先 `extensions/{id}`，其次 `applications/{id}`。
pub fn plugin_dir(id: &str) -> Result<PathBuf, String> {
    let id = validate_plugin_id(id)?;
    let mut roots = vec![user_extensions_dir()];
    if let Some(bundled) = bundled_extensions_dir() {
        roots.push(bundled);
    }
    roots.push(application_root());
    for root in roots {
        let path = root.join(&id);
        if path.is_dir() {
            return Ok(path.canonicalize().unwrap_or(path));
        }
    }
    Err(format!("未找到已安装目录：{id}"))
}

fn smart_ui_path(dir: &Path) -> PathBuf {
    dir.join(SMART_UI_FILENAME)
}

/// 读取已缓存的智能 UI（若存在）。
pub fn load_smart_ui(id: &str) -> Result<Option<protocol::PluginSmartUiDto>, String> {
    let dir = plugin_dir(id)?;
    let path = smart_ui_path(&dir);
    if !path.is_file() {
        return Ok(None);
    }
    let raw = fs::read_to_string(&path).map_err(|e| format!("读取智能 UI 失败：{e}"))?;
    match serde_json::from_str::<protocol::PluginSmartUiDto>(&raw) {
        Ok(dto) if !dto.actions.is_empty() => {
            let fixed = apply_package_manager_fixes(&dir, dto);
            // 静默写回纠正后的命令，避免每次仍显示 yarn。
            let _ = save_smart_ui(&dir, &fixed);
            Ok(Some(fixed))
        }
        // 损坏或空缓存：当作未缓存，触发重新生成。
        Ok(_) | Err(_) => Ok(None),
    }
}

/// 将智能 UI 原子写入 `.pusa-smart-ui.json`（先写临时文件再 rename）。
fn save_smart_ui(dir: &Path, dto: &protocol::PluginSmartUiDto) -> Result<(), String> {
    let path = smart_ui_path(dir);
    let raw = serde_json::to_string_pretty(dto).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!("{}.tmp.{}", SMART_UI_FILENAME, std::process::id()));
    fs::write(&tmp, &raw).map_err(|e| format!("写入智能 UI 缓存失败：{e}"))?;
    // Windows 上 rename 不能覆盖已有目标，先尝试删除旧文件。
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    fs::rename(&tmp, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("保存智能 UI 缓存失败：{e}")
    })?;
    Ok(())
}

fn append_scan_file(out: &mut String, root: &Path, rel: &str, max_chars: usize) {
    if out.len() >= SMART_UI_SCAN_BUDGET {
        return;
    }
    let path = root.join(rel);
    let Ok(meta) = fs::metadata(&path) else {
        return;
    };
    if !meta.is_file() || meta.len() > 400_000 {
        return;
    }
    let Ok(raw) = fs::read_to_string(&path) else {
        return;
    };
    let remain = SMART_UI_SCAN_BUDGET.saturating_sub(out.len());
    let take = remain.min(max_chars);
    if take == 0 {
        return;
    }
    let slice: String = raw.chars().take(take).collect();
    out.push_str(&format!("\n### {rel}\n```\n{slice}\n```\n"));
}

fn append_scripts_dir(out: &mut String, root: &Path) {
    let scripts = root.join("scripts");
    let Ok(entries) = fs::read_dir(&scripts) else {
        return;
    };
    out.push_str("\n### scripts/\n");
    let mut names = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        names.push(name.to_string());
        if names.len() >= 24 {
            break;
        }
    }
    names.sort();
    for name in &names {
        out.push_str(&format!("- {name}\n"));
        if out.len() >= SMART_UI_SCAN_BUDGET {
            break;
        }
        let rel = format!("scripts/{name}");
        append_scan_file(out, root, &rel, 800);
    }
}

/// 根据锁文件 / workspace 清单推断 JS 包管理器（优先级：pnpm > yarn > npm > bun）。
fn detect_js_package_manager(root: &Path) -> Option<&'static str> {
    let has = |name: &str| root.join(name).is_file();
    let has_dir_file = |name: &str| root.join(name).exists();
    if has("pnpm-lock.yaml") || has_dir_file("pnpm-workspace.yaml") {
        return Some("pnpm");
    }
    if has("bun.lockb") || has("bun.lock") {
        return Some("bun");
    }
    // package.json 的 packageManager 字段优先于裸 yarn.lock（避免 yarn1 误装 berry/pnpm 项目）。
    if let Ok(raw) = fs::read_to_string(root.join("package.json")) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
            if let Some(pm) = v.get("packageManager").and_then(|x| x.as_str()) {
                let pm = pm.to_ascii_lowercase();
                if pm.starts_with("pnpm@") {
                    return Some("pnpm");
                }
                if pm.starts_with("yarn@") {
                    return Some("yarn");
                }
                if pm.starts_with("npm@") {
                    return Some("npm");
                }
                if pm.starts_with("bun@") {
                    return Some("bun");
                }
            }
        }
    }
    if has("yarn.lock") {
        return Some("yarn");
    }
    if has("package-lock.json") {
        return Some("npm");
    }
    if root.join("package.json").is_file() {
        return Some("npm");
    }
    None
}

fn append_package_manager_hint(out: &mut String, root: &Path) {
    let Some(pm) = detect_js_package_manager(root) else {
        return;
    };
    out.push_str("\n### 包管理器提示（辅助，若与 README 冲突以 README 为准）\n");
    out.push_str(&format!("锁文件推断：{pm}\n"));
    match pm {
        "pnpm" => {
            out.push_str(
                "- 若 README「本地开发」写的是 pnpm，安装用 pnpm install\n\
                 - 不要仅因存在 yarn.lock 残留就改用 yarn\n",
            );
        }
        "yarn" => {
            out.push_str("- 若 README 未另有说明，本地开发可用 yarn install\n");
        }
        "bun" => {
            out.push_str("- 若 README 未另有说明，本地开发可用 bun install\n");
        }
        _ => {
            out.push_str("- 若 README 未另有说明，本地开发可用 npm install\n");
        }
    }
    out.push_str("- 锁文件/工作区清单：");
    let mut flags = Vec::new();
    for name in [
        "pnpm-lock.yaml",
        "pnpm-workspace.yaml",
        "yarn.lock",
        "package-lock.json",
        "bun.lockb",
        "bun.lock",
    ] {
        if root.join(name).exists() {
            flags.push(name);
        }
    }
    if flags.is_empty() {
        out.push_str("（无）\n");
    } else {
        out.push_str(&format!("{}\n", flags.join(", ")));
    }
}

/// 去掉模型常包的多余 `sh -c '…'` / `bash -c "…"` 外壳（终端已在交互 shell 中执行）。
pub fn unwrap_shell_c_command(command: &str) -> String {
    let t = command.trim();
    for (prefix, quote) in [
        ("sh -c ", '\''),
        ("bash -c ", '\''),
        ("sh -c ", '"'),
        ("bash -c ", '"'),
    ] {
        if let Some(rest) = t.strip_prefix(prefix) {
            let rest = rest.trim();
            if rest.len() >= 2 && rest.starts_with(quote) && rest.ends_with(quote) {
                return rest[1..rest.len() - 1].to_string();
            }
        }
    }
    t.to_string()
}

/// 扫描插件目录关键清单，拼成 LLM 上下文。
///
/// **主依据是 README.md**（安装 / 开发 / 启动命令以文档为准）；
/// package.json、锁文件等仅作补充，避免模型只看 workspaces 误判包管理器。
pub fn scan_plugin_project_context(id: &str) -> Result<String, String> {
    let dir = plugin_dir(id)?;
    let mut out = format!("项目目录：applications/{id}/\n");
    out.push_str(
        "生成规则：以 README 中的安装与开发说明为主提取按钮命令；\
         其它清单文件仅在 README 未写清时作补充。\n",
    );

    if let Ok(entries) = fs::read_dir(&dir) {
        let mut names = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if name.starts_with('.') && name != ".env.example" {
                continue;
            }
            names.push(name.to_string());
        }
        names.sort();
        out.push_str("顶层条目：\n");
        for name in names.iter().take(60) {
            out.push_str(&format!("- {name}\n"));
        }
    }

    // —— 主依据：README（尽量给足篇幅）——
    out.push_str("\n## 【主依据】README（优先采用其中的安装/开发/启动命令）\n");
    let mut readme_ok = false;
    for rel in ["README.md", "README", "readme.md", "docs/README.md"] {
        let before = out.len();
        append_scan_file(&mut out, &dir, rel, 10_000);
        if out.len() > before {
            readme_ok = true;
            break;
        }
    }
    if !readme_ok {
        out.push_str("（未找到 README，将回退到辅助清单推断。）\n");
    }

    // —— 辅助：清单 / 锁文件 / 脚本（README 未覆盖时再用）——
    out.push_str("\n## 【辅助】清单与锁文件（仅补充 README 未写明的细节）\n");
    append_package_manager_hint(&mut out, &dir);
    for rel in [
        "package.json",
        "pnpm-workspace.yaml",
        "Cargo.toml",
        "Makefile",
        "makefile",
        "justfile",
        "Justfile",
        "pyproject.toml",
        "requirements.txt",
        "go.mod",
        "composer.json",
        "Gemfile",
        "Dockerfile",
        "docker-compose.yml",
        "docker-compose.yaml",
    ] {
        append_scan_file(&mut out, &dir, rel, 2_000);
    }
    append_scripts_dir(&mut out, &dir);

    for rel in [
        "main.py",
        "app.py",
        "manage.py",
        "src/main.rs",
        "bin/main.rs",
        "index.js",
        "index.ts",
    ] {
        append_scan_file(&mut out, &dir, rel, 400);
    }

    if out.len() < 80 {
        return Err("项目目录几乎为空，无法生成智能 UI。".into());
    }
    Ok(out)
}

/// 扫描项目并用 LLM 生成智能 UI，立即写入 `.pusa-smart-ui.json`。
pub async fn generate_smart_ui(
    id: &str,
    model: &str,
) -> Result<protocol::PluginSmartUiDto, String> {
    let dir = plugin_dir(id)?;
    let context = scan_plugin_project_context(id)?;
    let mut dto = super::agent::runtime_ctx()
        .map_err(|e| e.to_string())?
        .plugin_smart_ui_generate(&context, model)
        .await
        .map_err(|e| {
            let msg = e.to_string();
            if msg.contains("openai_api_key_missing") {
                "尚未配置 LLM API Key，请先在设置中配置后再使用智能 UI。".into()
            } else {
                msg
            }
        })?;
    if dto.generated_at.is_none() {
        dto.generated_at = Some(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0),
        );
    }
    dto = apply_package_manager_fixes(&dir, dto);
    save_smart_ui(&dir, &dto)?;
    // 回读确认缓存落盘，避免「界面有内容、磁盘无文件」。
    if !smart_ui_path(&dir).is_file() {
        return Err("智能 UI 已生成，但写入缓存文件失败。".into());
    }
    Ok(dto)
}

/// 若能检测包管理器，把误用的「裸装依赖」命令改成正确工具。
/// 不改写带参数的命令（如 `npm install -g pkg`），以免覆盖 README 原意。
fn rewrite_install_command_for_pm(command: &str, pm: &str) -> Option<String> {
    let t = command.trim();
    let lower = t.to_ascii_lowercase();
    let is_bare_install = matches!(
        lower.as_str(),
        "yarn"
            | "yarn install"
            | "npm install"
            | "npm i"
            | "pnpm install"
            | "pnpm i"
            | "bun install"
            | "bun i"
    );
    if !is_bare_install {
        return None;
    }
    Some(match pm {
        "pnpm" => "pnpm install".into(),
        "yarn" => "yarn install".into(),
        "bun" => "bun install".into(),
        _ => "npm install".into(),
    })
}

fn yarn_script_to_pnpm(rest: &str) -> String {
    let rest = rest.trim();
    if rest.is_empty() {
        return "pnpm install".into();
    }
    if rest.starts_with("workspace ") {
        // yarn workspace <pkg> <cmd> → pnpm --filter <pkg> <cmd>
        let mut parts = rest.split_whitespace();
        let _ = parts.next(); // workspace
        let pkg = parts.next().unwrap_or("");
        let cmd: Vec<&str> = parts.collect();
        if pkg.is_empty() {
            return format!("pnpm {rest}");
        }
        if cmd.is_empty() {
            return format!("pnpm --filter {pkg} run");
        }
        return format!("pnpm --filter {pkg} {}", cmd.join(" "));
    }
    // yarn <script> / yarn run <script>
    let rest = rest.strip_prefix("run ").unwrap_or(rest);
    format!("pnpm run {rest}")
}

fn apply_package_manager_fixes(
    dir: &Path,
    mut dto: protocol::PluginSmartUiDto,
) -> protocol::PluginSmartUiDto {
    let pm = detect_js_package_manager(dir);
    for action in &mut dto.actions {
        action.command = unwrap_shell_c_command(&action.command);
        if let Some(pm) = pm {
            if let Some(fixed) = rewrite_install_command_for_pm(&action.command, pm) {
                action.command = fixed;
            } else if pm == "pnpm" {
                let cmd = action.command.trim();
                if let Some(rest) = cmd.strip_prefix("yarn ") {
                    action.command = yarn_script_to_pnpm(rest);
                } else if cmd == "yarn" {
                    action.command = "pnpm install".into();
                }
            }
        }
    }
    if pm == Some("pnpm") {
        dto.summary = dto
            .summary
            .replace("Yarn Workspace", "pnpm workspace")
            .replace("Yarn workspace", "pnpm workspace")
            .replace("yarn workspace", "pnpm workspace");
    }
    dto
}

#[cfg(test)]
mod tests {
    use super::resolve_application_root;
    use std::fs;
    use std::path::PathBuf;

    #[test]
    fn resolves_when_workspace_is_single_app() {
        let base = std::env::temp_dir().join(format!("pusa-app-root-test-{}", std::process::id()));
        let app_dir = base.join("applications").join("MyApp");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&app_dir).unwrap();
        let got = resolve_application_root(&app_dir);
        assert_eq!(got, base.join("applications"));
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn resolves_nested_application_under_repo() {
        let base = std::env::temp_dir().join(format!("pusa-app-root-repo-{}", std::process::id()));
        let apps = base.join("applications");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&apps).unwrap();
        let got = resolve_application_root(&base);
        assert_eq!(got, apps);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn fallback_when_no_application_dir() {
        let base = PathBuf::from("/tmp/pusa-no-apps-xyz-should-not-exist");
        let got = resolve_application_root(&base);
        assert_eq!(got, base.join("applications"));
    }

    #[test]
    fn prefers_legacy_application_dir_if_present() {
        let base =
            std::env::temp_dir().join(format!("pusa-app-root-legacy-{}", std::process::id()));
        let legacy = base.join("application");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&legacy).unwrap();
        let got = resolve_application_root(&base);
        assert_eq!(got, legacy);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn detects_pnpm_over_yarn_lock() {
        let base = std::env::temp_dir().join(format!("pusa-pm-detect-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        fs::write(base.join("pnpm-lock.yaml"), "lockfileVersion: '9.0'\n").unwrap();
        fs::write(base.join("yarn.lock"), "# yarn\n").unwrap();
        assert_eq!(super::detect_js_package_manager(&base), Some("pnpm"));
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn unwraps_sh_c_and_rewrites_yarn_install_to_pnpm() {
        assert_eq!(
            super::unwrap_shell_c_command("sh -c 'yarn install'"),
            "yarn install"
        );
        assert_eq!(
            super::rewrite_install_command_for_pm("yarn install", "pnpm").as_deref(),
            Some("pnpm install")
        );
        assert_eq!(super::yarn_script_to_pnpm("dev"), "pnpm run dev");
    }

    fn temp_ext_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "pusa-ext-test-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn internal_manifest_plugin_appears_in_installed_list() {
        let root = temp_ext_root("manifest");
        let dir = root.join("temu-product-selector");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("manifest.json"),
            r#"{
              "id": "temu-product-selector",
              "name": "跨境选品助手",
              "version": "0.1.0",
              "description": "按条件筛选 Temu 商品",
              "type": "cli",
              "entry": "selector.py"
            }"#,
        )
        .unwrap();

        assert_eq!(super::list_installed_ids_in(&root), vec![
            "temu-product-selector".to_string()
        ]);
        let items = super::list_installed_plugins_in(&root);
        assert_eq!(items.len(), 1);
        let item = &items[0];
        assert_eq!(item.id, "temu-product-selector");
        assert_eq!(item.name, "跨境选品助手");
        assert_eq!(item.description, "按条件筛选 Temu 商品");
        assert_eq!(item.version.as_deref(), Some("0.1.0"));
        assert_eq!(item.language.as_deref(), Some("CLI"));
        assert_eq!(item.source, super::PluginSource::Local);
        assert!(item.installed);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn manifest_name_falls_back_to_dirname_and_readme() {
        let root = temp_ext_root("fallback");
        let dir = root.join("my-tool");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("manifest.json"),
            r#"{ "version": "2.0.0", "entry": "run.py" }"#,
        )
        .unwrap();
        fs::write(dir.join("README.md"), "# 我的工具\n\n说明\n").unwrap();
        let items = super::list_installed_plugins_in(&root);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "my-tool");
        assert_eq!(items[0].description, "我的工具");
        assert_eq!(items[0].language.as_deref(), Some("python"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn dirs_without_manifest_or_package_are_ignored() {
        let root = temp_ext_root("ignore");
        fs::create_dir_all(root.join("plain-dir")).unwrap();
        fs::write(root.join("plain-dir/README.md"), "# x\n").unwrap();
        fs::create_dir_all(root.join("bad-json")).unwrap();
        fs::write(root.join("bad-json/manifest.json"), "not json").unwrap();
        assert!(super::list_installed_ids_in(&root).is_empty());
        assert!(super::list_installed_plugins_in(&root).is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn vscode_package_json_plugin_is_still_listed() {
        let root = temp_ext_root("vscode");
        let dir = root.join("publisher.ext");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("package.json"),
            r#"{"publisher":"publisher","name":"ext","displayName":"Ext","description":"d"}"#,
        )
        .unwrap();
        let items = super::list_installed_plugins_in(&root);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "Ext");
        assert_eq!(items[0].source, super::PluginSource::OpenVsx);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn user_dir_wins_over_bundled_and_bundled_is_labelled() {
        let user = temp_ext_root("merge-user");
        let bundled = temp_ext_root("merge-bundled");
        for (root, desc) in [(&user, "用户版"), (&bundled, "内置版")] {
            let dir = root.join("dup-plugin");
            fs::create_dir_all(&dir).unwrap();
            fs::write(
                dir.join("manifest.json"),
                format!(r#"{{"id":"dup-plugin","name":"Dup","description":"{desc}"}}"#),
            )
            .unwrap();
        }
        let only = bundled.join("official-plugin");
        fs::create_dir_all(&only).unwrap();
        fs::write(
            only.join("manifest.json"),
            r#"{"id":"official-plugin","name":"Official"}"#,
        )
        .unwrap();

        let roots = vec![
            (user.clone(), super::PluginSource::Local),
            (bundled.clone(), super::PluginSource::Bundled),
        ];
        let items = super::list_installed_plugins_from(&roots);
        let dup = items.iter().find(|i| i.id == "dup-plugin").unwrap();
        assert_eq!(dup.description, "用户版");
        assert_eq!(dup.source, super::PluginSource::Local);
        let official = items.iter().find(|i| i.id == "official-plugin").unwrap();
        assert_eq!(official.source, super::PluginSource::Bundled);
        assert_eq!(official.source.label(), "内置");

        assert_eq!(
            super::list_installed_ids_from(&roots),
            vec!["dup-plugin".to_string(), "official-plugin".to_string()]
        );
        let _ = fs::remove_dir_all(&user);
        let _ = fs::remove_dir_all(&bundled);
    }

    #[test]
    fn manifest_without_can_daemon_still_loads() {
        let dir = std::env::temp_dir().join(format!("pusa-daemon-schema-old-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("manifest.json"),
            r#"{"id":"old-plugin","name":"Old","entry":"main.py"}"#,
        )
        .unwrap();
        let manifest = super::read_local_manifest(&dir).expect("老 manifest 仍然有效");
        assert!(manifest.daemon_spec().is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn manifest_can_daemon_parses_spec() {
        let dir = std::env::temp_dir().join(format!("pusa-daemon-schema-new-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("manifest.json"),
            r#"{
                "id": "new-plugin", "name": "New", "entry": "server.py", "runtime": "python3",
                "can_daemon": true, "daemon_args": ["--daemon"],
                "daemon_port": 18260, "health_check": "http://127.0.0.1:18260/health"
            }"#,
        )
        .unwrap();
        fs::write(dir.join("server.py"), "print('hi')\n").unwrap();
        let manifest = super::read_local_manifest(&dir).unwrap();
        let spec = manifest.daemon_spec().unwrap();
        assert_eq!(spec.port, Some(18260));
        assert_eq!(spec.args, vec!["--daemon".to_string()]);
        assert_eq!(spec.health_check.as_deref(), Some("http://127.0.0.1:18260/health"));
        let (program, argv) = super::daemon_command(&manifest, &dir, &spec.args).unwrap();
        assert_eq!(program, "python3");
        assert_eq!(argv.len(), 2);
        assert!(argv[0].ends_with("server.py"), "argv[0] = {}", argv[0]);
        assert_eq!(argv[1], "--daemon");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "会真的启动 python 常驻服务，需手动运行"]
    fn daemon_runtime_smoke() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let started = super::daemon_start("temu-product-selector")
                .await
                .expect("启动 temu-product-selector");
            assert_eq!(started.state, "running", "{started:?}");
            println!("started: {started:?}");
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            let live = super::daemon_status("temu-product-selector");
            assert_eq!(live.state, "running", "{live:?}");
            println!("live: {live:?}");
            let stopped = super::daemon_stop("temu-product-selector").unwrap();
            assert_eq!(stopped.state, "stopped");
            println!("stopped: {stopped:?}");
        });
    }

    #[test]
    fn daemon_page_url_uses_proxy_protocol() {
        let spec = super::PluginDaemonSpec {
            port: Some(18260),
            health_check: Some("http://127.0.0.1:18260/health".into()),
            args: Vec::new(),
        };
        assert_eq!(
            super::daemon_page_url(&spec).as_deref(),
            Some("pusaplugin://p18260.localhost/")
        );
        let no_health = super::PluginDaemonSpec {
            port: Some(9),
            health_check: None,
            args: Vec::new(),
        };
        assert_eq!(
            super::daemon_page_url(&no_health).as_deref(),
            Some("pusaplugin://p9.localhost/")
        );
        assert_eq!(super::daemon_service_port(&spec), Some(18260));
    }

    #[test]
    fn daemon_command_infers_runtime_from_entry_suffix() {
        let dir = std::env::temp_dir().join(format!("pusa-daemon-infer-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("server.js"), "console.log('hi')\n").unwrap();
        let manifest = super::LocalManifest {
            entry: Some("server.js".into()),
            ..Default::default()
        };
        let (program, argv) = super::daemon_command(&manifest, &dir, &[]).unwrap();
        assert_eq!(program, "node");
        assert_eq!(argv.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }
}
