//! 插件常驻服务的内嵌页：走 `pusaplugin://` 自定义协议，由 Rust 反向代理到
//! `127.0.0.1:<端口>`。
//!
//! 为什么需要它：`dioxus-desktop` 内置的导航处理器把所有 `http://` / `https://`
//! 导航都交给系统浏览器（`webbrowser::open`）并取消 WebView 内的这次导航，
//! 于是 iframe 永远停在 `about:blank`。自定义协议走的是「默认允许」分支，因此
//! 插件页面必须用自定义 scheme 承载；页面里的 `/select` 等相对请求再由本模块
//! 转发给插件自己的 HTTP 服务，保持同源。
//!
//! 地址形如 `pusaplugin://p18260.localhost/select?keyword=...`：端口写在宿主名里
//! （`p<端口>.localhost`），这样页面里 `fetch("/select")` 这类以 `/` 开头的绝对
//! 路径仍然落在同一个宿主上，代理能继续认出是哪个端口。

use std::borrow::Cow;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

use dioxus::desktop::wry::http::Response;

pub const PROTOCOL_NAME: &str = "pusaplugin";

/// 宿主当前主题：0 = 亮色，1 = 暗色。由 `shell::theme` 在切主题时写入。
static CURRENT_THEME: AtomicU8 = AtomicU8::new(0);

/// 代理自己提供的主题接口路径，不会转发给插件服务。
const THEME_API_PATH: &str = "/__pusa/theme";

/// 记录宿主当前主题（`"light"` / `"dark"`），供插件页面查询。
pub fn set_current_theme(attr: &str) {
    let dark = matches!(attr.trim().to_ascii_lowercase().as_str(), "dark");
    CURRENT_THEME.store(u8::from(dark), Ordering::Relaxed);
}

/// 宿主当前主题：`"light"` 或 `"dark"`。
pub fn current_theme() -> &'static str {
    if CURRENT_THEME.load(Ordering::Relaxed) == 1 {
        "dark"
    } else {
        "light"
    }
}

/// 连接插件本地服务的超时。
const CONNECT_TIMEOUT: Duration = Duration::from_millis(600);
/// 单次读写超时。
const IO_TIMEOUT: Duration = Duration::from_secs(20);
/// 响应体上限，避免插件写出异常大的响应把内存吃满。
const MAX_BODY: usize = 16 * 1024 * 1024;

/// iframe 应该加载的地址：`pusaplugin://p<端口>.localhost/?__pusa_plugin_id=<id>`。
pub fn frame_url(port: u16, plugin_id: &str) -> String {
    if plugin_id.is_empty() {
        format!("{PROTOCOL_NAME}://p{port}.localhost/")
    } else {
        format!(
            "{PROTOCOL_NAME}://p{port}.localhost/?__pusa_plugin_id={plugin_id}"
        )
    }
}

/// 从 `pusaplugin://p18260.localhost/select?x=1` 里取出 (端口, 转发路径)。
///
/// 兼容早期写在路径里的形式 `pusaplugin://localhost/p18260/select`（旧标签页
/// 持久化下来的地址），避免升级后打不开。
fn parse_target(uri: &str) -> Option<(u16, String)> {
    let rest = uri.split_once("://").map_or(uri, |(_, rest)| rest);
    let (authority, after_slash) = match rest.split_once('/') {
        Some((authority, tail)) => (authority, tail.to_string()),
        None => (rest, String::new()),
    };
    let host_port = authority
        .split('.')
        .next()
        .and_then(|label| label.strip_prefix('p'))
        .and_then(|digits| digits.parse::<u16>().ok());
    if let Some(port) = host_port {
        let path = if after_slash.is_empty() {
            "/".to_string()
        } else {
            format!("/{after_slash}")
        };
        return Some((port, path));
    }
    // 旧格式：第一段路径充当端口段。
    let (segment, tail) = match after_slash.split_once('/') {
        Some((segment, tail)) => (segment, Some(tail)),
        None => (after_slash.as_str(), None),
    };
    let port = segment.strip_prefix('p')?.parse::<u16>().ok()?;
    let path = match tail {
        Some(tail) if !tail.is_empty() => format!("/{tail}"),
        _ => "/".to_string(),
    };
    Some((port, path))
}

