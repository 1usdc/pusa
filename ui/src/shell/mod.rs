//! 主控制台骨架（布局与交互）。
pub(crate) mod browser;
pub(crate) mod checkpoints_bridge;
mod console;
pub(crate) mod dev_mode;
pub(crate) mod files;
mod llm_enabled;
mod llm_settings;
mod model_provider_detail;
mod plugins;
mod search;
pub mod settings_page;
mod status_bar;
pub(crate) mod style;
pub(crate) mod syntax;
#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
mod textmate;
pub mod theme;
pub mod toast;
#[cfg(all(target_arch = "wasm32", feature = "web"))]
pub(crate) mod xterm_bridge;

pub use theme::FontSize;

pub(crate) use llm_enabled::{
    activate_id_after_toggle, enabled_after_delete, enabled_after_toggle, enabled_after_upsert,
    overlay_enabled_credential_ids, LlmModelsRefresh,
};
#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
pub(crate) use llm_settings::format_llm_settings_error;
pub(crate) use llm_settings::ModelSettingsPanel;
pub use settings_page::{
    FontSizeSettingRow, SettingsInfoRow, SettingsInfoRowView, SettingsNavShell, SettingsSection,
    ThemeSettingRow, SETTINGS_SECTIONS,
};

pub use console::Console;
pub use status_bar::StatusBar;

/// 状态栏「项目名」弹窗选中的待打开项目路径；由 [`Console`] 监听并完成文件树 / 标签页刷新。
#[derive(Clone, Copy)]
pub struct OpenProjectPath(pub dioxus::prelude::Signal<String>);

/// Web 端文件浏览器是否可用（Signal）。由 WebAppShell probe `/v1/fs/list` 成功后 set true。
/// 组件用 `use_context::<FsEnabledCtx>().0()` 读取；值变化自动触发 re-render。
/// Native 端不会注入此 ctx（`fs_available()` 始终返回 true），但结构体定义对所有 target 可见避免 cfg 条件分裂。
#[derive(Clone, Copy)]
pub struct FsEnabledCtx(pub dioxus::prelude::Signal<bool>);
