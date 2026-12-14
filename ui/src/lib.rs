//! Dioxus UI：组件、静态资源（见 `assets/`）与 shell。
#![allow(clippy::missing_docs_in_private_items)]

use dioxus::prelude::*;

pub mod shell;
pub use shell::{Console, StatusBar};

mod chat;
mod custom_chat_models;
mod icons;
mod model_presets;
mod persona;
mod version;
#[cfg(target_arch = "wasm32")]
mod web;

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
pub(crate) mod desktop;

/// 本机用户数据目录：Windows `%LOCALAPPDATA%\pusa`、macOS `~/Library/Application Support/pusa`、
/// Linux `~/.local/share/pusa`。与 pusa-core 的用户态数据目录保持一致。
#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
pub fn app_data_dir() -> std::path::PathBuf {
    use std::path::PathBuf;
    let base = dirs::data_local_dir()
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let dir = base.join("pusa");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// 桌面端 `pusapreview://` 自定义协议：给 HTML 文件夹内置预览加载相对资源。
#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
pub fn serve_html_preview(uri: &str) -> Result<(&'static str, Vec<u8>), u16> {
    desktop::html_preview::serve_request(uri)
}

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
pub const HTML_PREVIEW_PROTOCOL: &str = desktop::html_preview::PROTOCOL_NAME;

/// 桌面入口用：主窗口与回撤分叉窗口共用同一套 `Config`。
#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
pub use desktop::multi_window::{startup_config, WindowIconPixels};

// favicon：浏览器原生 .ico（多尺寸打包，桌面浏览器最兼容）
#[cfg(any(
    all(target_arch = "wasm32", feature = "web"),
    all(not(target_arch = "wasm32"), feature = "native")
))]
const FAVICON: Asset = asset!("/assets/icons/favicon.ico");
// apple-touch-icon：iOS Safari「添加到主屏」用，挂最大的 180x180，iOS 会按需缩放
#[cfg(any(
    all(target_arch = "wasm32", feature = "web"),
    all(not(target_arch = "wasm32"), feature = "native")
))]
const APPLE_TOUCH_ICON: Asset = asset!("/assets/icons/apple-touch-icon-180x180.png");
/// 唯一样式产物：`just tailwind` 由 `ui/assets/css/app.css` 生成，勿手改。
#[cfg(any(
    all(target_arch = "wasm32", feature = "web"),
    all(not(target_arch = "wasm32"), feature = "native")
))]
const STYLES_CSS: Asset = asset!("/assets/css/styles.css");

/// 中文正文：Source Han Sans HW SC Regular。
#[cfg(any(
    all(target_arch = "wasm32", feature = "web"),
    all(not(target_arch = "wasm32"), feature = "native")
))]
const SOURCE_HAN_SANS_HWSC_REGULAR: Asset = asset!("/assets/fonts/SourceHanSansHWSC-Regular.otf");
/// 中文加粗：Source Han Sans HW SC Bold。
#[cfg(any(
    all(target_arch = "wasm32", feature = "web"),
    all(not(target_arch = "wasm32"), feature = "native")
))]
const SOURCE_HAN_SANS_HWSC_BOLD: Asset = asset!("/assets/fonts/SourceHanSansHWSC-Bold.otf");

/// 将 `asset!` 解析后的 URL 写入 `@font-face`，与 `rel=preload` 同源，避免 `main.css` 写死 `/assets/fonts/…` 在 dx 下 404/HTML。
#[cfg(any(
    all(target_arch = "wasm32", feature = "web"),
    all(not(target_arch = "wasm32"), feature = "native")
))]
fn source_han_sans_hwsc_font_face_css() -> String {
    format!(
        r#"@font-face{{font-family:"Source Han Sans HW SC";src:url("{regular}")format("opentype");font-weight:400;font-style:normal;font-display:swap;}}@font-face{{font-family:"Source Han Sans HW SC";src:url("{bold}")format("opentype");font-weight:700;font-style:normal;font-display:swap;}}"#,
        regular = SOURCE_HAN_SANS_HWSC_REGULAR,
        bold = SOURCE_HAN_SANS_HWSC_BOLD,
    )
}