/// 把请求转发给插件服务，返回给 WebView 的响应。
pub fn serve_request(uri: &str) -> Response<Cow<'static, [u8]>> {
    let Some((port, path)) = parse_target(uri) else {
        return text_response(400, "无效的插件服务地址。");
    };
    // 宿主自带的主题接口：插件页面随时可以 `fetch('/__pusa/theme')`。
    if is_theme_api(&path) {
        return json_response(theme_api_body());
    }
    match forward(port, &path) {
        Ok((status, content_type, body)) => {
            let body = if is_html(&content_type) && status == 200 {
                let mut body = inject_theme_bridge(&body);
                if let Some(plugin_id) = plugin_id_from_path(&path) {
                    body = inject_plugin_composer_bridge(&body, &plugin_id);
                }
                body
            } else {
                body
            };
            let mut builder = Response::builder()
                .status(status)
                .header("Content-Type", content_type)
                .header("Cache-Control", "no-cache")
                .header("Access-Control-Allow-Origin", "*");
            if status == 405 {
                builder = builder.header("Allow", "GET, HEAD");
            }
            builder
                .body(Cow::from(body))
                .unwrap_or_else(|_| text_response(500, "构造响应失败。"))
        }
        Err(e) => text_response(502, &format!("无法连接插件服务：{e}")),
    }
}

fn is_theme_api(path: &str) -> bool {
    path.split('?').next().unwrap_or(path) == THEME_API_PATH
}

// ---- 输入框桥接 ------------------------------------------------------------
//
// 插件页数 Pusa 不同源，只能通过 postMessage 把纯文本交给宿主。宿主侧只填输入框，
// 不提供 submit/自动发送能力。

const PLUGIN_COMPOSER_BRIDGE_TEMPLATE: &str = r#"<script id="pusa-plugin-composer-bridge">
(function () {
  var PID = __PLUGIN_ID_JSON__;
  if (window.pusa && window.pusa.__composerBridge) return;
  window.pusa = window.pusa || {};
  window.pusa.__composerBridge = true;
  window.pusa.sendToComposer = function (text) {
    parent.postMessage({
      channel: "pusa-plugin-host",
      type: "composer.insert",
      pluginId: PID,
      text: String(text == null ? "" : text)
    }, "*");
    return true;
  };
})();
</script>
"#;

fn plugin_id_from_path(path: &str) -> Option<String> {
    let query = path.split_once('?').map(|(_, q)| q)?;
    query.split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        (k == "__pusa_plugin_id")
            .then(|| v.to_string())
            .filter(|s| !s.is_empty())
    })
}

fn plugin_composer_bridge_html(plugin_id: &str) -> String {
    let json = serde_json::to_string(plugin_id).unwrap_or_else(|_| "\"\"".to_string());
    PLUGIN_COMPOSER_BRIDGE_TEMPLATE.replace("__PLUGIN_ID_JSON__", &json)
}

fn inject_plugin_composer_bridge(html: &[u8], plugin_id: &str) -> Vec<u8> {
    if html.is_empty() {
        return Vec::new();
    }
    let lower = String::from_utf8_lossy(html).to_ascii_lowercase();
    let at = ["<head", "<body"]
        .iter()
        .filter_map(|tag| lower.find(tag))
        .min()
        .and_then(|idx| lower[idx..].find('>').map(|end| idx + end + 1));
    let anchor = at.unwrap_or(0);
    let mut out = Vec::with_capacity(html.len() + 1024);
    out.extend_from_slice(&html[..anchor]);
    out.extend_from_slice(plugin_composer_bridge_html(plugin_id).as_bytes());
    out.extend_from_slice(&html[anchor..]);
    out
}

fn is_html(content_type: &str) -> bool {
    content_type
        .split(';')
        .next()
        .unwrap_or(content_type)
        .trim()
        .eq_ignore_ascii_case("text/html")
}

fn theme_api_body() -> String {
    format!(
        "{{\"theme\":\"{}\",\"dark\":{},\"source\":\"pusa\"}}",
        current_theme(),
        if current_theme() == "dark" { "true" } else { "false" }
    )
}

