//! 侧栏扩展市场：已安装扩展 / Open VSX（VS Code 开源扩展），安装到工作区 `extensions/`。

use dioxus::prelude::*;
use dioxus_free_icons::icons::ld_icons::{
    LdCopy, LdDownload, LdExternalLink, LdFolderOpen, LdPlay, LdSearch, LdTrash2,
};
use dioxus_free_icons::Icon;
use keyboard_types::Key;

// rsx 字符串插值只支持简单标识符，组合类名时需先 `use` 进来。
use crate::shell::style::{
    SKILLS_ROW, SKILLS_ROW_SKELETON, SKILLS_SKEL_DESC, SKILLS_SKEL_TITLE, SKILL_GLYPH_LIST_BLUE,
};

/// 一级视图：我的扩展 | 扩展市场。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PluginView {
    Installed,
    Market,
}

/// 需通过 `load_epoch` 拉取的列表来源。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PluginListSource {
    Installed,
    Market,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PluginCard {
    pub id: String,
    pub name: String,
    pub description: String,
    pub source_label: String,
    pub language: Option<String>,
    pub stars: Option<u64>,
    pub mentions: Option<u64>,
    pub homepage: String,
    /// Open VSX `.vsix` 下载 URL。
    pub git_url: String,
    pub installed: bool,
    pub install_key: String,
    pub highlight_priority: bool,
    pub version: Option<String>,
    /// Open VSX 扩展图标 URL；缺省时用名称首字母占位。
    pub icon_url: Option<String>,
    /// manifest 声明了 `can_daemon`：可作为常驻服务启动（仅桌面端生效）。
    pub daemon: bool,
    pub daemon_port: Option<u16>,
    /// 常驻服务页面地址（点「启动」后在新标签页打开）。
    pub daemon_url: Option<String>,
    /// manifest 声明 `access.mode = pusa_proxy` 时的同源 UI 入口。
    pub proxy_url: Option<String>,
}

/// 常驻服务状态（详情页启停按钮的状态展示）。
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct DaemonUi {
    pub state: String,
    pub pid: Option<u32>,
    pub port: Option<u16>,
    pub message: String,
    pub log_path: String,
}

impl DaemonUi {
    fn active(&self) -> bool {
        matches!(self.state.as_str(), "running" | "starting")
    }

    fn label(&self) -> String {
        match self.state.as_str() {
            "running" => match self.port {
                Some(port) => format!("运行中 · 本地端口 {port}"),
                None => "运行中".to_string(),
            },
            "starting" => "启动中…".to_string(),
            "failed" => "启动失败".to_string(),
            _ => "未启动".to_string(),
        }
    }

    fn dot_class(&self) -> &'static str {
        match self.state.as_str() {
            "running" => "bg-emerald-500",
            "starting" => "bg-amber-400",
            "failed" => "bg-red-500",
            _ => "bg-[var(--primary-color-4)]",
        }
    }
}

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
async fn fetch_daemon_ui(id: &str) -> DaemonUi {
    let s = crate::desktop::plugins::daemon_status(id);
    DaemonUi {
        state: s.state.clone(),
        port: s.port,
        ..Default::default()
    }
}

#[cfg(not(all(feature = "native", not(target_arch = "wasm32"))))]
async fn fetch_daemon_ui(id: &str) -> DaemonUi {
    match crate::web::auth::plugin_daemon_status(id).await {
        Ok(json) => {
            let running = json.get("running").and_then(|v| v.as_bool()).unwrap_or(false);
            let port = json.get("port").and_then(|v| v.as_u64()).map(|p| p as u16);
            DaemonUi {
                state: if running { "running".into() } else { "stopped".into() },
                port,
                ..Default::default()
            }
        }
        Err(_) => DaemonUi::default(),
    }
}

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
async fn start_plugin_daemon(id: String) -> Result<(), String> {
    crate::desktop::plugins::daemon_start(&id).await.map(|_| ())
}

#[cfg(not(all(feature = "native", not(target_arch = "wasm32"))))]
async fn start_plugin_daemon(id: String) -> Result<(), String> {
    crate::web::auth::plugin_daemon_start(&id).await.map(|_| ())
}

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
async fn stop_plugin_daemon(id: &str) -> Result<(), String> {
    crate::desktop::plugins::daemon_stop(id).map(|_| ())
}

#[cfg(not(all(feature = "native", not(target_arch = "wasm32"))))]
async fn stop_plugin_daemon(id: &str) -> Result<(), String> {
    crate::web::auth::plugin_daemon_stop(id).await.map(|_| ())
}

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
fn open_plugin_daemon_log(id: &str) -> Result<(), String> {
    crate::desktop::plugins::open_daemon_log(id).map(|_| ())
}

#[cfg(not(all(feature = "native", not(target_arch = "wasm32"))))]
fn open_plugin_daemon_log(_id: &str) -> Result<(), String> {
    Err("Web 端暂无插件日志，请使用桌面版。".into())
}

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
fn plugin_available() -> bool {
    true
}

#[cfg(not(all(feature = "native", not(target_arch = "wasm32"))))]
fn plugin_available() -> bool {
    true
}

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
fn to_card(item: crate::desktop::plugins::PluginItem) -> PluginCard {
    let plugin_id = item.id.clone();
    PluginCard {
        install_key: format!("{}:{}", item.source.as_str(), item.id),
        id: item.id,
        name: item.name,
        description: item.description,
        source_label: item.source.label().into(),
        language: item.language,
        stars: item.stars,
        mentions: item.mentions,
        homepage: item.homepage,
        git_url: item.git_url,
        installed: item.installed,
        highlight_priority: item.highlight_priority,
        version: item.version,
        icon_url: item.icon_url,
        daemon: item.daemon.is_some(),
        daemon_port: item.daemon.as_ref().and_then(|d| d.port),
        daemon_url: item
            .daemon
            .as_ref()
            .and_then(|spec| crate::desktop::plugins::daemon_page_url(spec, &plugin_id)),
        proxy_url: None,
    }
}

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
async fn fetch_list_items(source: PluginListSource) -> Result<Vec<PluginCard>, String> {
    use crate::desktop::plugins::{browse_openvsx_highlight_catalog, list_installed_plugins};

    match source {
        PluginListSource::Market => {
            let items = browse_openvsx_highlight_catalog().await?;
            Ok(items.into_iter().map(to_card).collect())
        }
        PluginListSource::Installed => tokio::task::spawn_blocking(list_installed_plugins)
            .await
            .map_err(|e| format!("读取已安装列表失败：{e}"))
            .map(|list| list.into_iter().map(to_card).collect()),
    }
}

