//! 浏览器（WASM）下开发者开关与 LLM / API 设置。
#![cfg(target_arch = "wasm32")]

/// Web 外壳向 [`crate::shell::Console`] 内标题栏注入的登录态与页面开关。
#[cfg(feature = "web")]
#[derive(Clone, Copy)]
pub struct ShellChromeCtx {
    pub show_settings_modal: dioxus::prelude::Signal<bool>,
    pub show_admin: dioxus::prelude::Signal<bool>,
    pub me: dioxus::prelude::Signal<Option<protocol::MeResponse>>,
}

/// 顶栏路径输入框与外壳 / 控制台之间的深链通道。
#[cfg(feature = "web")]
#[derive(Clone)]
pub struct WebDeepLinkCtx {
    /// 一次性请求（配合 `tick` 判定新请求）。
    pub request: dioxus::prelude::Signal<Option<deeplink::DeepLink>>,
    pub tick: dioxus::prelude::Signal<u64>,
    /// 输入框展示的可读路径。
    pub path_text: dioxus::prelude::Signal<String>,
    /// 应用一个深链：写状态 + 写地址栏 + 通知控制台。
    pub apply: dioxus::prelude::EventHandler<deeplink::DeepLink>,
}

pub mod auth;
#[cfg(feature = "web")]
pub mod deeplink;

#[cfg(feature = "web")]
pub mod admin;
#[cfg(feature = "web")]
pub mod fs_api;
#[cfg(feature = "web")]
pub mod llm_config;
#[cfg(feature = "web")]
pub mod login;
#[cfg(feature = "web")]
pub mod origin;
#[cfg(feature = "web")]
pub mod password_field;
#[cfg(feature = "web")]
pub mod prefs;
#[cfg(feature = "web")]
pub mod settings;
#[cfg(feature = "web")]
pub mod terminal;
