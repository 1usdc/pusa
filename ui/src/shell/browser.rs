//! Pusa 浏览器：中间栏标签页里的内嵌网页浏览（地址栏 + iframe）。
//!
//! 受站点 `X-Frame-Options` / CSP `frame-ancestors` 限制的页面可能无法嵌入。

use dioxus::prelude::*;
use dioxus_free_icons::icons::bs_icons::BsSendFill;
use dioxus_free_icons::Icon;

/// 中间栏标签栏右键菜单的动作（空页菜单与标签栏菜单共用）。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TabStripMenuAction {
    OpenBrowser,
    ShowSearchBar,
    EditFile,
    PreviewFile,
}

/// 外壳标题栏等请求打开 Pusa 浏览器：递增计数即触发一次。
///
/// 由桌面 / Web 根 shell `use_context_provider`；[`crate::shell::Console`] 订阅后开新标签。
#[derive(Clone, Copy)]
pub struct OpenBrowserTick(pub Signal<u64>);

impl OpenBrowserTick {
    /// 请求打开一个新的 Pusa 浏览器标签。
    pub fn request(mut self) {
        self.0.with_mut(|n| *n = n.wrapping_add(1));
    }
}

/// 浏览器标签标题：未输入网址时为「Pusa 浏览器」，否则显示站点域名
/// （多个浏览器标签并存时靠它区分）。
pub fn browser_tab_title(url: &str) -> String {
    let rest = url
        .trim()
        .split_once("://")
        .map_or(url.trim(), |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() {
        "Pusa 浏览器".to_string()
    } else {
        host.to_string()
    }
}

/// 规范化地址：去空白；没写协议时补 `https://`。空输入返回 `None`。
fn normalize_browser_url(raw: &str) -> Option<String> {
    let t = raw.trim();
    if t.is_empty() {
        return None;
    }
    if t.contains("://") {
        Some(t.to_string())
    } else {
        Some(format!("https://{t}"))
    }
}

/// 中间栏 Pusa 浏览器面板。
///
/// `url` 为当前加载的网址（空串 = 尚未输入，显示空态）；
/// 用户在地址栏回车 / 点「访问」后通过 `on_navigate` 通知上层更新标签状态
/// （从而随 `center_tabs` 一起持久化到操作缓存）。
#[component]
pub fn WebBrowserPane(
    url: String,
    plugin_id: Option<String>,
    mut show_bar: Signal<bool>,
    on_navigate: EventHandler<String>,
) -> Element {
    let mut input_value = use_signal(|| url.clone());

    let mut navigate = move || {
        if let Some(next) = normalize_browser_url(&input_value()) {
            input_value.set(next.clone());
            on_navigate.call(next);
            // 访问完成后收起地址栏，由标签栏菜单再唤出。
            show_bar.set(false);
        }
    };

    let url_is_empty = url.is_empty();
    // 未访问时常驻；访问过后完全隐藏，只有菜单显式唤出才显示。
    let bar_class = if url_is_empty || show_bar() {
        crate::shell::style::WEB_BROWSER_BAR
    } else {
        crate::shell::style::WEB_BROWSER_BAR_HIDDEN
    };
    rsx! {
        section { class: crate::shell::style::WEB_BROWSER_PANE, "data-web-browser-pane": true,
            div { class: bar_class,
                div { class: crate::shell::style::WEB_BROWSER_INPUT_WRAP,
                    input {
                        r#type: "text",
                        class: crate::shell::style::WEB_BROWSER_INPUT,
                        placeholder: "输入网址后回车，例如 example.com",
                        autofocus: url_is_empty,
                        value: "{input_value()}",
                        oninput: move |e| input_value.set(e.value()),
                        onkeydown: move |e| {
                            if e.key() == Key::Enter {
                                e.prevent_default();
                                navigate();
                            }
                        },
                    }
                    button {
                        r#type: "button",
                        class: crate::shell::style::WEB_BROWSER_GO,
                        title: "访问",
                        aria_label: "访问",
                        onclick: move |_| navigate(),
                        Icon { icon: BsSendFill, width: 14, height: 14, fill: "currentColor" }
                    }
                }
            }
            if url.is_empty() {
                div { class: crate::shell::style::WEB_BROWSER_EMPTY,
                    p { "在上方地址栏输入网址，回车后即可在 Pusa 内浏览网页。" }
                }
            } else {
                {browser_frame(url.clone(), plugin_id.clone())}
            }
        }
    }
}

fn browser_frame(url: String, plugin_id: Option<String>) -> Element {
    rsx! {
        iframe {
            class: crate::shell::style::WEB_BROWSER_FRAME,
            src: "{url}",
            title: "Pusa 浏览器",
            "data-pusa-plugin-id": plugin_id.unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_scheme_less_input() {
        assert_eq!(
            normalize_browser_url("example.com").as_deref(),
            Some("https://example.com")
        );
        assert_eq!(
            normalize_browser_url("  huangguoai.com/videos  ").as_deref(),
            Some("https://huangguoai.com/videos")
        );
    }

    #[test]
    fn keeps_explicit_scheme() {
        assert_eq!(
            normalize_browser_url("http://localhost:8080").as_deref(),
            Some("http://localhost:8080")
        );
    }

    #[test]
    fn tab_title_uses_host_or_default() {
        assert_eq!(browser_tab_title(""), "Pusa 浏览器");
        assert_eq!(
            browser_tab_title("https://example.com/a/b?x=1"),
            "example.com"
        );
        assert_eq!(browser_tab_title("http://localhost:8080"), "localhost:8080");
        assert_eq!(browser_tab_title("example.com#top"), "example.com");
    }

    #[test]
    fn rejects_empty_input() {
        assert_eq!(normalize_browser_url("   "), None);
    }
}