fn json_response(body: String) -> Response<Cow<'static, [u8]>> {
    Response::builder()
        .status(200)
        .header("Content-Type", "application/json; charset=utf-8")
        .header("Cache-Control", "no-cache")
        .header("Access-Control-Allow-Origin", "*")
        .body(Cow::from(body.into_bytes()))
        .unwrap_or_else(|_| Response::new(Cow::from(Vec::new())))
}

fn text_response(status: u16, message: &str) -> Response<Cow<'static, [u8]>> {
    let body = format!("{message}\n");
    Response::builder()
        .status(status)
        .header("Content-Type", "text/plain; charset=utf-8")
        .header("Cache-Control", "no-cache")
        .body(Cow::from(body.into_bytes()))
        .unwrap_or_else(|_| Response::new(Cow::from(Vec::new())))
}

// ---- 主题桥接 --------------------------------------------------------------
//
// 插件页面和宿主不同源（`pusaplugin://` vs `dioxus://`），父窗口无法直接改它的
// DOM，所以主题通过两路提供给插件：
//   1. 代理给每个 HTML 响应头部注入 `<style>` + `<script>`：写入一套
//      `--pusa-*` 语义色变量、`html[data-pusa-theme]`，并挂出 `window.pusaTheme`
//      （`current` / `refresh()` / `onChange(fn)`），每 2s 自动拉一次主题；
//   2. `GET /__pusa/theme` 返回 `{"theme":"dark","dark":true}`，插件可自行查询。
// 插件只要用 `var(--pusa-bg, 兜底色)` 这类写法，就能跟随宿主亮/暗自动切换。

const THEME_BRIDGE_ID: &str = "pusa-theme-bridge";

/// 亮色 / 暗色的语义色板（与宿主观感对齐）。
const THEME_LIGHT_VARS: &str = "--pusa-bg:#ffffff;--pusa-bg-elev:#f7f7f9;--pusa-bg-soft:#f1f2f4;\
--pusa-text:#1b1f24;--pusa-text-dim:#697586;--pusa-border:#e3e5e8;--pusa-border-soft:#eff0f2;\
--pusa-accent:#2f6fed;--pusa-accent-text:#ffffff;--pusa-shadow:rgb(15 23 42 / 0.08)";

const THEME_DARK_VARS: &str = "--pusa-bg:#191a1d;--pusa-bg-elev:#202024;--pusa-bg-soft:#2a2b31;\
--pusa-text:#e8e8ea;--pusa-text-dim:#9aa0a6;--pusa-border:#34353b;--pusa-border-soft:#2b2c31;\
--pusa-accent:#5b8cff;--pusa-accent-text:#ffffff;--pusa-shadow:rgb(0 0 0 / 0.45)";

const THEME_BRIDGE_TEMPLATE: &str = r#"<style id="__id__">:root{__vars__}</style>
<script id="__id__-js">
(function () {
  var ID = "__id__";
  if (window.__pusaThemeBridge) return;
  window.__pusaThemeBridge = true;
  var VARS = {
    light: "__light__",
    dark: "__dark__"
  };
  function apply(theme) {
    var root = document.documentElement;
    if (!root) return;
    var vars = VARS[theme] || VARS.light;
    vars.split(";").forEach(function (pair) {
      var at = pair.indexOf(":");
      if (at < 0) return;
      root.style.setProperty(pair.slice(0, at), pair.slice(at + 1));
    });
    root.setAttribute("data-pusa-theme", theme);
    root.style.colorScheme = theme;
  }
  apply("__initial__");
  window.pusaTheme = {
    get current() {
      var root = document.documentElement;
      return (root && root.getAttribute("data-pusa-theme")) || "__initial__";
    },
    isDark: function () { return window.pusaTheme.current === "dark"; },
    refresh: function () {
      return fetch("/__pusa/theme", { cache: "no-store" })
        .then(function (r) { return r.json(); })
        .then(function (j) {
          if (!j || !j.theme) return window.pusaTheme.current;
          if (j.theme !== window.pusaTheme.current) {
            apply(j.theme);
            window.dispatchEvent(new CustomEvent("pusathemechange", { detail: j }));
          }
          return j.theme;
        });
    },
    onChange: function (fn) {
      var handler = function (e) { fn(e.detail.theme, e.detail); };
      window.addEventListener("pusathemechange", handler);
      return function () { window.removeEventListener("pusathemechange", handler); };
    }
  };
  // 宿主切主题后 2s 内同步；页面隐藏时不发请求。
  var timer = setInterval(function () {
    if (!document.documentElement || document.visibilityState === "hidden") return;
    window.pusaTheme.refresh().catch(function () {});
  }, 2000);
  window.addEventListener("pagehide", function () { clearInterval(timer); });
})();
</script>
"#;

