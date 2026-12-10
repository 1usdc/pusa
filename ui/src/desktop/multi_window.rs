//! 桌面多窗口：主窗口与「回撤分叉」窗口共用同一套窗口配置。
//!
//! Dioxus 0.7 的桌面入口只会为 `launch(App)` 建一个窗口；再开窗口要自己交一份
//! `VirtualDom` + `Config`。为了让分叉窗口与主窗口长得一样（冷启动骨架、
//! `pusapreview://` 协议、透明标题栏 / 隐藏边框等平台差异），这套 `Config`
//! 从 `desktop/src/main.rs` 下沉到这里，两个入口共用。

use std::borrow::Cow;

use dioxus::desktop::tao::dpi::LogicalSize;
use dioxus::desktop::tao::window::Icon;
use dioxus::desktop::wry::http::Response;
use dioxus::desktop::{Config, WindowBuilder};
use dioxus::prelude::*;

/// 冷启动骨架 index（内联 CSS，窗口出现即可绘出，早于 Dioxus 首帧）。
const BOOT_INDEX_HTML: &str = include_str!("../../assets/boot-index.html");

/// WebView 底色：对齐 `--primary-color-1` / `#f8fafc`，避免 HTML 就绪前白闪。
const WEBVIEW_BG: (u8, u8, u8, u8) = (248, 250, 252, 255);

/// 窗口默认客户区尺寸（逻辑像素）。
const DEFAULT_WINDOW_WIDTH: u32 = 1280;
const DEFAULT_WINDOW_HEIGHT: u32 = 720;

/// 应用窗口标题（各窗口一致；会话名显示在标题栏内的自定义区域，不进 OS 标题）。
const WINDOW_TITLE: &str = "Pusa";

/// 解码后的 RGBA 图标像素。`image` 解码留在 `desktop` 入口，这里只做封装，
/// 于是分叉窗口不必再依赖一次解码。
pub type WindowIconPixels = (Vec<u8>, u32, u32);

fn primary_icon() -> &'static std::sync::OnceLock<WindowIconPixels> {
    static ICON: std::sync::OnceLock<WindowIconPixels> = std::sync::OnceLock::new();
    &ICON
}

fn build_icon() -> Option<Icon> {
    let (rgba, width, height) = primary_icon().get()?;
    Icon::from_rgba(rgba.clone(), *width, *height).ok()
}

/// 一个窗口承载的会话。只有回撤分叉窗口带得上，主窗口读到 `None`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowSeed {
    /// 会话 id：分叉窗口用的是本地生成的占位 id，首轮发送时由 core `ensure_conversation` 落库。
    pub conversation_id: String,
}

/// 在组件体内读取当前窗口的种子；主窗口 / Web 为 `None`。
pub fn current_window_seed() -> Option<WindowSeed> {
    try_use_context::<WindowSeed>()
}

/// 分叉窗口根组件：把 seed 放进 context，其余渲染与主窗口完全一致。
#[component]
fn SeededWindow(seed: WindowSeed) -> Element {
    use_context_provider(move || seed.clone());
    rsx! {
        crate::App {}
    }
}

/// 主窗口配置。调用方（`desktop` 入口）可继续链 `.with_on_window(..)` 做 Dock 图标等事。
pub fn startup_config(icon: Option<WindowIconPixels>) -> Config {
    if let Some(icon) = icon {
        let _ = primary_icon().set(icon);
    }
    config_for(WINDOW_TITLE)
}

/// 与主窗口同构的 `Config`。
fn config_for(title: &str) -> Config {
    Config::new()
        .with_window(window_builder(title))
        .with_background_color(WEBVIEW_BG)
        .with_custom_index(BOOT_INDEX_HTML.to_string())
        .with_custom_protocol(crate::HTML_PREVIEW_PROTOCOL, |_id, request| {
            html_preview_response(&request.uri().to_string())
        })
        // 插件常驻服务内嵌页：`http(s)` 的 iframe 会被 dioxus-desktop 的导航处理器
        // 丢给系统浏览器并取消加载，所以插件页一律走这个自定义协议由 Rust 反代。
        .with_custom_protocol(
            crate::desktop::plugin_service::PROTOCOL_NAME,
            |_id, request| {
                crate::desktop::plugin_service::serve_request(&request.uri().to_string())
            },
        )
}