#[cfg(all(target_arch = "wasm32", feature = "web"))]
async fn fetch_list_items(source: PluginListSource) -> Result<Vec<PluginCard>, String> {
    match source {
        PluginListSource::Market => run_openvsx_search(String::new()).await,
        PluginListSource::Installed => {
            let plugins = crate::web::auth::fetch_local_plugins().await?;
            Ok(plugins
                .into_iter()
                .map(|p| PluginCard {
                    install_key: format!("local:{}", p.id),
                    id: p.id,
                    name: p.name,
                    description: p.description,
                    source_label: "服务器本地".to_string(),
                    language: p.language,
                    stars: None,
                    mentions: None,
                    homepage: p.homepage,
                    git_url: String::new(),
                    installed: true,
                    highlight_priority: false,
                    version: p.version,
                    icon_url: p.icon_url,
                    daemon: p.can_daemon,
                    daemon_port: p.daemon_port,
                    daemon_url: None,
                    proxy_url: p.proxy_url,
                })
                .collect())
        }
    }
}

#[cfg(not(any(
    all(feature = "native", not(target_arch = "wasm32")),
    all(target_arch = "wasm32", feature = "web")
)))]
async fn fetch_list_items(source: PluginListSource) -> Result<Vec<PluginCard>, String> {
    match source {
        PluginListSource::Market => run_openvsx_search(String::new()).await,
        PluginListSource::Installed => Ok(Vec::new()),
    }
}

#[cfg(target_arch = "wasm32")]
fn urlencoding_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(target_arch = "wasm32")]
fn is_highlight_text(name: &str, description: &str) -> bool {
    let blob = format!("{} {}", name, description).to_ascii_lowercase();
    [
        "grammar",
        "syntax",
        "highlight",
        "textmate",
        "language",
        "tmlanguage",
    ]
    .iter()
    .any(|k| blob.contains(k))
}

async fn run_openvsx_search(query: String) -> Result<Vec<PluginCard>, String> {
    #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
    {
        let items = crate::desktop::plugins::search_openvsx_extensions(&query).await?;
        Ok(items.into_iter().map(to_card).collect())
    }

    #[cfg(target_arch = "wasm32")]
    {
        #[derive(serde::Deserialize)]
        struct SearchResp {
            #[serde(default)]
            extensions: Vec<SearchItem>,
        }
        #[derive(serde::Deserialize)]
        struct SearchItem {
            #[serde(default)]
            namespace: String,
            #[serde(default)]
            name: String,
            #[serde(default, rename = "displayName")]
            display_name: Option<String>,
            #[serde(default)]
            description: Option<String>,
            #[serde(default)]
            version: Option<String>,
            #[serde(default, rename = "downloadCount")]
            download_count: Option<u64>,
            #[serde(default)]
            url: Option<String>,
            #[serde(default)]
            files: Option<Files>,
            #[serde(default)]
            icon: Option<String>,
        }
        #[derive(serde::Deserialize)]
        struct Files {
            #[serde(default)]
            download: Option<String>,
            #[serde(default)]
            icon: Option<String>,
        }

        async fn one_search(
            q: &str,
            category: Option<&str>,
            size: u32,
        ) -> Result<Vec<SearchItem>, String> {
            let mut url = format!(
                "https://open-vsx.org/api/-/search?size={size}&sortBy=downloadCount&sortOrder=desc"
            );
            if !q.trim().is_empty() {
                url.push_str(&format!("&query={}", urlencoding_encode(q)));
            }
            if let Some(cat) = category {
                url.push_str(&format!("&category={}", urlencoding_encode(cat)));
            }
            let resp = gloo_net::http::Request::get(&url)
                .header("Accept", "application/json")
                .header("User-Agent", "PusaPluginMarket/0.2")
                .send()
                .await
                .map_err(|e| format!("Open VSX 搜索失败：{e}"))?;
            if !(200..300).contains(&resp.status()) {
                return Err(format!("Open VSX 搜索失败（HTTP {}）", resp.status()));
            }
            let parsed: SearchResp = resp
                .json()
                .await
                .map_err(|e| format!("Open VSX 结果解析失败：{e}"))?;
            Ok(parsed.extensions)
        }

        fn to_web_card(item: SearchItem) -> Option<PluginCard> {
            if item.namespace.is_empty() || item.name.is_empty() {
                return None;
            }
            let id = format!("{}.{}", item.namespace, item.name);
            let name = item
                .display_name
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| id.clone());
            let description = item
                .description
                .filter(|d| !d.trim().is_empty())
                .unwrap_or_else(|| "（无描述）".into());
            let highlight = is_highlight_text(&name, &description);
            let homepage = item.url.unwrap_or_else(|| {
                format!(
                    "https://open-vsx.org/extension/{}/{}",
                    item.namespace, item.name
                )
            });
            let files = item.files;
            let download = files
                .as_ref()
                .and_then(|f| f.download.clone())
                .unwrap_or_default();
            let icon_url = files
                .as_ref()
                .and_then(|f| f.icon.clone())
                .filter(|s| !s.trim().is_empty())
                .or_else(|| item.icon.filter(|s| !s.trim().is_empty()))
                .map(|raw| {
                    let raw = raw.trim();
                    if raw.starts_with("https://") || raw.starts_with("http://") {
                        raw.to_string()
                    } else if let Some(ver) = item.version.as_deref().filter(|v| !v.is_empty()) {
                        format!(
                            "https://open-vsx.org/api/{}/{}/{ver}/file/{}",
                            item.namespace,
                            item.name,
                            raw.trim_start_matches("./")
                        )
                    } else {
                        raw.to_string()
                    }
                })
                .filter(|s| s.starts_with("https://") || s.starts_with("http://"));
            Some(PluginCard {
                install_key: format!("openvsx:{id}"),
                id,
                name,
                description,
                source_label: "Open VSX".into(),
                language: if highlight {
                    Some("语法高亮".into())
                } else {
                    None
                },
                stars: item.download_count,
                mentions: None,
                homepage,
                git_url: download,
                installed: false,
                highlight_priority: highlight,
                version: item.version,
                icon_url,
                daemon: false,
                daemon_port: None,
                daemon_url: None,
                proxy_url: None,
            })
        }

        let q = query.trim().to_string();
        let mut by_id = std::collections::HashMap::<String, PluginCard>::new();
        if q.is_empty() {
            for item in one_search("", Some("Programming Languages"), 24).await? {
                if let Some(mut c) = to_web_card(item) {
                    c.highlight_priority = true;
                    by_id.insert(c.id.clone(), c);
                }
            }
            for qq in ["syntax highlight", "grammar"] {
                if let Ok(items) = one_search(qq, None, 10).await {
                    for item in items {
                        if let Some(c) = to_web_card(item) {
                            by_id.entry(c.id.clone()).or_insert(c);
                        }
                    }
                }
            }
        } else {
            if let Ok(items) = one_search(&q, Some("Programming Languages"), 20).await {
                for item in items {
                    if let Some(mut c) = to_web_card(item) {
                        c.highlight_priority = true;
                        by_id.insert(c.id.clone(), c);
                    }
                }
            }
            for item in one_search(&q, None, 30).await? {
                if let Some(c) = to_web_card(item) {
                    by_id.entry(c.id.clone()).or_insert(c);
                }
            }
        }
        let mut out: Vec<PluginCard> = by_id.into_values().collect();
        out.sort_by(|a, b| {
            b.highlight_priority
                .cmp(&a.highlight_priority)
                .then_with(|| b.stars.unwrap_or(0).cmp(&a.stars.unwrap_or(0)))
        });
        Ok(out)
    }

    #[cfg(all(not(target_arch = "wasm32"), not(feature = "native")))]
    {
        let _ = query;
        Err("当前构建不支持 Open VSX 搜索。".into())
    }
}

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
fn card_to_item(card: &PluginCard) -> crate::desktop::plugins::PluginItem {
    use crate::desktop::plugins::{PluginItem, PluginSource};
    PluginItem {
        id: card.id.clone(),
        name: card.name.clone(),
        description: card.description.clone(),
        source: PluginSource::OpenVsx,
        language: card.language.clone(),
        stars: card.stars,
        mentions: card.mentions,
        homepage: card.homepage.clone(),
        git_url: card.git_url.clone(),
        installed: card.installed,
        highlight_priority: card.highlight_priority,
        version: card.version.clone(),
        icon_url: card.icon_url.clone(),
        daemon: card
            .daemon
            .then(|| crate::desktop::plugins::PluginDaemonSpec {
                port: card.daemon_port,
                health_check: None,
                args: Vec::new(),
            }),
    }
}

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
async fn run_install(card: PluginCard) -> Result<String, String> {
    let item = card_to_item(&card);
    let path = crate::desktop::plugins::install_plugin(&item).await?;
    Ok(format!("已安装到 {}", path.display()))
}