fn theme_bridge_html() -> String {
    let theme = current_theme();
    let vars = if theme == "dark" {
        THEME_DARK_VARS
    } else {
        THEME_LIGHT_VARS
    };
    THEME_BRIDGE_TEMPLATE
        .replace("__vars__", vars)
        .replace("__light__", THEME_LIGHT_VARS)
        .replace("__dark__", THEME_DARK_VARS)
        .replace("__initial__", theme)
        .replace("__id__", THEME_BRIDGE_ID)
}

/// 把主题桥接塞到 HTML 里：优先紧跟 `<head>`，其次 `<body>`，都没有就放最前面。
fn inject_theme_bridge(html: &[u8]) -> Vec<u8> {
    if html.is_empty() {
        return Vec::new();
    }
    let lower = String::from_utf8_lossy(html).to_ascii_lowercase();
    let at = ["<head", "<body"]
        .iter()
        .filter_map(|tag| lower.find(tag))
        .min()
        .and_then(|idx| lower[idx..].find('>').map(|end| idx + end + 1));
    let anchor = at.unwrap_or(0);
    let mut out = Vec::with_capacity(html.len() + 4096);
    out.extend_from_slice(&html[..anchor]);
    out.extend(theme_bridge_html().into_bytes());
    out.extend_from_slice(&html[anchor..]);
    out
}

/// 极简 HTTP/1.0 GET 转发（插件服务都是 `BaseHTTPRequestHandler` 之类，/// HTTP/1.0 + `Connection: close` 足以读完整个响应体）。
fn forward(port: u16, path: &str) -> Result<(u16, String, Vec<u8>), String> {
    let addr = ("127.0.0.1", port)
        .to_socket_addrs()
        .map_err(|e| e.to_string())?
        .next()
        .ok_or_else(|| "没有可用地址".to_string())?;
    let mut stream = TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT).map_err(|e| e.to_string())?;
    stream
        .set_read_timeout(Some(IO_TIMEOUT))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(IO_TIMEOUT))
        .map_err(|e| e.to_string())?;
    let request = format!(
        "GET {path} HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\nAccept: */*\r\nConnection: close\r\n\r\n"
    );
    stream
        .write_all(request.as_bytes())
        .map_err(|e| e.to_string())?;

    let mut raw = Vec::new();
    stream
        .take(MAX_BODY as u64)
        .read_to_end(&mut raw)
        .map_err(|e| e.to_string())?;

    let split_at = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| "插件服务返回的不是完整 HTTP 响应".to_string())?;
    let head = String::from_utf8_lossy(&raw[..split_at]).to_string();
    let body = raw[split_at + 4..].to_vec();

    let mut lines = head.split("\r\n");
    let status_line = lines.next().unwrap_or("");
    let mut parts = status_line.split_whitespace();
    let _version = parts.next().unwrap_or("");
    let status = parts
        .next()
        .and_then(|code| code.parse::<u16>().ok())
        .ok_or_else(|| "插件服务返回了无法解析的状态行".to_string())?;

    let mut content_type = String::from("text/html; charset=utf-8");
    let chunked = lines.any(|line| {
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("content-type:") {
            content_type = line["content-type:".len()..].trim().to_string();
        }
        lower.trim().starts_with("transfer-encoding:") && lower.contains("chunked")
    });
    let body = if chunked { dechunk(&body) } else { body };

    Ok((status, content_type, body))
}