fn html_preview_response(uri: &str) -> Response<Cow<'static, [u8]>> {
    match crate::serve_html_preview(uri) {
        Ok((mime, body)) => Response::builder()
            .status(200)
            .header("Content-Type", mime)
            .header("Cache-Control", "no-cache")
            .header("Access-Control-Allow-Origin", "*")
            .body(Cow::from(body))
            .unwrap_or_else(|_| Response::new(Cow::from(Vec::<u8>::new()))),
        Err(status) => Response::builder()
            .status(status)
            .header("Content-Type", "text/plain; charset=utf-8")
            .body(Cow::from(b"Not Found".to_vec()))
            .unwrap_or_else(|_| Response::new(Cow::from(Vec::<u8>::new()))),
    }
}

/// 按平台配置 `tao::WindowBuilder`（与 dioxus-desktop 使用的窗口后端一致）。
fn window_builder(title: &str) -> WindowBuilder {
    let mut wb = WindowBuilder::new()
        .with_title(title.to_string())
        .with_inner_size(LogicalSize::new(
            DEFAULT_WINDOW_WIDTH as f64,
            DEFAULT_WINDOW_HEIGHT as f64,
        ))
        .with_resizable(true)
        .with_window_icon(build_icon());

    #[cfg(target_os = "linux")]
    {
        wb = wb.with_decorations(true);
    }

    // macOS：直接走 tao 的 WindowBuilderExtMacOS（非 Dioxus 业务封装）。
    // 透明标题栏 + fullsize content，保留系统红绿灯。
    // traffic_light_inset.y 把标题栏容器高度设为「灯珠高 + y」；y=14 → 约 28pt，与自定义栏同高。
    #[cfg(all(not(target_os = "linux"), target_os = "macos"))]
    {
        use dioxus::desktop::tao::dpi::LogicalPosition;
        use dioxus::desktop::tao::platform::macos::WindowBuilderExtMacOS;
        wb = wb
            .with_transparent(true)
            .with_decorations(true)
            .with_titlebar_transparent(true)
            .with_title_hidden(true)
            .with_titlebar_buttons_hidden(false)
            .with_fullsize_content_view(true)
            .with_has_shadow(true)
            .with_traffic_light_inset(LogicalPosition::new(14.0, 14.0));
    }

    #[cfg(all(not(target_os = "linux"), target_os = "windows"))]
    {
        use dioxus::desktop::tao::platform::windows::WindowBuilderExtWindows;
        wb = wb
            .with_transparent(true)
            .with_decorations(false)
            .with_undecorated_shadow(true);
    }

    #[cfg(all(
        not(target_os = "linux"),
        not(target_os = "macos"),
        not(target_os = "windows")
    ))]
    {
        wb = wb.with_transparent(true).with_decorations(false);
    }

    wb
}

/// 为 `seed` 指向的会话再开一个窗口。
///
/// 必须在窗口事件回调里同步调用：`dioxus::desktop::window()` 取的是当前窗口的上下文。
/// `new_window` 本身只把建窗事件投给事件循环（`PendingWebview::new` 不碰原生 API），
/// 所以在 WebView2 的回调线程里调用同样安全；返回的 pending 句柄这里用不上，丢弃即可
/// （丢句柄不会取消建窗）。
pub fn open_session_window(seed: WindowSeed) {
    let dom = VirtualDom::new_with_props(SeededWindow, SeededWindowProps { seed });
    // 丢弃 pending 句柄不会取消建窗：事件已投给事件循环。
    let _pending = dioxus::desktop::window().new_window(dom, config_for(WINDOW_TITLE));
}