#[cfg(not(all(feature = "native", not(target_arch = "wasm32"))))]
async fn run_install(_card: PluginCard) -> Result<String, String> {
    Err("Web 端无法安装到本机 extensions 目录，请使用桌面版。".into())
}

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
fn open_installed_card(card: &PluginCard) -> Result<(), String> {
    crate::desktop::plugins::open_installed_plugin(&card.id)
}

#[cfg(not(all(feature = "native", not(target_arch = "wasm32"))))]
fn open_installed_card(_card: &PluginCard) -> Result<(), String> {
    Err("Web 端无法打开本机目录，请使用桌面版。".into())
}

fn installed_absolute_path(card: &PluginCard) -> Result<String, String> {
    #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
    {
        crate::desktop::plugins::plugin_dir(&card.id).map(|p| p.to_string_lossy().into_owned())
    }
    #[cfg(not(all(feature = "native", not(target_arch = "wasm32"))))]
    {
        Ok(detail_install_path(card))
    }
}

fn copy_installed_path(card: &PluginCard) -> Result<String, String> {
    let path = installed_absolute_path(card)?;
    super::files::fs_clipboard_set_text(&path)?;
    Ok(path)
}

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
fn uninstall_installed_card(card: &PluginCard) -> Result<(), String> {
    crate::desktop::plugins::uninstall_plugin(&card.id)
}

#[cfg(not(all(feature = "native", not(target_arch = "wasm32"))))]
fn uninstall_installed_card(_card: &PluginCard) -> Result<(), String> {
    Err("Web 端无法卸载本机扩展，请使用桌面版。".into())
}

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
async fn run_open_installed(card: PluginCard) -> Result<(), String> {
    tokio::task::spawn_blocking(move || open_installed_card(&card))
        .await
        .unwrap_or_else(|e| Err(format!("打开目录失败：{e}")))
}

#[cfg(not(all(feature = "native", not(target_arch = "wasm32"))))]
async fn run_open_installed(card: PluginCard) -> Result<(), String> {
    open_installed_card(&card)
}

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
async fn run_uninstall(card: PluginCard) -> Result<(), String> {
    tokio::task::spawn_blocking(move || uninstall_installed_card(&card))
        .await
        .unwrap_or_else(|e| Err(format!("卸载任务失败：{e}")))
}

#[cfg(not(all(feature = "native", not(target_arch = "wasm32"))))]
async fn run_uninstall(card: PluginCard) -> Result<(), String> {
    uninstall_installed_card(&card)
}

fn language_meta_label(card: &PluginCard) -> Option<String> {
    let lang = card.language.as_deref()?.trim();
    if lang.is_empty() || lang == "语法高亮" || lang == "语法高亮优先" {
        None
    } else {
        Some(lang.to_string())
    }
}