#[cfg(all(
    feature = "native",
    not(target_arch = "wasm32"),
    not(target_os = "linux")
))]
#[allow(dead_code)]
fn native_host_shell_style() -> Element {
    rsx! {
        crate::desktop::chrome::NativeHostShellStyle {}
    }
}

#[cfg(not(all(
    feature = "native",
    not(target_arch = "wasm32"),
    not(target_os = "linux")
)))]
#[allow(dead_code)]
fn native_host_shell_style() -> Element {
    rsx! {}
}

/// Web（WASM）：资产与样式；标题栏在 [`shell::Console`] 右侧聊天栏顶部。
///
/// 同时在此处一次性挂载：
/// - [`crate::shell::toast::use_init_toast_ctx`]：注入全局 toast 上下文，让子组件通过
///   `use_toast()` 即可派发四种语义的轻提示；
/// - [`crate::shell::toast::ToastViewport`]：渲染所有 toast 的视口（顶部居中堆叠）。
#[cfg(all(target_arch = "wasm32", feature = "web"))]
#[component]
fn WebAppShell() -> Element {
    use crate::shell::toast::{use_init_toast_ctx, ToastViewport};
    use crate::web::settings::WebSettingsPage;

    let mut show_sidebar = use_signal(|| true);
    let mut show_center = use_signal(|| true);
    let mut show_terminal = use_signal(|| false);
    let mut show_chat = use_signal(|| true);
    let mut chat_history_open = use_signal(|| false);
    let active_file_path = use_signal(|| None::<String>);
    let active_role_name = use_signal(String::new);
    let mut show_settings_modal = use_signal(|| false);
    let mut show_admin = use_signal(|| false);
    let mut settings_section =
        use_signal(|| crate::shell::settings_page::SettingsSection::ModelSettings);
    let developer_mode = use_signal(crate::shell::dev_mode::load);
    // 必须在子组件首次 `use_toast()` 之前调用：把全局 toast ctx 注入到 Dioxus context。
    let _toast_ctx = use_init_toast_ctx();
    let mut me = use_signal(|| None::<protocol::MeResponse>);
    let mut auth_checked = use_signal(|| false);
    let fs_enabled = use_signal(|| false);
    use_context_provider(|| crate::shell::FsEnabledCtx(fs_enabled));
    let llm_models_refresh = use_signal(|| 0u32);
    use_context_provider(|| crate::shell::LlmModelsRefresh(llm_models_refresh));

    // 启动时校验会话；未登录时只渲染登录页，绝不暴露业务 UI。
    use_effect(move || {
        if auth_checked() {
            return;
        }
        let mut fs_enabled_eff = fs_enabled;
        spawn(async move {
            let identity = crate::web::auth::fetch_me().await;
            me.set(identity.clone());
            // 未登录：立即渲染登录页，不必等文件系统探测。
            if identity.is_none() {
                auth_checked.set(true);
                return;
            }

            // 探测 Web 文件浏览器是否可用
            let _ = web_sys::console::log_1(&"[pusa] probe_web_fs_available start".into());
            // admin 或带 Read 权限的用户可以用
            let can_read = match &identity {
                Some(me) => {
                    if me.is_admin {
                        true
                    } else {
                        match crate::web::auth::fetch_available_tools().await {
                            Ok(tools) => {
                                if tools.tools.iter().any(|t| t == "Read") {
                                    true
                                } else {
                                    let _ = web_sys::console::log_1(
                                        &"[pusa] probe: user missing Read tool".into(),
                                    );
                                    false
                                }
                            }
                            Err(e) => {
                                let _ = web_sys::console::log_1(
                                    &format!("[pusa] probe fetch_available_tools failed: {}", e).into(),
                                );
                                false
                            }
                        }
                    }
                }
                None => {
                    let _ = web_sys::console::log_1(
                        &"[pusa] probe: no identity (not logged in)".into(),
                    );
                    false
                }
            };
            let mut ok = false;
            if can_read {
                // 以服务端 PUSA_FS_ROOT 为根（可能不是 "/"），否则非默认部署会全部越界。
                match crate::web::fs_api::fs_get_root().await {
                    Ok(root) if !root.trim().is_empty() => {
                        crate::shell::files::fs_sync_workspace_root(&root);
                        match crate::web::fs_api::fs_list(&root).await {
                            Ok(_) => ok = true,
                            Err(e) => {
                                let _ = web_sys::console::log_1(
                                    &format!("[pusa] probe fs_list failed: {}", e).into(),
                                );
                            }
                        }
                    }
                    Ok(_) => match crate::web::fs_api::fs_list("/").await {
                        Ok(_) => ok = true,
                        Err(e) => {
                            let _ = web_sys::console::log_1(
                                &format!("[pusa] probe fs_list / failed: {}", e).into(),
                            );
                        }
                    },
                    Err(e) => {
                        let _ = web_sys::console::log_1(
                            &format!("[pusa] probe fs_get_root failed: {}", e).into(),
                        );
                    }
                }
            }
            if ok {
                let _ = web_sys::console::log_1(
                    &"[pusa] probe SUCCESS: enabling file browser".into(),
                );
                fs_enabled_eff.set(true);
            }
            // 探测结束再放行界面：文件树 / 搜索首次挂载时就拿到真实 root 与可用状态。
            auth_checked.set(true);
        });
    });

    use_effect(move || {
        crate::shell::dev_mode::sync_body_to(developer_mode());
    });

    use_effect(move || {
        crate::shell::theme::restore_on_launch();
        crate::shell::theme::restore_font_size_on_launch();
    });

    use_context_provider(|| crate::shell::dev_mode::DeveloperMode(developer_mode));
    use_context_provider(|| crate::web::ShellChromeCtx {
        show_settings_modal,
        show_admin,
        me,
    });
    let open_browser_tick = use_signal(|| 0u64);
    use_context_provider(|| crate::shell::browser::OpenBrowserTick(open_browser_tick));
    let open_project_path = use_signal(String::new);
    use_context_provider(|| crate::shell::OpenProjectPath(open_project_path));

    // `?path=` 深链：登录后应用一次，之后窗口显隐变化同步回地址栏。
    let mut deeplink_request = use_signal(|| None::<crate::web::deeplink::DeepLink>);
    let mut deeplink_tick = use_signal(|| 0u64);
    let mut deeplink_path_text = use_signal(|| "/console".to_string());
    let mut deeplink_applied = use_signal(|| false);
    let apply_deeplink = EventHandler::new(move |link: crate::web::deeplink::DeepLink| {
        if let Some(v) = link.w.sidebar {
            show_sidebar.set(v);
        }
        if let Some(v) = link.w.center {
            show_center.set(v);
        }
        if let Some(v) = link.w.chat {
            show_chat.set(v);
        }
        if let Some(v) = link.w.terminal {
            show_terminal.set(v);
        }
        if let Some(v) = link.w.history {
            chat_history_open.set(v);
        }
        let is_settings = link.p == "settings";
        let is_admin = link.p == "admin" && me().as_ref().is_some_and(|m| m.is_admin);
        if is_settings {
            if let Some(section) = link.s.as_deref() {
                settings_section.set(match section {
                    "general" => crate::shell::settings_page::SettingsSection::General,
                    "about" => crate::shell::settings_page::SettingsSection::About,
                    _ => crate::shell::settings_page::SettingsSection::ModelSettings,
                });
            }
        }
        show_settings_modal.set(is_settings);
        show_admin.set(is_admin);
        deeplink_path_text.set(crate::web::deeplink::to_path(&link));
        crate::web::deeplink::write_to_url(&link);
        deeplink_request.set(Some(link));
        deeplink_tick.set(deeplink_tick() + 1);
    });
    use_context_provider(|| crate::web::WebDeepLinkCtx {
        request: deeplink_request,
        tick: deeplink_tick,
        path_text: deeplink_path_text,
        apply: apply_deeplink.clone(),
    });
    use_effect({
        let apply = apply_deeplink.clone();
        move || {
            if !auth_checked() || me().is_none() || deeplink_applied() {
                return;
            }
            deeplink_applied.set(true);
            if let Some(link) = crate::web::deeplink::read_from_url() {
                apply.call(link);
            }
        }
    });
    use_effect(move || {
        if !deeplink_applied() {
            return;
        }
        let mut base = crate::web::deeplink::parse_input(&deeplink_path_text())
            .unwrap_or_else(crate::web::deeplink::DeepLink::console);
        let page = if show_settings_modal() {
            "settings"
        } else if show_admin() {
            "admin"
        } else {
            "console"
        };
        if page == "settings" {
            base.p = "settings".to_string();
            base.s = Some(match settings_section() {
                crate::shell::settings_page::SettingsSection::General => "general".to_string(),
                crate::shell::settings_page::SettingsSection::ModelSettings => "model".to_string(),
                crate::shell::settings_page::SettingsSection::About => "about".to_string(),
            });
        }
        let link = crate::web::deeplink::DeepLink {
            p: page.to_string(),
            w: crate::web::deeplink::WindowFlags {
                sidebar: Some(show_sidebar()),
                center: Some(show_center()),
                chat: Some(show_chat()),
                terminal: Some(show_terminal()),
                history: Some(chat_history_open()),
            },
            ..base
        };
        crate::web::deeplink::write_to_url(&link);
    });

    rsx! {
        document::Title { "Pusa" }
        {native_host_shell_style()}
        document::Link {
            rel: "stylesheet",
            href: "https://fonts.googleapis.com/css2?family=Plus+Jakarta+Sans:wght@400;500;600;700;800&display=swap",
        }
        document::Link {
            rel: "stylesheet",
            href: "https://cdnjs.cloudflare.com/ajax/libs/simple-line-icons/2.5.5/css/simple-line-icons.min.css",
        }
        document::Link {
            rel: "preload",
            href: SOURCE_HAN_SANS_HWSC_REGULAR,
            r#as: "font",
            crossorigin: "anonymous",
        }
        document::Link {
            rel: "preload",
            href: SOURCE_HAN_SANS_HWSC_BOLD,
            r#as: "font",
            crossorigin: "anonymous",
        }
        document::Style { "{source_han_sans_hwsc_font_face_css()}" }
        document::Link { rel: "icon", r#type: "image/x-icon", href: FAVICON }
        document::Link { rel: "apple-touch-icon", sizes: "180x180", href: APPLE_TOUCH_ICON }
        document::Link { rel: "stylesheet", href: STYLES_CSS }
        div {
            class: "app-shell",
            if auth_checked() {
                if me().is_none() {
                    crate::web::login::LoginPage {
                        on_success: EventHandler::new(move |_| {
                            spawn(async move {
                                me.set(crate::web::auth::fetch_me().await);
                            });
                        }),
                    }
                } else {
                    Console {
                        show_sidebar,
                        show_center,
                        show_terminal,
                        show_chat,
                        chat_history_open,
                        active_file_path,
                        active_role_name,
                    }
                    StatusBar { show_terminal, active_file_path, active_role_name }
                    if show_settings_modal() {
                        WebSettingsPage {
                            show_settings_modal,
                            section: settings_section,
                        }
                    }
                    if show_admin() {
                        crate::web::admin::AdminPage {
                            on_close: EventHandler::new(move |_| show_admin.set(false)),
                        }
                    }
                }
            }
            ToastViewport {}
        }
    }
}

#[component]
pub fn App() -> Element {
    #[cfg(all(target_arch = "wasm32", feature = "web"))]
    {
        return rsx! {
            WebAppShell {}
        };
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
    {
        return rsx! {
            crate::desktop::auth::DesktopAppShell {}
        };
    }

    #[cfg(not(any(
        all(target_arch = "wasm32", feature = "web"),
        all(not(target_arch = "wasm32"), feature = "native")
    )))]
    {
        rsx! {}
    }
}
