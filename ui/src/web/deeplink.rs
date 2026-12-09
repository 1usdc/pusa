//! Web 深链：`?path=<base64url(JSON)>` 打包页面与窗口显隐状态。
//!
//! 解码后的 JSON（`v` 为版本号，省略字段表示「保持现状」）：
//!
//! ```text
//! {"v":1,"p":"console","t":"files","s":"installed","f":"/docs/a.md","u":"https://x.com",
//!  "w":{"sidebar":true,"center":true,"chat":false,"terminal":false,"history":false}}
//! ```
//!
//! - `p`：页面 `console` / `settings` / `admin`
//! - `t`：控制台左栏 tab `files` / `search` / `skills` / `plugins` / `role`
//! - `s`：技能视图 `installed` / `market`，或设置分区 `general` / `model` / `about`
//! - `f`：要在中间栏打开的文件路径；`u`：要在 Pusa 浏览器打开的网址
//! - `w`：窗口显隐，`true` 显示、`false` 隐藏；缺省不改变
//!
//! 顶栏输入框同时接受可读路径（如 `/console/files`、`/settings/model`）和完整参数串。

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use serde::{Deserialize, Serialize};

pub const PARAM: &str = "path";
const PREFIX: &str = "path=";
const VERSION: u8 = 1;

fn version() -> u8 {
    VERSION
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DeepLink {
    #[serde(default = "version")]
    pub v: u8,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub p: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub s: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub f: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub u: Option<String>,
    #[serde(default)]
    pub w: WindowFlags,
}

impl DeepLink {
    pub fn console() -> Self {
        Self {
            v: VERSION,
            p: "console".to_string(),
            ..Self::default()
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WindowFlags {
    #[serde(default, rename = "sidebar", skip_serializing_if = "Option::is_none")]
    pub sidebar: Option<bool>,
    #[serde(default, rename = "center", skip_serializing_if = "Option::is_none")]
    pub center: Option<bool>,
    #[serde(default, rename = "chat", skip_serializing_if = "Option::is_none")]
    pub chat: Option<bool>,
    #[serde(default, rename = "terminal", skip_serializing_if = "Option::is_none")]
    pub terminal: Option<bool>,
    #[serde(default, rename = "history", skip_serializing_if = "Option::is_none")]
    pub history: Option<bool>,
}

/// 打包为 URL 安全的 base64（无 padding），可直接放进 query。
pub fn encode(link: &DeepLink) -> String {
    match serde_json::to_vec(link) {
        Ok(bytes) => URL_SAFE_NO_PAD.encode(bytes),
        Err(_) => String::new(),
    }
}

/// 解 `?path=...` / `path=...` / 裸 base64；失败时再尝试可读路径。
pub fn parse_input(raw: &str) -> Option<DeepLink> {
    let text = raw.trim();
    if text.is_empty() {
        return None;
    }
    // 接受裸值、`?path=...`、`path=...`，以及粘贴进来的完整 URL。
    let value = if let Some(pos) = text.find(PREFIX) {
        let tail = &text[pos + PREFIX.len()..];
        tail.split('&').next().unwrap_or(tail)
    } else {
        text
    };
    decode_base64(value)
        .or_else(|| parse_path(text))
        .or_else(|| parse_path(value))
}

fn decode_base64(value: &str) -> Option<DeepLink> {
    let bytes = URL_SAFE_NO_PAD.decode(value.trim()).ok()?;
    let link: DeepLink = serde_json::from_slice(&bytes).ok()?;
    (link.v == VERSION).then_some(link)
}

/// 解析 `/console/files`、`/console/skills/market`、`/settings/model` 等可读路径。
pub fn parse_path(raw: &str) -> Option<DeepLink> {
    let text = raw.trim().trim_start_matches('/');
    if text.is_empty() {
        return Some(DeepLink::console());
    }
    let mut link = DeepLink::console();
    if let Some(rest) = text.strip_prefix("console/") {
        link.t = Some("files".to_string());
        if let Some(path) = rest.strip_prefix("file/") {
            link.f = Some(normalize_file_path(path));
        } else if let Some(url) = rest.strip_prefix("browser/") {
            link.u = Some(url.to_string());
        } else {
            let mut parts = rest.split('/').filter(|s| !s.is_empty());
            let tab = parts.next()?.to_string();
            if !matches!(tab.as_str(), "files" | "search" | "skills" | "plugins" | "role") {
                return None;
            }
            link.t = Some(tab);
            link.s = parts.next().map(str::to_string);
        }
        return Some(link);
    }
    if let Some(rest) = text.strip_prefix("settings") {
        link.p = "settings".to_string();
        link.s = rest
            .trim_start_matches('/')
            .split('/')
            .next()
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        return Some(link);
    }
    if text == "admin" {
        link.p = "admin".to_string();
        return Some(link);
    }
    None
}

fn normalize_file_path(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.starts_with('/') {
        trimmed.to_string()
    } else {
        format!("/{trimmed}")
    }
}

/// 反解成可读路径，供顶栏输入框展示。
pub fn to_path(link: &DeepLink) -> String {
    match link.p.as_str() {
        "settings" => match link.s.as_deref() {
            Some(section) => format!("/settings/{section}"),
            None => "/settings".to_string(),
        },
        "admin" => "/admin".to_string(),
        _ => {
            if let Some(path) = link.f.as_deref() {
                return format!("/console/file/{}", path.trim_start_matches('/'));
            }
            if let Some(url) = link.u.as_deref() {
                return format!("/console/browser/{url}");
            }
            match (link.t.as_deref(), link.s.as_deref()) {
                (Some(tab), Some(view)) => format!("/console/{tab}/{view}"),
                (Some(tab), None) => format!("/console/{tab}"),
                _ => "/console".to_string(),
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub fn read_from_url() -> Option<DeepLink> {
    let w = web_sys::window()?;
    let search = w.location().search().ok()?;
    let raw = search
        .trim_start_matches('?')
        .split('&')
        .find_map(|kv| kv.strip_prefix(PREFIX))?;
    parse_input(raw)
}

/// 把 `path` 写回地址栏；保留 `?token=` 等其它参数与部署路径前缀。
#[cfg(target_arch = "wasm32")]
pub fn write_to_url(link: &DeepLink) {
    let Some(w) = web_sys::window() else {
        return;
    };
    let Ok(pathname) = w.location().pathname() else {
        return;
    };
    let mut pairs: Vec<String> = Vec::new();
    if let Ok(search) = w.location().search() {
        for kv in search.trim_start_matches('?').split('&') {
            if kv.is_empty() || kv.starts_with(PREFIX) {
                continue;
            }
            pairs.push(kv.to_string());
        }
    }
    pairs.push(format!("{PARAM}={}", encode(link)));
    let url = format!("{pathname}?{}", pairs.join("&"));
    if let Ok(history) = w.history() {
        let _ = history.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&url));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let mut link = DeepLink {
            p: "console".to_string(),
            t: Some("skills".to_string()),
            s: Some("market".to_string()),
            w: WindowFlags {
                sidebar: Some(false),
                chat: Some(false),
                ..WindowFlags::default()
            },
            ..DeepLink::default()
        };
        link.v = VERSION;
        let encoded = encode(&link);
        assert_eq!(parse_input(&encoded), Some(link));
        assert_eq!(parse_input(&format!("?path={encoded}")), Some(link));
    }

    #[test]
    fn readable_paths() {
        assert_eq!(parse_path("/console/files"), Some(to_path(&parse_path("/console/files").unwrap())));
        assert_eq!(parse_path("/settings/about").unwrap().s.as_deref(), Some("about"));
        assert_eq!(parse_path("/admin").unwrap().p, "admin");
        assert_eq!(parse_path("/console/file//docs/a.md").unwrap().f.as_deref(), Some("/docs/a.md"));
        assert_eq!(parse_path("/nope"), None);
    }
}
