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

pub mod auth;

#[cfg(feature = "web")]
pub mod admin;
#[cfg(feature = "web")]
pub mod fs_api;
#[cfg(feature = "web")]
pub mod login;
#[cfg(feature = "web")]
pub mod llm_config;
#[cfg(feature = "web")]
pub mod origin;
#[cfg(feature = "web")]
pub mod password_field;
#[cfg(feature = "web")]
pub mod prefs;
#[cfg(feature = "web")]
pub mod settings;