fn format_meta(card: &PluginCard) -> String {
    let mut parts = vec![card.source_label.clone()];
    if let Some(lang) = language_meta_label(card) {
        parts.push(lang);
    }
    if let Some(ver) = &card.version {
        parts.push(format!("v{ver}"));
    }
    if let Some(stars) = card.stars {
        parts.push(format!("↓{stars}"));
    }
    parts.join(" · ")
}

/// 详情页元信息：不含来源徽章。
fn format_detail_meta(card: &PluginCard) -> String {
    let mut parts = Vec::new();
    if let Some(lang) = language_meta_label(card) {
        parts.push(lang);
    }
    if let Some(ver) = &card.version {
        parts.push(format!("v{ver}"));
    }
    if let Some(stars) = card.stars {
        parts.push(format!("下载 {stars}"));
    }
    parts.join(" · ")
}

fn detail_install_path(card: &PluginCard) -> String {
    format!("extensions/{}/", card.id)
}

fn detail_description(raw: &str, install_path: &str) -> String {
    let t = raw.trim();
    let t = if let Some(rest) = t.strip_prefix("已安装到") {
        rest.trim_start()
    } else {
        t
    };
    if t.is_empty() || t == install_path {
        String::new()
    } else {
        t.to_string()
    }
}

fn upsert_catalog(catalog: &mut Vec<PluginCard>, card: PluginCard) {
    if let Some(existing) = catalog
        .iter_mut()
        .find(|c| c.install_key == card.install_key)
    {
        *existing = card;
    } else {
        catalog.push(card);
    }
}

fn sync_catalog(mut catalog: Signal<Vec<PluginCard>>, cards: &[PluginCard]) {
    catalog.with_mut(|cat| {
        for card in cards {
            upsert_catalog(cat, card.clone());
        }
    });
}

fn mark_catalog_installed(mut catalog: Signal<Vec<PluginCard>>, key: &str, installed: bool) {
    catalog.with_mut(|cat| {
        for card in cat.iter_mut() {
            if card.install_key == key {
                card.installed = installed;
            }
        }
    });
}

fn remove_catalog_card(mut catalog: Signal<Vec<PluginCard>>, key: &str) {
    catalog.with_mut(|cat| {
        cat.retain(|c| c.install_key != key);
    });
}

fn plugin_initial(name: &str) -> String {
    name.chars()
        .find(|c| !c.is_whitespace())
        .map(|c| c.to_uppercase().collect::<String>())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "·".into())
}

#[component]
fn PluginGlyph(icon_url: ReadSignal<Option<String>>, name: String, large: bool) -> Element {
    let mut broken = use_signal(|| false);
    use_effect(move || {
        let _ = icon_url();
        broken.set(false);
    });
    let url = icon_url()
        .as_deref()
        .map(str::trim)
        .filter(|s| {
            !s.is_empty()
                && (s.starts_with("https://")
                    || s.starts_with("http://")
                    || s.starts_with("file://")
                    || s.starts_with("data:"))
        })
        .map(|s| s.to_string());
    let show_img = url.is_some() && !broken();
    let initial = plugin_initial(&name);
    let box_class = if large {
        if show_img {
            crate::shell::style::SKILL_GLYPH_DETAIL_IMG
        } else {
            crate::shell::style::SKILL_GLYPH_DETAIL_BLUE
        }
    } else if show_img {
        crate::shell::style::SKILL_GLYPH_LIST_IMG
    } else {
        crate::shell::style::SKILL_GLYPH_LIST_BLUE
    };
    let letter_class = if large {
        crate::shell::style::SKILL_GLYPH_LETTER_LARGE
    } else {
        crate::shell::style::SKILL_GLYPH_LETTER
    };
    rsx! {
        div { class: "{box_class}",
            if let Some(src) = url.as_ref() {
                if !broken() {
                    img {
                        class: crate::shell::style::SKILL_GLYPH_IMG,
                        src: "{src}",
                        alt: "",
                        onerror: move |_| broken.set(true),
                    }
                } else {
                    span { class: "{letter_class}", "{initial}" }
                }
            } else {
                span { class: "{letter_class}", "{initial}" }
            }
        }
    }
}

