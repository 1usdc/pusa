//! 桌面 Dioxus 壳（非 WASM）：进程内 Agent、窗口与标题栏。
#![cfg(all(feature = "native", not(target_arch = "wasm32")))]

pub mod agent;
pub mod auth;
pub mod checkpoints;
pub mod chrome;
pub mod files;
pub mod html_preview;
pub mod multi_window;
pub mod office_convert;
pub mod plugin_service;
pub mod plugins;
pub mod terminal;
pub mod updater;
pub mod window;