/// 万一插件服务用 HTTP/1.1 分块编码，这里兜底解一下。
fn dechunk(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut rest = raw;
    loop {
        let Some(pos) = rest.windows(2).position(|w| w == b"\r\n") else {
            break;
        };
        let size_line = String::from_utf8_lossy(&rest[..pos]).to_string();
        let size_hex = size_line.split(';').next().unwrap_or("").trim();
        let Ok(size) = usize::from_str_radix(size_hex, 16) else {
            break;
        };
        rest = &rest[pos + 2..];
        if size == 0 {
            break;
        }
        if rest.len() < size {
            out.extend_from_slice(rest);
            break;
        }
        out.extend_from_slice(&rest[..size]);
        rest = rest.get(size + 2..).unwrap_or(&[]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_port_and_path() {
        assert_eq!(
            parse_target("pusaplugin://p18260.localhost/"),
            Some((18260, "/".to_string()))
        );
        assert_eq!(
            parse_target("pusaplugin://p18260.localhost/select?keyword=a&page=1"),
            Some((18260, "/select?keyword=a&page=1".to_string()))
        );
    }

    #[test]
    fn rejects_unknown_authority() {
        assert_eq!(parse_target("pusaplugin://localhost/"), None);
        assert_eq!(parse_target("pusaplugin://x1.localhost/"), None);
    }

    #[test]
    fn accepts_legacy_path_style_port() {
        assert_eq!(
            parse_target("pusaplugin://localhost/p18260/"),
            Some((18260, "/".to_string()))
        );
        assert_eq!(
            parse_target("pusaplugin://localhost/p18260/select?page=2"),
            Some((18260, "/select?page=2".to_string()))
        );
    }

    #[test]
    fn frame_url_carries_port() {
        assert_eq!(frame_url(18260, ""), "pusaplugin://p18260.localhost/");
        assert_eq!(
            frame_url(18260, "factory-erp-ai"),
            "pusaplugin://p18260.localhost/?__pusa_plugin_id=factory-erp-ai"
        );
    }

    #[test]
    fn decodes_chunked_body() {
        let raw = b"5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n";
        assert_eq!(dechunk(raw), b"hello world".to_vec());
    }

    #[test]
    fn theme_api_is_intercepted() {
        assert!(is_theme_api("/__pusa/theme"));
        assert!(is_theme_api("/__pusa/theme?x=1"));
        assert!(!is_theme_api("/__pusa/theme2"));
        assert!(!is_theme_api("/select?keyword=a"));
    }

    #[test]
    fn theme_api_matches_current_theme() {
        set_current_theme("dark");
        assert_eq!(current_theme(), "dark");
        assert!(theme_api_body().contains("\"theme\":\"dark\""));
        assert!(theme_api_body().contains("\"dark\":true"));
        set_current_theme("light");
        assert_eq!(current_theme(), "light");
        assert!(theme_api_body().contains("\"theme\":\"light\""));
    }

    #[test]
    fn injects_bridge_right_after_head() {
        let html = b"<!doctype html><html><head><title>t</title></head><body>hi</body></html>";
        let out = inject_theme_bridge(html);
        let text = String::from_utf8(out).unwrap();
        let head_end = text.find("<head>").unwrap() + "<head>".len();
        assert!(text[head_end..].starts_with(&format!("<style id=\"{THEME_BRIDGE_ID}\">")));
        assert!(text.contains("<title>t</title>"));
        assert!(text.contains("--pusa-bg"));
    }

    #[test]
    fn injects_bridge_before_body_when_no_head() {
        let html = b"<body class=\"x\">hi</body>";
        let text = String::from_utf8(inject_theme_bridge(html)).unwrap();
        let bridge_at = text.find(THEME_BRIDGE_ID).unwrap();
        assert!(bridge_at > text.find("<body class=\"x\">").unwrap());
        assert!(text.ends_with("hi</body>"));
    }

    #[test]
    fn detects_html_content_type() {
        assert!(is_html("text/html; charset=utf-8"));
        assert!(!is_html("application/json; charset=utf-8"));
    }
}
