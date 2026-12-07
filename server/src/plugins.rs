//! 服务端扫描容器内用户插件目录，供 web 端「我的扩展」展示。
//!
//! 目录优先级：`PUSA_EXTENSIONS_DIR` > `<data_dir>/extensions`。
//! Docker 部署把宿主机 `~/.local/share/pusa/extensions` 挂到 `<data_dir>/extensions`。

use protocol::LocalPluginDto;
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};
use tracing::warn;

#[derive(Debug, Default, Deserialize)]
struct InternalManifest {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    language: String,
    #[serde(default)]
    homepage: String,
    #[serde(default)]
    icon: String,
    #[serde(default)]
    can_daemon: bool,
    #[serde(default)]
    daemon_port: Option<u16>,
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

fn read_manifest(dir: &Path) -> Option<LocalPluginDto> {
    let manifest_path = dir.join("manifest.json");
    if !manifest_path.is_file() {
        return None;
    }
    let raw = fs::read_to_string(&manifest_path).ok()?;
    let m: InternalManifest = serde_json::from_str(&raw).ok()?;
    let dirname = dir.file_name()?.to_string_lossy().into_owned();
    Some(LocalPluginDto {
        id: nonempty(m.id).unwrap_or_else(|| dirname.clone()),
        name: nonempty(m.name).unwrap_or_else(|| dirname.clone()),
        description: m.description.trim().to_string(),
        version: nonempty(m.version),
        language: nonempty(m.language),
        homepage: nonempty(m.homepage).unwrap_or_default(),
        icon_url: nonempty(m.icon),
        can_daemon: m.can_daemon,
        daemon_port: m.daemon_port,
    })
}

fn read_vscode_package(dir: &Path) -> Option<LocalPluginDto> {
    let path = dir.join("package.json");
    if !path.is_file() {
        return None;
    }
    let raw = fs::read_to_string(&path).ok()?;
    let p: VscodePackage = serde_json::from_str(&raw).ok()?;
    let dirname = dir.file_name()?.to_string_lossy().into_owned();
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
    })
}

/// 扫描插件根目录；目录不存在时返回空列表（不算错误）。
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

/// 解析插件根目录：显式环境变量优先，否则用数据目录下的 extensions。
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
            "扫描本地插件目录未发现插件（确认已挂载 ~/.local/share/pusa/extensions）"
        );
    }
}