#[component]
pub fn PluginDetailPane(
    plugin_key: String,
    catalog: Signal<Vec<PluginCard>>,
    mut refresh_tick: Signal<u64>,
    on_uninstalled: EventHandler<String>,
    /// `(tab_id, title, url, plugin_id)`：在中间栏新标签页打开插件服务页面（启动成功后触发）。
    on_open_service: EventHandler<(String, String, String, Option<String>)>,
) -> Element {
    let toast = super::toast::use_toast();
    #[cfg(all(target_arch = "wasm32", feature = "web"))]
    let chrome = use_context::<crate::web::ShellChromeCtx>();
    #[cfg(all(target_arch = "wasm32", feature = "web"))]
    let daemon_allowed = (chrome.me)().is_some_and(|me| me.is_admin);
    #[cfg(not(all(target_arch = "wasm32", feature = "web")))]
    let daemon_allowed = true;
    let mut installing = use_signal(|| None::<String>);
    let mut uninstalling = use_signal(|| None::<String>);
    // 常驻服务：状态 + 操作中标记 + 轮询 tick（1.5s 一次）。
    let mut daemon_status = use_signal(|| None::<DaemonUi>);
    let mut daemon_busy = use_signal(|| false);
    // 插件代理入口：申请短票据后把同源 URL 交给中间栏。
    let mut proxy_busy = use_signal(|| false);
    #[allow(unused_mut)]
    let mut daemon_tick = use_signal(|| 0u64);

    #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
    use_hook(|| {
        spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                daemon_tick.with_mut(|n| *n = n.wrapping_add(1));
            }
        });
    });

    use_effect({
        let plugin_key = plugin_key.clone();
        move || {
            let _tick = daemon_tick();
            let key = plugin_key.clone();
            let Some(card) = catalog().into_iter().find(|c| c.install_key == key) else {
                daemon_status.set(None);
                return;
            };
            #[cfg(all(target_arch = "wasm32", feature = "web"))]
            let daemon_allowed = (chrome.me)().is_some_and(|me| me.is_admin);
            #[cfg(not(all(target_arch = "wasm32", feature = "web")))]
            let daemon_allowed = true;
            if !card.daemon || !card.installed || !plugin_available() || !daemon_allowed {
                daemon_status.set(None);
                return;
            }
            let id = card.id.clone();
            spawn(async move {
                let next = fetch_daemon_ui(&id).await;
                daemon_status.set(Some(next));
            });
        }
    });

    let card = catalog().into_iter().find(|c| c.install_key == plugin_key);

    rsx! {
        section { class: crate::shell::style::SKILL_DETAIL_PANE,
            if let Some(card) = card {
                {
                    let key = card.install_key.clone();
                    let key_install = key.clone();
                    let key_uninstall = key.clone();
                    let card_install = card.clone();
                    let card_open = card.clone();
                    let card_copy = card.clone();
                    let card_uninstall = card.clone();
                    let card_daemon_start = card.clone();
                    let card_daemon_stop = card.clone();
                    let card_daemon_log = card.clone();
                    let card_daemon_open = card.clone();
                    let card_proxy = card.clone();
                    let homepage = card.homepage.clone();
                    let name = card.name.clone();
                    let path = detail_install_path(&card);
                    let desc = detail_description(&card.description, &path);
                    let meta = format_detail_meta(&card);
                    let installed = card.installed;
                    let available = plugin_available();
                    // 内置插件随 App 发布（只读），不提供卸载入口。
                    let is_bundled = card.source_label == "内置";
                    rsx! {
                        div { class: crate::shell::style::SKILL_DETAIL,
                            div { class: crate::shell::style::SKILL_DETAIL_HEAD,
                                PluginGlyph {
                                    icon_url: card.icon_url.clone(),
                                    name: name.clone(),
                                    large: true,
                                }
                                div { class: crate::shell::style::SKILL_DETAIL_TITLES,
                                    h2 { class: crate::shell::style::SKILL_DETAIL_TITLE, "{name}" }
                                    p { class: crate::shell::style::SKILL_DETAIL_SLUG, "{path}" }
                                }
                            }
                            if !desc.is_empty() {
                                p { class: crate::shell::style::SKILL_DETAIL_DESC, "{desc}" }
                            }
                            if !meta.is_empty() {
                                div { class: "flex flex-wrap gap-[0.45rem] mt-4",
                                    span { class: "px-2 py-[0.22rem] rounded-full text-secondary-3 bg-primary-1 text-[0.68rem] font-[850]", "{meta}" }
                                }
                            }
                            if card.daemon && installed && available && daemon_allowed {
                                {
                                    let status = daemon_status().unwrap_or_default();
                                    let running = status.active();
                                    let busy = daemon_busy();
                                    let start_id = card_daemon_start.id.clone();
                                    let service_tab = card_daemon_open.daemon_url.clone().map(|url| {
                                        (
                                            format!("plugin-service:{}", card_daemon_open.id),
                                            format!("{} · 服务", card_daemon_open.name),
                                            url,
                                            Some(card_daemon_open.id.clone()),
                                        )
                                    });
                                    let service_tab_start = service_tab.clone();
                                    let service_tab_open = service_tab.clone();
                                    let stop_id = card_daemon_stop.id.clone();
                                    let log_id = card_daemon_log.id.clone();
                                    rsx! {
                                        div { class: crate::shell::style::DAEMON_PANEL,
                                            div { class: crate::shell::style::DAEMON_HEAD,
                                                div { class: "flex items-center gap-[0.45rem] min-w-0",
                                                    span { class: "w-[0.5rem] h-[0.5rem] rounded-full shrink-0 {status.dot_class()}" }
                                                    div { class: "min-w-0",
                                                        h3 { class: crate::shell::style::DAEMON_TITLE, "常驻服务" }
                                                        p { class: crate::shell::style::DAEMON_STATUS, "{status.label()}" }
                                                    }
                                                }
                                                div { class: "flex items-center gap-[0.4rem] shrink-0",
                                                    if !running {
                                                        button {
                                                            r#type: "button",
                                                            class: crate::shell::style::DAEMON_BTN,
                                                            disabled: busy,
                                                            title: "以后台常驻进程启动该插件",
                                                            onclick: move |_| {
                                                                if daemon_busy() {
                                                                    return;
                                                                }
                                                                daemon_busy.set(true);
                                                                daemon_status.set(Some(DaemonUi { state: "starting".into(), ..Default::default() }));
                                                                let id = start_id.clone();
                                                                let service_tab_async = service_tab_start.clone();
                                                                spawn(async move {
                                                                    match start_plugin_daemon(id.clone()).await {
                                                                        Ok(_) => {
                                                                            toast.info("常驻服务已启动");
                                                                            if let Some((tab_id, title, url, plugin_id)) = service_tab_async.clone() {
                                                                                on_open_service.call((tab_id, title, url, plugin_id));
                                                                            }
                                                                        }
                                                                        Err(e) => toast.error(format!("启动失败：{e}")),
                                                                    }
                                                                    daemon_status.set(Some(fetch_daemon_ui(&id).await));
                                                                    daemon_busy.set(false);
                                                                });
                                                            },
                                                            Icon { icon: LdPlay }
                                                            "启动"
                                                        }
                                                    } else {
                                                        button {
                                                            r#type: "button",
                                                            class: crate::shell::style::DAEMON_BTN,
                                                            disabled: busy,
                                                            onclick: move |_| {
                                                                if daemon_busy() {
                                                                    return;
                                                                }
                                                                daemon_busy.set(true);
                                                                let id = stop_id.clone();
                                                                spawn(async move {
                                                                    match stop_plugin_daemon(&id).await {
                                                                        Ok(_) => toast.info("常驻服务已关闭"),
                                                                        Err(e) => toast.error(format!("关闭失败：{e}")),
                                                                    }
                                                                    daemon_status.set(Some(fetch_daemon_ui(&id).await));
                                                                    daemon_busy.set(false);
                                                                });
                                                            },
                                                            "关闭"
                                                        }
                                                    }
                                                    if running && service_tab.is_some() {
                                                        button {
                                                            r#type: "button",
                                                            class: crate::shell::style::DAEMON_BTN,
                                                            title: "在新标签页打开插件服务页面",
                                                            onclick: move |_| {
                                                                if let Some((tab_id, title, url, plugin_id)) = service_tab_open.clone() {
                                                                    on_open_service.call((tab_id, title, url, plugin_id));
                                                                }
                                                            },
                                                            Icon { icon: LdExternalLink }
                                                            "访问主页"
                                                        }
                                                    }
                                                    button {
                                                        r#type: "button",
                                                        class: crate::shell::style::DAEMON_BTN,
                                                        title: "查看插件日志",
                                                        onclick: move |_| {
                                                            let id = log_id.clone();
                                                            if let Err(e) = open_plugin_daemon_log(&id) {
                                                                toast.warning(e);
                                                            }
                                                        },
                                                        "日志"
                                                    }
                                                }
                                            }
                                            if !status.message.is_empty() {
                                                p { class: "mt-[0.5rem] mx-0 mb-0 text-[0.72rem] leading-[1.45] text-secondary-3 font-semibold", "{status.message}" }
                                            }
                                        }
                                    }
                                }
                            }
                            if card.proxy_url.is_some() && installed && available {
                                {
                                    let proxy_id = card_proxy.id.clone();
                                    let proxy_name = card_proxy.name.clone();
                                    let open_proxy = on_open_service;
                                    rsx! {
                                        div { class: crate::shell::style::DAEMON_PANEL,
                                            div { class: crate::shell::style::DAEMON_HEAD,
                                                div { class: "flex items-center gap-[0.45rem] min-w-0",
                                                    div { class: "min-w-0",
                                                        h3 { class: crate::shell::style::DAEMON_TITLE, "插件服务" }
                                                        p { class: crate::shell::style::DAEMON_STATUS, "经 Pusa 登录后同源访问" }
                                                    }
                                                }
                                                div { class: "flex items-center gap-[0.4rem] shrink-0",
                                                    button {
                                                        r#type: "button",
                                                        class: crate::shell::style::DAEMON_BTN,
                                                        disabled: proxy_busy(),
                                                        title: "申请短票据并在中间栏打开插件页面",
                                                        onclick: move |_| {
                                                            if proxy_busy() {
                                                                return;
                                                            }
                                                            proxy_busy.set(true);
                                                            let id = proxy_id.clone();
                                                            let name = proxy_name.clone();
                                                            let open = open_proxy.clone();
                                                            spawn(async move {
                                                                #[cfg(target_arch = "wasm32")]
                                                                let result = crate::web::auth::plugin_access(&id).await;
                                                                #[cfg(not(target_arch = "wasm32"))]
                                                                let result: Result<protocol::PluginAccessResponse, String> =
                                                                    Err("插件代理仅 Web 端可用".into());
                                                                match result {
                                                                    Ok(resp) => {
                                                                        toast.info("已获取插件访问票据");
                                                                        let mcp_ready = resp.mcp.status == "ready";
                                                                        open.call((
                                                                            format!("plugin-proxy:{id}"),
                                                                            format!("{name} · 服务"),
                                                                            resp.url,
                                                                            Some(id.clone()),
                                                                        ));
                                                                        if !mcp_ready {
                                                                            toast.warning(format!(
                                                                                "MCP 不可用（{}），仅打开网页预览",
                                                                                resp.mcp.status
                                                                            ));
                                                                        }
                                                                    }
                                                                    Err(e) => toast.error(format!("打开插件失败：{e}")),
                                                                }
                                                                proxy_busy.set(false);
                                                            });
                                                        },
                                                        Icon { icon: LdExternalLink }
                                                        "访问插件"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            div { class: crate::shell::style::SKILL_DETAIL_ACTIONS,
                                if installed {
                                    if available {
                                        button {
                                            r#type: "button",
                                            class: crate::shell::style::BTN_SKILL_EQUIP,
                                            title: "打开安装目录",
                                            onclick: move |_| {
                                                let card = card_open.clone();
                                                spawn(async move {
                                                    match run_open_installed(card).await {
                                                        Ok(()) => {}
                                                        Err(e) => toast.error(e),
                                                    }
                                                });
                                            },
                                            Icon {
                                                icon: LdFolderOpen,
                                                width: 15,
                                                height: 15,
                                                fill: "currentColor",
                                                class: "shrink-0",
                                            }
                                            "打开目录"
                                        }
                                        button {
                                            r#type: "button",
                                            class: crate::shell::style::BTN_SKILL_EQUIP,
                                            title: "复制安装目录绝对路径",
                                            onclick: move |_| {
                                                let card = card_copy.clone();
                                                match copy_installed_path(&card) {
                                                    Ok(path) => {
                                                        toast.success(format!("已复制路径：{path}"));
                                                    }
                                                    Err(e) => toast.error(e),
                                                }
                                            },
                                            Icon {
                                                icon: LdCopy,
                                                width: 15,
                                                height: 15,
                                                fill: "currentColor",
                                                class: "shrink-0",
                                            }
                                            "复制路径"
                                        }
                                        if !is_bundled {
                                            button {
                                                r#type: "button",
                                                class: crate::shell::style::BTN_SKILL_REMOVE,
                                                title: "卸载",
                                                disabled: uninstalling().is_some() || installing().is_some(),
                                                onclick: move |_| {
                                                    let card = card_uninstall.clone();
                                                    let key = key_uninstall.clone();
                                                    uninstalling.set(Some(key.clone()));
                                                    spawn(async move {
                                                        match run_uninstall(card).await {
                                                            Ok(()) => {
                                                                toast.success("已卸载");
                                                                remove_catalog_card(catalog, &key);
                                                                refresh_tick.with_mut(|n| *n += 1);
                                                                on_uninstalled.call(key);
                                                            }
                                                            Err(e) => {
                                                                toast.error(format!("卸载失败：{e}"));
                                                            }
                                                        }
                                                        uninstalling.set(None);
                                                    });
                                                },
                                                Icon {
                                                    icon: LdTrash2,
                                                    width: 15,
                                                    height: 15,
                                                    fill: "currentColor",
                                                    class: "shrink-0",
                                                }
                                                if uninstalling() == Some(key.clone()) {
                                                    "卸载中"
                                                } else {
                                                    "卸载"
                                                }
                                            }
                                        }
                                    }
                                } else if available {
                                    button {
                                        r#type: "button",
                                        class: crate::shell::style::BTN_SKILL_INSTALL,
                                        disabled: installing().is_some(),
                                        onclick: move |_| {
                                            let card = card_install.clone();
                                            let key = key_install.clone();
                                            installing.set(Some(key.clone()));
                                            spawn(async move {
                                                match run_install(card).await {
                                                    Ok(msg) => {
                                                        toast.success(msg);
                                                        mark_catalog_installed(catalog, &key, true);
                                                        refresh_tick.with_mut(|n| *n += 1);
                                                    }
                                                    Err(e) => {
                                                        toast.error(format!("安装失败：{e}"));
                                                    }
                                                }
                                                installing.set(None);
                                            });
                                        },
                                        Icon {
                                            icon: LdDownload,
                                            width: 15,
                                            height: 15,
                                            fill: "currentColor",
                                            class: "shrink-0",
                                        }
                                        if installing() == Some(key.clone()) {
                                            "安装中"
                                        } else {
                                            "安装"
                                        }
                                    }
                                } else if !homepage.is_empty() {
                                    a {
                                        class: crate::shell::style::BTN_SKILL_INSTALL,
                                        href: "{homepage}",
                                        target: "_blank",
                                        rel: "noopener noreferrer",
                                        Icon {
                                            icon: LdExternalLink,
                                            width: 15,
                                            height: 15,
                                            fill: "currentColor",
                                            class: "shrink-0",
                                        }
                                        "在浏览器打开"
                                    }
                                } else {
                                    button {
                                        r#type: "button",
                                        class: crate::shell::style::BTN_SKILL_INSTALLED,
                                        disabled: true,
                                        "请使用桌面版安装"
                                    }
                                }
                            }
                        }
                    }
                }
            } else {
                div { class: crate::shell::style::SKILL_DETAIL_EMPTY,
                    Icon {
                        icon: LdDownload,
                        width: 40,
                        height: 40,
                        fill: "currentColor",
                        class: crate::shell::style::SKILL_EMPTY_ICON,
                    }
                    h3 { class: crate::shell::style::SKILL_DETAIL_EMPTY_H3, "扩展" }
                    p { class: crate::shell::style::SKILL_DETAIL_EMPTY_P, "该扩展已不在当前列表中，可重新搜索后打开。" }
                }
            }
        }
    }
}

#[component]
pub fn SidebarPluginMarket(
    mut selected_key: Signal<Option<String>>,
    mut catalog: Signal<Vec<PluginCard>>,
    refresh_tick: Signal<u64>,
    on_open: EventHandler<(String, String)>,
) -> Element {
    let mut plugin_view = use_signal(|| PluginView::Installed);
    let mut search = use_signal(String::new);
    let mut items = use_signal(Vec::<PluginCard>::new);
    let mut search_items = use_signal(Vec::<PluginCard>::new);
    let mut search_query_done = use_signal(|| None::<String>);
    let mut loading = use_signal(|| false);
    let mut search_loading = use_signal(|| false);
    let mut loaded_source = use_signal(|| None::<PluginListSource>);
    let mut load_epoch = use_signal(|| 0_u64);
    let mut search_trigger = use_signal(|| 0_u64);
    let mut error = use_signal(|| None::<String>);
    let mut search_error = use_signal(|| None::<String>);

    let active_source = use_memo(move || {
        if plugin_view() == PluginView::Installed {
            Some(PluginListSource::Installed)
        } else {
            Some(PluginListSource::Market)
        }
    });

    use_effect(move || {
        let tick = refresh_tick();
        if tick == 0 {
            return;
        }
        loaded_source.set(None);
        load_epoch.with_mut(|n| *n += 1);
    });

    use_effect(move || {
        let cat = catalog();
        search_items.with_mut(|list| {
            for c in list.iter_mut() {
                if let Some(found) = cat.iter().find(|x| x.install_key == c.install_key) {
                    c.installed = found.installed;
                }
            }
        });
    });

    use_effect(move || {
        let _epoch = load_epoch();
        let Some(source) = active_source() else {
            return;
        };
        if loaded_source() == Some(source) {
            return;
        }
        // 市场页若正在展示关键词搜索结果，不覆盖为默认榜单。
        if source == PluginListSource::Market
            && search_query_done()
                .as_ref()
                .map(|q| !q.trim().is_empty())
                .unwrap_or(false)
        {
            return;
        }
        loading.set(true);
        error.set(None);
        spawn(async move {
            match fetch_list_items(source).await {
                Ok(list) => {
                    sync_catalog(catalog, &list);
                    items.set(list);
                    error.set(None);
                    loaded_source.set(Some(source));
                }
                Err(e) => {
                    items.set(Vec::new());
                    error.set(Some(e));
                    loaded_source.set(None);
                }
            }
            loading.set(false);
        });
    });

    use_effect(move || {
        let trigger = search_trigger();
        if trigger == 0 {
            return;
        }
        let Some(query) = search_query_done() else {
            return;
        };
        if query.trim().is_empty() {
            return;
        }
        search_loading.set(true);
        search_error.set(None);
        spawn(async move {
            match run_openvsx_search(query).await {
                Ok(list) => {
                    sync_catalog(catalog, &list);
                    search_items.set(list);
                    search_error.set(None);
                }
                Err(e) => {
                    search_items.set(Vec::new());
                    search_error.set(Some(e));
                }
            }
            search_loading.set(false);
        });
    });

    let on_market = use_memo(move || plugin_view() == PluginView::Market);
    let on_installed = use_memo(move || plugin_view() == PluginView::Installed);

    let showing_search = use_memo(move || {
        on_market()
            && search_query_done()
                .as_ref()
                .map(|q| !q.trim().is_empty())
                .unwrap_or(false)
    });

    let filtered = use_memo(move || {
        if showing_search() {
            return search_items();
        }
        let q = search().trim().to_lowercase();
        items()
            .into_iter()
            .filter(|card| {
                if q.is_empty() {
                    return true;
                }
                card.name.to_lowercase().contains(&q)
                    || card.description.to_lowercase().contains(&q)
                    || card.id.to_lowercase().contains(&q)
                    || card
                        .language
                        .as_ref()
                        .map(|l| l.to_lowercase().contains(&q))
                        .unwrap_or(false)
            })
            .collect::<Vec<_>>()
    });

    let list_loading = if showing_search() {
        search_loading()
    } else {
        loading()
    };
    let list_error = if showing_search() {
        search_error()
    } else {
        error()
    };
    let has_list_error = list_error.is_some();

    rsx! {
        div { class: crate::shell::style::SKILLS_PANEL,
            div { class: crate::shell::style::SKILLS_SEARCH,
                Icon {
                    icon: LdSearch,
                    width: 14,
                    height: 14,
                    fill: "currentColor",
                    class: "shrink-0 text-secondary-3 opacity-75",
                }
                input {
                    r#type: "search",
                    class: crate::shell::style::SKILLS_SEARCH_INPUT,
                    value: "{search()}",
                    placeholder: if on_installed() {
                        "筛选已安装扩展"
                    } else {
                        "搜索 Open VSX（Enter）"
                    },
                    oninput: move |e| {
                        let v = e.value();
                        search.set(v.clone());
                        if on_market() && v.trim().is_empty() {
                            search_query_done.set(None);
                            search_items.set(Vec::new());
                            search_error.set(None);
                        }
                    },
                    onkeydown: move |e: KeyboardEvent| {
                        if e.key() != Key::Enter {
                            return;
                        }
                        e.prevent_default();
                        let q = search().trim().to_string();
                        selected_key.set(None);
                        if on_installed() {
                            return;
                        }
                        if q.is_empty() {
                            search_query_done.set(None);
                            search_items.set(Vec::new());
                            search_error.set(None);
                            loaded_source.set(None);
                            load_epoch.with_mut(|n| *n += 1);
                            return;
                        }
                        search_query_done.set(Some(q));
                        search_trigger.with_mut(|n| *n += 1);
                    },
                }
            }
            div { class: crate::shell::style::SKILLS_TOGGLE,
                button {
                    r#type: "button",
                    class: crate::shell::style::SKILLS_TOGGLE_BTN,
                    "data-active": on_installed(),
                    onclick: move |_| {
                        if plugin_view() == PluginView::Installed {
                            return;
                        }
                        plugin_view.set(PluginView::Installed);
                        selected_key.set(None);
                        loaded_source.set(None);
                        load_epoch.with_mut(|n| *n += 1);
                    },
                    "我的扩展"
                }
                button {
                    r#type: "button",
                    class: crate::shell::style::SKILLS_TOGGLE_BTN,
                    "data-active": on_market(),
                    onclick: move |_| {
                        if plugin_view() == PluginView::Market {
                            return;
                        }
                        plugin_view.set(PluginView::Market);
                        selected_key.set(None);
                        loaded_source.set(None);
                        load_epoch.with_mut(|n| *n += 1);
                    },
                    "扩展市场"
                }
            }
            if list_loading {
                div { class: crate::shell::style::SKILLS_LIST,
                    for _ in 0..4 {
                        div { class: "{SKILLS_ROW} {SKILLS_ROW_SKELETON}",
                            div { class: "{SKILL_GLYPH_LIST_BLUE} ac-skeleton-base" }
                            div { class: crate::shell::style::SKILLS_LIST_BODY,
                                div { class: "{SKILLS_SKEL_TITLE} ac-skeleton-base" }
                                div { class: "{SKILLS_SKEL_DESC} ac-skeleton-base" }
                            }
                        }
                    }
                }
            } else {
                if let Some(err) = list_error.as_ref() {
                    div { class: crate::shell::style::SKILLS_BANNER_ERROR, "{err}" }
                }
                if filtered().is_empty() && !has_list_error {
                    div { class: crate::shell::style::SKILLS_EMPTY,
                        if on_installed() {
                            if search().trim().is_empty() {
                                "暂无已安装扩展，去「扩展市场」浏览。"
                            } else {
                                "没有匹配的扩展"
                            }
                        } else if showing_search() {
                            "没有匹配的 Open VSX 扩展"
                        } else {
                            "暂无扩展，可输入关键词后按 Enter 搜索"
                        }
                    }
                } else if !filtered().is_empty() {
                    div { class: crate::shell::style::SKILLS_SECTION_HEADER,
                        span {
                            if on_installed() {
                                "我的扩展"
                            } else if showing_search() {
                                "Open VSX 搜索"
                            } else {
                                "Open VSX"
                            }
                        }
                    }
                    div { class: crate::shell::style::SKILLS_LIST,
                        for card in filtered() {
                            {
                                let meta = format_meta(&card);
                                let key = card.install_key.clone();
                                let key_select = key.clone();
                                let title = card.name.clone();
                                let card_open = card.clone();
                                let is_selected = selected_key() == Some(key.clone());
                                rsx! {
                                    div {
                                        class: crate::shell::style::SKILLS_ROW,
                                        "data-selected": is_selected,
                                        onclick: move |_| {
                                            catalog.with_mut(|cat| {
                                                upsert_catalog(cat, card_open.clone());
                                            });
                                            on_open.call((key_select.clone(), title.clone()));
                                        },
                                        PluginGlyph {
                                            icon_url: card.icon_url.clone(),
                                            name: card.name.clone(),
                                            large: false,
                                        }
                                        div { class: crate::shell::style::SKILLS_LIST_BODY,
                                            div { class: crate::shell::style::SKILLS_LIST_TITLE, "{card.name}" }
                                            div { class: crate::shell::style::SKILLS_LIST_DESC, "{card.description}" }
                                            div { class: crate::shell::style::SKILLS_LIST_META, "{meta}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
