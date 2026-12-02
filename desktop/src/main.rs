//! 桌面（系统 WebView / wry）入口。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::{Path, PathBuf};

use dioxus::prelude::*;
use ui::{startup_config, App, WindowIconPixels};

// 冷启动骨架与窗口配置（含 `pusapreview://` 协议）在 `ui::desktop::multi_window`，
// 回撤分叉的第二个窗口要用同一套，故不在本文件里拼。

/// 窗口 / Dock 使用处理后的 master：`app-icon.png`
/// （squircle 圆角已烘焙；内容约 82% 画布 / 每侧 ~9% 透明边距，贴近 Dock 邻图标视觉体量）。
fn pusa_icon_png() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/app-icon.png")
}

/// release / 打包后没有控制台：把 panic 写到 `%LOCALAPPDATA%\AnotherClaw\crash.log`。
fn install_release_panic_log() {
    if cfg!(debug_assertions) {
        return;
    }
    std::panic::set_hook(Box::new(|info| {
        let mut dir = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        dir.push("AnotherClaw");
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("crash.log"), format!("{info}\n"));
    }));
}

/// 嵌入带透明边距的 `app-icon.png`（非满铺 `Pusa.png`）；开发态 Dock 由此加载。
#[cfg(target_os = "macos")]
const PUSA_DOCK_ICON_PNG: &[u8] = include_bytes!("../assets/app-icon.png");

// Dioxus 0.7 的 `LaunchBuilder::new` 在部分配置下仍会误报弃用。
#[allow(deprecated)]
fn main() {
    // 必须最先执行：Velopack 在安装 / 卸载 / 更新后首启等钩子场景下可能直接退出或重启进程。
    // 非 Velopack 安装（`dx serve`、旧 DMG）时这里是空操作。
    velopack::VelopackApp::build().run();

    install_release_panic_log();
    let icon_path = pusa_icon_png();

    dioxus::LaunchBuilder::new()
        .with_cfg(desktop! {
            // macOS：切勿在 launch 前调用 sharedApplication——会抢先创建默认
            // NSApplication，破坏 tao 的自定义 APP_CLASS，且 Dock 图标会被后续
            // activation 覆盖。必须在窗口建成后（NSApp 已就绪）再 set。
            startup_config(load_window_icon_pixels(&icon_path)).with_on_window(
                |_window, _dom| {
                    #[cfg(target_os = "macos")]
                    set_macos_dock_icon();
                },
            )
        })
        .launch(App);
}

/// 解码窗口图标为 RGBA 像素；`ui` 侧只负责封成 tao `Icon`，这样分叉窗口可复用同一份解码。
fn load_window_icon_pixels(path: &Path) -> Option<WindowIconPixels> {
    let image = image::open(path).ok()?.into_rgba8();
    let (width, height) = image.dimensions();
    Some((image.into_raw(), width, height))
}

/// 开发态（裸二进制）设置 Dock 图标。打包后的 `.app` 仍走 `Info.plist` / `.icns`。
///
/// 必须在 tao/dioxus 创建窗口之后调用：此时自定义 `NSApplication` 子类与
/// `Regular` activation policy 已就绪，`setApplicationIconImage` 才会生效。
#[cfg(target_os = "macos")]
fn set_macos_dock_icon() {
    use objc2::rc::Retained;
    use objc2::{AnyThread, MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSImage, NSImageScaling, NSImageView,
    };
    use objc2_foundation::{NSData, NSPoint, NSRect};

    let Some(mtm) = MainThreadMarker::new() else {
        eprintln!("warning: Dock icon skipped — not on main thread");
        return;
    };

    let data = NSData::with_bytes(PUSA_DOCK_ICON_PNG);
    let Some(image): Option<Retained<NSImage>> = NSImage::initWithData(NSImage::alloc(), &data)
    else {
        eprintln!("warning: failed to decode embedded Dock icon (app-icon.png)");
        return;
    };
    // 彩色图标，禁止当 template（否则会丢 alpha / 被染色成方块剪影）。
    image.setTemplate(false);

    let app = NSApplication::sharedApplication(mtm);
    // 裸 `cargo run` 进程默认可能不是 Regular；确保 Dock 显示图标位。
    let _ = app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    // SAFETY: `image` 为有效 NSImage；窗口已存在，AppKit 已完成启动。
    unsafe {
        app.setApplicationIconImage(Some(&image));
    }

    // 裸二进制下 Dock 有时不按 PNG alpha 裁切；再挂一层带 alpha 的 NSImageView。
    let tile = app.dockTile();
    let tile_size = tile.size();
    let view = NSImageView::initWithFrame(
        NSImageView::alloc(mtm),
        NSRect::new(NSPoint::ZERO, tile_size),
    );
    view.setImage(Some(&image));
    view.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
    tile.setContentView(Some(&view));
    tile.display();
}
