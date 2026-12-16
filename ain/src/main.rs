//! AI-N 原生移动端（Android / iOS）：登录 + 聊天。
//!
//! 界面参考 superbot web app（app.superbot.gg/chat）的视觉语言：
//! 中性深底 + 用户消息圆角气泡 + 助手回复无气泡直排 + 圆角对话框式输入区。
//! 数据层走 [`api`]（reqwest + SSE），AI 由 AI-N Workers 云服务转发。

mod api;
mod store;

use api::WorkersClient;
use base64::Engine;
use dioxus::prelude::*;
use store::Prefs;

/// 应用 Logo 原始字节（编译期内嵌，不依赖 dx 资源打包）。
/// 白圆黑图：暗色模式下显示；黑圆白图：亮色模式下显示。
const LOGO_FOR_DARK_BYTES: &[u8] = include_bytes!("../assets/logo-dark.png");
const LOGO_FOR_LIGHT_BYTES: &[u8] = include_bytes!("../assets/logo-light.png");

/// 系统是否为亮色模式（App 启动时通过 matchMedia 检测写入）。
static LIGHT_THEME: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn light() -> bool {
    LIGHT_THEME.load(std::sync::atomic::Ordering::SeqCst)
}

/// 当前模式对应的 Logo data URL（base64），两个版本各自缓存。
fn app_icon_data_url() -> &'static str {
    static DARK: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    static LIGHT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let encode = |bytes: &[u8]| {
        format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(bytes)
        )
    };
    if light() {
        LIGHT.get_or_init(|| encode(LOGO_FOR_LIGHT_BYTES))
    } else {
        DARK.get_or_init(|| encode(LOGO_FOR_DARK_BYTES))
    }
}

// —— 视觉 Token（取自 superbot web app 计算样式；亮色模式给对应中性值）——

fn bg() -> &'static str {
    if light() { "#ffffff" } else { "#0a0a0a" }
}
/// 面板/气泡/输入框外壳底色
fn panel() -> &'static str {
    if light() { "#f4f4f5" } else { "#1a1a1c" }
}
/// 输入框内层底色（比面板再深/再浅一层）
fn field_bg() -> &'static str {
    if light() { "#ffffff" } else { "#0a0a0b" }
}
fn border() -> &'static str {
    if light() { "#e4e4e7" } else { "#1e1e21" }
}
fn text() -> &'static str {
    if light() { "#18181b" } else { "#e6e8ee" }
}
fn muted() -> &'static str {
    if light() { "#71717a" } else { "#b0b4bf" }
}
/// 主按钮 / 发送键底色（只保留黑白层级，不引入彩色）
fn accent_bg() -> &'static str {
    if light() { "#18181b" } else { "#e6e8ee" }
}
fn accent_fg() -> &'static str {
    if light() { "#ffffff" } else { "#0a0a0a" }
}
/// 幽灵按钮底色
fn ghost() -> &'static str {
    if light() {
        "rgba(0,0,0,0.05)"
    } else {
        "rgba(255,255,255,0.07)"
    }
}
fn danger() -> &'static str {
    if light() { "#dc2626" } else { "#f23f42" }
}

/// 全局样式：字体、Markdown 排版（助手回复 13px 直排，代码块深色卡片）。
fn global_css() -> String {
    format!(
        "html,body{{margin:0;padding:0;height:100%;background:{bg};}}\
         *{{-webkit-tap-highlight-color:transparent;}}\
         body{{font-family:'SF Pro Rounded',ui-rounded,Inter,system-ui,-apple-system,'Segoe UI',sans-serif;}}\
         textarea,input{{font-family:inherit;}}\
         textarea:focus,input:focus{{outline:none;}}\
         .ain-md{{font-size:13px;line-height:19px;color:{text};word-break:break-word;}}\
         .ain-md p{{margin:0 0 10px;}}\
         .ain-md p:last-child{{margin-bottom:0;}}\
         .ain-md h1,.ain-md h2,.ain-md h3,.ain-md h4{{font-size:15px;font-weight:600;margin:14px 0 8px;}}\
         .ain-md ul,.ain-md ol{{margin:0 0 10px;padding-left:20px;}}\
         .ain-md li{{margin:2px 0;}}\
         .ain-md pre{{background:{panel};border:1px solid {border};border-radius:8px;padding:10px;\
         overflow-x:auto;font-size:12px;line-height:1.55;margin:0 0 10px;}}\
         .ain-md code{{font-family:ui-monospace,SFMono-Regular,Menlo,monospace;font-size:12px;}}\
         .ain-md :not(pre)>code{{background:{panel};border-radius:4px;padding:1px 4px;}}\
         .ain-md a{{color:inherit;text-decoration:underline;}}\
         .ain-md blockquote{{margin:0 0 10px;padding-left:10px;border-left:2px solid {border};color:{muted};}}\
         .ain-md table{{border-collapse:collapse;font-size:12px;display:block;overflow-x:auto;}}\
         .ain-md th,.ain-md td{{border:1px solid {border};padding:4px 8px;}}\
         .ain-md img{{max-width:100%;border-radius:8px;}}\
         .ain-feed::-webkit-scrollbar{{width:0;height:0;}}\
         @keyframes ain-loading{{0%{{left:-40%}}100%{{left:100%}}}}\
         @keyframes ain-blink{{0%,100%{{opacity:.25}}50%{{opacity:1}}}}",
        bg = bg(),
        panel = panel(),
        border = border(),
        text = text(),
        muted = muted(),
    )
}

/// 输入框样式
fn input_style() -> String {
    format!(
        "display:block;width:100%;box-sizing:border-box;padding:10px 12px;border-radius:8px;\
         border:1px solid {border};background:{field};color:{text};font-size:15px;outline:none;",
        border = border(),
        field = field_bg(),
        text = text(),
    )
}

/// 主按钮样式（黑底白字 / 暗色下白底黑字）
fn primary_btn() -> String {
    format!(
        "display:flex;align-items:center;justify-content:center;width:100%;padding:11px 14px;\
         border:0;border-radius:8px;background:{bgc};color:{fgc};font-size:15px;font-weight:500;\
         cursor:pointer;",
        bgc = accent_bg(),
        fgc = accent_fg(),
    )
}

/// 幽灵胶囊按钮（模式 / 模型标签）
fn chip() -> String {
    format!(
        "display:inline-flex;align-items:center;gap:4px;padding:4px 10px;border:0;\
         border-radius:999px;background:{ghost};color:{muted};font-size:12px;cursor:pointer;",
        ghost = ghost(),
        muted = muted(),
    )
}

/// 三个页面用枚举切换，不引入 router（移动端没有浏览器地址栏需要同步）。
#[derive(Clone, PartialEq)]
enum Route {
    Login,        // 首页：登录 / 访客
    EmailLogin,   // 账号密码表单
    Chat(String), // 主页面：聊天（本地会话，AI 走 AI-N Workers 云服务）
}

/// 登录成功后的连接上下文。
#[derive(Clone, PartialEq)]
struct Session {
    server: String,
    token: String,
    username: String,
    model: String,
}

impl Session {
    fn api(&self) -> WorkersClient {
        WorkersClient::new(&self.token)
    }
}

/// 一个待发送/已发送的附件：图片（data URL）或文本文件正文。
#[derive(Clone, PartialEq)]
struct Attachment {
    name: String,
    image: Option<String>,
    text: Option<String>,
}

/// 聊天页的一条气泡。`pending` 表示正在流式生成。
#[derive(Clone, PartialEq)]
struct ChatMsg {
    role: String,
    text: String,
    pending: bool,
    attachments: Vec<Attachment>,
}

impl ChatMsg {
    fn new(role: &str, text: String, pending: bool) -> Self {
        Self {
            role: role.to_string(),
            text,
            pending,
            attachments: Vec::new(),
        }
    }

    /// 转成 API 消息：文本文件内联成代码块，图片走多模态 image_url。
    fn to_api(&self) -> api::ChatMessage {
        let mut text = self.text.clone();
        for a in &self.attachments {
            if let Some(body) = &a.text {
                // 单个文件最多带 8000 字符，避免把上下文塞爆。
                let truncated: String = body.chars().take(8000).collect();
                text.push_str(&format!(
                    "\n\n【附件 {}】\n```\n{}\n```",
                    a.name, truncated
                ));
            }
        }
        api::ChatMessage {
            role: self.role.clone(),
            text,
            images: self
                .attachments
                .iter()
                .filter_map(|a| a.image.clone())
                .collect(),
        }
    }
}

/// JS 文件选择器返回的一项。
#[derive(serde::Deserialize)]
struct PickedFile {
    name: String,
    #[serde(rename = "dataUrl")]
    data_url: Option<String>,
    text: Option<String>,
    #[serde(default)]
    unsupported: bool,
    #[serde(rename = "tooLarge", default)]
    too_large: bool,
}

/// 文件选择器（Photo library / Camera / Choose a file 共用）。
/// `capture` 传 Some("environment") 时移动端直接唤起相机。
fn file_picker_js(accept: &str, capture: Option<&str>) -> String {
    let capture = match capture {
        Some(c) => format!("\"{c}\""),
        None => "null".to_string(),
    };
    format!(
        r#"
const input = document.createElement("input");
input.type = "file";
input.accept = {accept:?};
input.multiple = true;
const capture = {capture};
if (capture) input.setAttribute("capture", capture);
input.style.position = "fixed";
input.style.left = "-9999px";
document.body.appendChild(input);
const files = await new Promise((resolve) => {{
  let settled = false;
  const finish = (v) => {{ if (!settled) {{ settled = true; resolve(v); }} }};
  input.onchange = () => finish(Array.from(input.files || []));
  input.oncancel = () => finish([]);
  // 用户取消选择：窗口重新聚焦且没有文件时返回空数组。
  // 加 document.hasFocus() 是为了避免原生对话框刚弹出就被误判成取消。
  window.addEventListener("focus", () => {{
    setTimeout(() => {{
      if (document.hasFocus() && (!input.files || input.files.length === 0)) finish([]);
    }}, 600);
  }}, {{ once: true }});
  input.click();
}});
const out = [];
for (const f of files.slice(0, 6)) {{
  if (f.size > 10 * 1024 * 1024) {{ out.push({{ name: f.name, tooLarge: true }}); continue; }}
  const isImage = (f.type || "").startsWith("image/");
  const isText = (f.type || "").startsWith("text/") ||
    /\.(rs|py|js|ts|tsx|jsx|json|toml|md|txt|css|html|yml|yaml|xml|sql|sh|ps1|c|h|cpp|java|go|rb|swift|kt|vue|lock)$/i.test(f.name);
  try {{
    if (isImage) {{
      const dataUrl = await new Promise((res) => {{
        const r = new FileReader();
        r.onload = () => res(r.result);
        r.onerror = () => res(null);
        r.readAsDataURL(f);
      }});
      if (dataUrl) out.push({{ name: f.name, mime: f.type, dataUrl }});
    }} else if (isText) {{
      const text = await f.text();
      out.push({{ name: f.name, mime: f.type, text }});
    }} else {{
      out.push({{ name: f.name, unsupported: true }});
    }}
  }} catch (e) {{ out.push({{ name: f.name, unsupported: true }}); }}
}}
try {{ input.remove(); }} catch (e) {{}}
return JSON.stringify(out);
"#,
        accept = accept,
        capture = capture
    )
}

/// 读剪贴板：优先图片（截图），否则文本。
const CLIPBOARD_JS: &str = r#"
const out = [];
const toDataUrl = (blob) => new Promise((res) => {
  const r = new FileReader();
  r.onload = () => res(r.result);
  r.onerror = () => res(null);
  r.readAsDataURL(blob);
});
try {
  if (navigator.clipboard && navigator.clipboard.read) {
    const items = await navigator.clipboard.read();
    for (const item of items) {
      for (const type of item.types) {
        if (type.startsWith("image/")) {
          const blob = await item.getType(type);
          const dataUrl = await toDataUrl(blob);
          if (dataUrl) out.push({ name: "clipboard-" + Date.now() + ".png", mime: type, dataUrl });
        }
      }
    }
  }
} catch (e) {}
if (out.length === 0) {
  try {
    const text = await navigator.clipboard.readText();
    if (text && text.trim()) out.push({ name: "剪贴板文本.txt", mime: "text/plain", text });
  } catch (e) {}
}
return JSON.stringify(out);
"#;

/// 执行一段取文件的 JS，把结果追加到附件列表。
fn pick_and_attach(js: String, mut attachments: Signal<Vec<Attachment>>, mut error: Signal<String>) {
    spawn(async move {
        match document::eval(&js).join::<String>().await {
            Ok(raw) => {
                let files: Vec<PickedFile> = serde_json::from_str(&raw).unwrap_or_default();
                for f in files {
                    if f.too_large {
                        error.set(format!("{} 超过 10MB，先压缩再发", f.name));
                        continue;
                    }
                    if f.unsupported {
                        error.set(format!("暂不支持 {} 这种文件（支持图片和文本/代码文件）", f.name));
                        continue;
                    }
                    let att = if let Some(url) = f.data_url {
                        Attachment {
                            name: f.name,
                            image: Some(url),
                            text: None,
                        }
                    } else if let Some(t) = f.text {
                        Attachment {
                            name: f.name,
                            image: None,
                            text: Some(t),
                        }
                    } else {
                        continue;
                    };
                    error.set(String::new());
                    attachments.write().push(att);
                }
            }
            Err(e) => error.set(format!("读取文件失败：{e}")),
        }
    });
}

fn main() {
    use dioxus::prelude::*;

    // 桌面预览：单实例 + 热启动。
    // 若已有实例在跑（端口被占），发 "show" 唤起它的窗口后直接退出，避免冷启动。
    #[cfg(feature = "preview-desktop")]
    {
        use std::io::{Read, Write};
        match std::net::TcpListener::bind(("127.0.0.1", SINGLE_INSTANCE_PORT)) {
            Ok(listener) => {
                // 我们是第一个实例：后台线程监听 "show" 命令。
                std::thread::spawn(move || {
                    for stream in listener.incoming() {
                        if let Ok(mut stream) = stream {
                            let _ = stream.read_to_string(&mut String::new());
                            SHOW_WINDOW.store(true, std::sync::atomic::Ordering::SeqCst);
                        }
                    }
                });
            }
            Err(_) => {
                // 已有实例：发 show 唤起它，然后退出。
                if let Ok(mut stream) =
                    std::net::TcpStream::connect(("127.0.0.1", SINGLE_INSTANCE_PORT))
                {
                    let _ = stream.write_all(b"show");
                }
                return;
            }
        }
    }

    // 桌面预览（Windows/macOS/Linux）：用 LaunchBuilder + desktop! 宏设窗口为手机尺寸。
    // 打包到 Android/iOS 时没有 desktop feature → desktop! 宏自动跳过，只跑 dioxus::launch(App)。
    dioxus::LaunchBuilder::new()
        .with_cfg(desktop! {
            // desktop! 宏：仅 desktop feature 开启时编译
            use dioxus_desktop::{Config, LogicalSize, WindowBuilder, WindowCloseBehaviour};
            Config::new()
                // 点关闭按钮时隐藏窗口而非退出，实现「常驻」；配合 2h 不活动才真正退出。
                .with_close_behaviour(WindowCloseBehaviour::WindowHides)
                .with_exits_when_last_window_closes(false)
                .with_window(
                    WindowBuilder::new()
                        .with_title("AI-N Preview")
                        // iPhone 14 / Pixel 5 级别的手机尺寸
                        .with_inner_size(LogicalSize::new(390.0_f64, 844.0_f64))
                        .with_min_inner_size(LogicalSize::new(360.0_f64, 640.0_f64))
                        .with_resizable(true)
                        .with_decorations(true),
                )
        })
        .launch(App);
}

/// Markdown → HTML（助手气泡用）。mobile 渲染在 WebView 里，直接 innerHTML 即可。
fn render_markdown(text: &str) -> String {
    let mut opts = pulldown_cmark::Options::empty();
    opts.insert(pulldown_cmark::Options::ENABLE_TABLES);
    opts.insert(pulldown_cmark::Options::ENABLE_STRIKETHROUGH);
    let parser = pulldown_cmark::Parser::new_ext(text, opts);
    let mut html = String::new();
    pulldown_cmark::html::push_html(&mut html, parser);
    html
}

/// 消息流滚动到底部（滚动的是 #ain-feed 容器，不是窗口）。
fn scroll_to_bottom() {
    let _ = document::eval(
        "try{const el=document.getElementById('ain-feed');\
         if(el)el.scrollTop=el.scrollHeight;}catch(e){}",
    );
}

/// 带超时的 JS 布尔求值：WebView 尚未就绪时也不会把首屏卡住。
async fn eval_bool_timeout(js: &str, ms: u64) -> Result<Option<bool>, ()> {
    let mut eval = document::eval(js);
    match tokio::time::timeout(std::time::Duration::from_millis(ms), eval.recv::<bool>()).await {
        Ok(Ok(v)) => Ok(Some(v)),
        Ok(Err(_)) => Ok(None),
        Err(_) => Err(()),
    }
}

/// 2 小时不活动自动退出（配合窗口关闭时隐藏而非退出）。
const INACTIVITY_EXIT_SECS: u64 = 2 * 60 * 60;
/// 心跳间隔：窗口可见时每 10s 刷新一次活动时间戳。
const HEARTBEAT_SECS: u64 = 10;
/// 退出检查间隔：每分钟检查一次是否超时。
const EXIT_CHECK_SECS: u64 = 60;

/// 单实例监听端口：已有实例在跑时，新实例连这个端口发 "show" 唤起窗口后退出。
#[cfg(feature = "preview-desktop")]
const SINGLE_INSTANCE_PORT: u16 = 8599;
/// 收到 "show" 命令后置 true，App 组件轮询后唤起窗口。
#[cfg(feature = "preview-desktop")]
static SHOW_WINDOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[component]
fn App() -> Element {
    let mut route = use_signal(|| Route::Login);
    let mut session = use_signal(|| Option::<Session>::None);
    let mut prefs = use_signal(Prefs::default);
    let mut booted = use_signal(|| false);
    // 最近活动时间戳（秒），心跳和用户交互都会刷新。
    let mut last_active = use_signal(|| now_secs());

    // 启动：先出界面，再补主题与登录态（都不阻塞首屏）。
    use_hook(|| {
        spawn(async move {
            booted.set(true);
            // 检测系统亮/暗模式，选择对应 Logo。
            if let Ok(Some(true)) = eval_bool_timeout(
                "window.matchMedia('(prefers-color-scheme: light)').matches",
                1500,
            )
            .await
            {
                LIGHT_THEME.store(true, std::sync::atomic::Ordering::SeqCst);
            }
            let stored = store::load().await;
            prefs.set(stored.clone());

            if !stored.token.is_empty() {
                let candidate = Session {
                    server: stored.server.clone(),
                    token: stored.token.clone(),
                    username: stored.username.clone(),
                    model: stored.model_or_default(),
                };
                // 后台跑：校验 workers token，快的话自动进聊天主页面；
                // 失败就静默留在 Login（用户可以手动登录）。
                if let Ok(name) = candidate.api().me().await {
                    session.set(Some(Session {
                        username: name,
                        ..candidate
                    }));
                    route.set(Route::Chat("local".to_string()));
                }
            }
        });
    });

    // 心跳：窗口可见时每 10s 刷新 last_active；窗口隐藏时 JS 暂停，心跳自然停止。
    use_hook(|| {
        spawn(async move {
            loop {
                let visible = document::eval("document.visibilityState === 'visible'")
                    .recv::<bool>()
                    .await
                    .unwrap_or(true);
                if visible {
                    last_active.set(now_secs());
                }
                tokio::time::sleep(std::time::Duration::from_secs(HEARTBEAT_SECS)).await;
            }
        });
    });

    // 不活动退出：每分钟检查，超过 2h 无活动则退出进程。
    use_hook(|| {
        spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(EXIT_CHECK_SECS)).await;
                if now_secs() - last_active() > INACTIVITY_EXIT_SECS as i64 {
                    std::process::exit(0);
                }
            }
        });
    });

    // 单实例热启动：收到 "show" 命令时唤起隐藏的窗口。
    #[cfg(feature = "preview-desktop")]
    {
        let win = dioxus_desktop::window().window.clone(); // Arc<tao::Window>，可跨线程
        use_hook(|| {
            let win = win.clone();
            spawn(async move {
                loop {
                    if SHOW_WINDOW.swap(false, std::sync::atomic::Ordering::SeqCst) {
                        win.set_visible(true);
                        let _ = win.set_focus();
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                }
            });
        });
    }

    if !booted() {
        return rsx! {
            div {
                style: "position:fixed;inset:0;display:flex;flex-direction:column;\
                        align-items:center;justify-content:center;background:{bg()};gap:18px;",
                style { dangerous_inner_html: global_css() }
                img {
                    src: "{app_icon_data_url()}",
                    style: "width:56px;height:56px;border-radius:14px;object-fit:cover;",
                    alt: "AI-N",
                }
                div { style: "color:{text()};font-size:14px;font-weight:500;", "正在启动 AI-N…" }
                // 不确定进度条（动画条）
                div {
                    style: "width:180px;height:3px;border-radius:2px;background:{panel()};\
                            overflow:hidden;position:relative;",
                    div {
                        style: "position:absolute;top:0;left:0;width:40%;height:100%;\
                                background:{muted()};border-radius:2px;\
                                animation:ain-loading 1.2s ease-in-out infinite;",
                    }
                }
            }
        };
    }

    match route() {
        Route::Login => rsx! { LoginScreen { prefs, session, route } },
        Route::EmailLogin => rsx! { EmailLoginScreen { prefs, session, route } },
        Route::Chat(id) => rsx! { ChatScreen { id, prefs, session, route } },
    }
}

/// 当前时间戳（秒）。
fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

// —— 登录页：对齐 superbot 的「登录或创建账号」提示块 ——
#[component]
fn LoginScreen(
    mut prefs: Signal<Prefs>,
    mut session: Signal<Option<Session>>,
    mut route: Signal<Route>,
) -> Element {
    let mut toast = use_signal(String::new);
    let mut show_more = use_signal(|| false);
    let mut guest_busy = use_signal(|| false);

    // 点击"暂时跳过"：AI-N Workers 访客免登录，拿到 JWT 后直接进入聊天主页面。
    let on_guest = move |_| {
        if guest_busy() {
            return;
        }
        guest_busy.set(true);
        let model = prefs().model_or_default();
        spawn(async move {
            match api::WorkersClient::guest_login().await {
                Ok(auth) => {
                    let new_prefs = Prefs {
                        server: api::WORKERS_BASE.to_string(),
                        username: auth.username.clone(),
                        token: auth.token.clone(),
                        model: model.clone(),
                    };
                    store::save(&new_prefs);
                    prefs.set(new_prefs);
                    session.set(Some(Session {
                        server: api::WORKERS_BASE.to_string(),
                        token: auth.token,
                        username: auth.username,
                        model,
                    }));
                    route.set(Route::Chat("local".to_string()));
                }
                Err(e) => toast.set(e),
            }
            guest_busy.set(false);
        });
    };

    rsx! {
        div {
            style: "min-height:100vh;background:{bg()};color:{text()};display:flex;flex-direction:column;\
                    padding:calc(env(safe-area-inset-top) + 24px) 20px \
                    calc(env(safe-area-inset-bottom) + 20px);box-sizing:border-box;",
            style { dangerous_inner_html: global_css() }

            // 顶部品牌区
            div {
                style: "display:flex;align-items:center;gap:10px;padding:6px 2px;",
                img {
                    src: "{app_icon_data_url()}",
                    style: "width:26px;height:26px;border-radius:7px;object-fit:cover;",
                    alt: "AI-N",
                }
                div { style: "font-size:15px;font-weight:500;", "AI-N" }
            }

            // 中间：登录提示卡片（对应 superbot 的登录条）
            div {
                style: "flex:1;display:flex;flex-direction:column;justify-content:center;width:100%;\
                        max-width:400px;margin:0 auto;",

                div {
                    style: "background:{panel()};border:1px solid {border()};border-radius:16px;\
                            padding:22px 20px;display:flex;flex-direction:column;gap:6px;",
                    div { style: "font-size:17px;font-weight:600;", "登录或创建账号" }
                    div { style: "font-size:13px;color:{muted()};line-height:19px;",
                        "保存会话以保留你的对话"
                    }

                    // Google 登录（白底按钮，与 superbot 一致）
                    button {
                        r#type: "button",
                        style: "display:flex;align-items:center;justify-content:center;gap:8px;\
                                width:100%;min-height:40px;margin-top:14px;border-radius:8px;\
                                border:1px solid #747779;background:#ffffff;color:#1f1f1f;\
                                font-size:15px;font-weight:500;cursor:pointer;",
                        onclick: move |_| toast.set("Google 登录即将上线，敬请期待".to_string()),
                        div {
                            style: "width:18px;height:18px;display:flex;align-items:center;justify-content:center;",
                            dangerous_inner_html: r#"<svg viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg"><path fill="rgb(66,133,244)" d="M22.56 12.25c0-.78-.07-1.53-.2-2.25H12v4.26h5.92c-.26 1.37-1.04 2.53-2.21 3.31v2.77h3.57c2.08-1.92 3.28-4.74 3.28-8.09z"/><path fill="rgb(52,168,83)" d="M12 23c2.97 0 5.46-.98 7.28-2.66l-3.57-2.77c-.98.66-2.23 1.06-3.71 1.06-2.86 0-5.29-1.93-6.16-4.53H2.18v2.84C3.99 20.53 7.7 23 12 23z"/><path fill="rgb(251,188,5)" d="M5.84 14.09c-.22-.66-.35-1.36-.35-2.09s.13-1.43.35-2.09V7.07H2.18C1.43 8.55 1 10.22 1 12s.43 3.45 1.18 4.93l2.85-2.22.81-.62z"/><path fill="rgb(234,67,53)" d="M12 5.38c1.62 0 3.06.56 4.21 1.64l3.15-3.15C17.45 2.09 14.97 1 12 1 7.7 1 3.99 3.47 2.18 7.07l3.66 2.84c.87-2.6 3.3-4.53 6.16-4.53z"/></svg>"#
                        }
                        "使用 Google 继续"
                    }

                    // 更多方式（下划线文字链）
                    button {
                        r#type: "button",
                        style: "background:none;border:0;padding:10px 0 2px;color:{muted()};\
                                font-size:13px;text-decoration:underline;cursor:pointer;",
                        onclick: move |_| show_more.set(!show_more()),
                        if show_more() { "收起登录方式" } else { "更多方式：手机或邮箱" }
                    }

                    if show_more() {
                        div {
                            style: "display:flex;flex-direction:column;gap:8px;margin-top:6px;",
                            button {
                                r#type: "button",
                                style: "display:flex;align-items:center;justify-content:center;gap:8px;\
                                        width:100%;min-height:38px;border-radius:8px;\
                                        border:1px solid {border()};background:transparent;\
                                        color:{text()};font-size:14px;cursor:pointer;",
                                onclick: move |_| route.set(Route::EmailLogin),
                                "邮箱登录"
                            }
                            button {
                                r#type: "button",
                                style: "display:flex;align-items:center;justify-content:center;gap:8px;\
                                        width:100%;min-height:38px;border-radius:8px;\
                                        border:1px solid {border()};background:transparent;\
                                        color:{text()};font-size:14px;cursor:pointer;",
                                onclick: move |_| toast.set("Apple 登录即将上线，敬请期待".to_string()),
                                "使用 Apple 登录"
                            }
                            button {
                                r#type: "button",
                                style: "display:flex;align-items:center;justify-content:center;gap:8px;\
                                        width:100%;min-height:38px;border-radius:8px;\
                                        border:1px solid {border()};background:transparent;\
                                        color:{text()};font-size:14px;cursor:pointer;",
                                onclick: move |_| toast.set("Web3 钱包登录即将上线，敬请期待".to_string()),
                                "连接 Web3 钱包"
                            }
                        }
                    }
                }
            }

            // 底部：免登录体验
            div {
                style: "width:100%;max-width:400px;margin:0 auto;display:flex;\
                        flex-direction:column;align-items:center;gap:12px;",
                button {
                    r#type: "button",
                    disabled: guest_busy(),
                    style: "{chip()}padding:8px 16px;font-size:13px;",
                    onclick: on_guest,
                    if guest_busy() { "正在进入…" } else { "暂时跳过，直接体验" }
                }
                div { style: "color:{muted()};font-size:11px;opacity:0.75;",
                    "Terms · Privacy · 13+"
                }
            }

            // 占位 toast（Apple / Google / Wallet 点击后显示）
            if !toast().is_empty() {
                div {
                    style: "position:fixed;inset:0;background:rgba(0,0,0,0.6);display:flex;\
                            align-items:center;justify-content:center;padding:24px;z-index:100;",
                    onclick: move |_| toast.set(String::new()),
                    div {
                        style: "background:{panel()};border:1px solid {border()};border-radius:16px;\
                                padding:22px 24px;max-width:320px;width:100%;text-align:center;",
                        div { style: "font-size:14px;line-height:1.6;color:{text()};", "{toast}" }
                        button {
                            r#type: "button",
                            style: "{primary_btn()}margin-top:16px;",
                            onclick: move |_| toast.set(String::new()),
                            "好的"
                        }
                    }
                }
            }
        }
    }
}

// —— 邮箱密码登录（账号密码表单 + 返回按钮）——
#[component]
fn EmailLoginScreen(
    mut prefs: Signal<Prefs>,
    mut session: Signal<Option<Session>>,
    mut route: Signal<Route>,
) -> Element {
    let initial = prefs();
    let initial_username = initial.username.clone();
    let initial_model = initial.model_or_default();
    let mut username = use_signal(|| initial_username);
    let mut model = use_signal(|| initial_model);
    let mut password = use_signal(String::new);
    let mut error = use_signal(String::new);
    let mut busy = use_signal(|| false);

    /// 登录/访客成功后的统一收尾：存偏好、建 session、进聊天主页面。
    fn enter(
        mut prefs: Signal<Prefs>,
        mut session: Signal<Option<Session>>,
        mut route: Signal<Route>,
        auth: api::WorkersAuth,
        model: String,
    ) {
        let new_prefs = Prefs {
            server: api::WORKERS_BASE.to_string(),
            username: auth.username.clone(),
            token: auth.token.clone(),
            model: model.clone(),
        };
        store::save(&new_prefs);
        prefs.set(new_prefs);
        session.set(Some(Session {
            server: api::WORKERS_BASE.to_string(),
            token: auth.token,
            username: auth.username,
            model,
        }));
        route.set(Route::Chat("local".to_string()));
    }

    let on_login = move |_| {
        if busy() {
            return;
        }
        busy.set(true);
        error.set(String::new());
        let username_v = username();
        let password_v = password();
        let model_v = model();
        spawn(async move {
            match api::WorkersClient::login(&username_v, &password_v).await {
                Ok(auth) => enter(prefs, session, route, auth, model_v),
                Err(e) => error.set(e),
            }
            busy.set(false);
        });
    };

    let busy_opacity = if busy() { "0.6" } else { "1" };

    // 访客体验：workers 免登录，直接进入聊天主页面。
    let on_guest = move |_| {
        if busy() {
            return;
        }
        busy.set(true);
        let model_v = model();
        spawn(async move {
            match api::WorkersClient::guest_login().await {
                Ok(auth) => enter(prefs, session, route, auth, model_v),
                Err(e) => error.set(e),
            }
            busy.set(false);
        });
    };

    rsx! {
        div {
            style: "min-height:100vh;background:{bg()};color:{text()};display:flex;flex-direction:column;\
                    padding:calc(env(safe-area-inset-top) + 12px) 20px \
                    calc(env(safe-area-inset-bottom) + 20px);box-sizing:border-box;",
            style { dangerous_inner_html: global_css() }

            // 返回按钮
            button {
                r#type: "button",
                style: "background:none;border:0;color:{muted()};font-size:20px;padding:8px 2px;\
                        align-self:flex-start;cursor:pointer;",
                onclick: move |_| route.set(Route::Login),
                "‹"
            }

            div {
                style: "flex:1;display:flex;flex-direction:column;justify-content:center;max-width:400px;\
                        width:100%;margin:0 auto;",

                div { style: "font-size:20px;font-weight:600;", "邮箱登录" }
                div { style: "color:{muted()};font-size:13px;margin:6px 0 20px;", "登录 AI-N 云服务" }

                div { style: "color:{muted()};font-size:12px;margin-bottom:6px;", "邮箱" }
                input {
                    r#type: "email",
                    placeholder: "you@example.com",
                    value: "{username}",
                    style: "{input_style()}",
                    oninput: move |e| username.set(e.value()),
                }

                div { style: "color:{muted()};font-size:12px;margin:14px 0 6px;", "密码" }
                input {
                    r#type: "password",
                    value: "{password}",
                    style: "{input_style()}",
                    oninput: move |e| password.set(e.value()),
                }

                div { style: "color:{muted()};font-size:12px;margin:14px 0 6px;",
                    "模型（可选，留空自动选择）"
                }
                input {
                    r#type: "text",
                    placeholder: Prefs::DEFAULT_MODEL,
                    value: "{model}",
                    style: "{input_style()}",
                    oninput: move |e| model.set(e.value()),
                }

                if !error().is_empty() {
                    div { style: "color:{danger()};font-size:13px;line-height:1.5;margin-top:12px;",
                        "{error}"
                    }
                }

                button {
                    r#type: "button",
                    disabled: busy(),
                    style: "{primary_btn()}margin-top:20px;opacity:{busy_opacity};",
                    onclick: on_login,
                    if busy() { "登录中…" } else { "登录" }
                }

                // 访客体验：免登录直接使用
                button {
                    r#type: "button",
                    disabled: busy(),
                    style: "{chip()}margin-top:14px;padding:8px 14px;",
                    onclick: on_guest,
                    "以访客身份体验"
                }
            }
        }
    }
}

// —— 聊天页：历史消息 + SSE 流式回复 ——
#[component]
fn ChatScreen(
    id: String,
    mut prefs: Signal<Prefs>,
    mut session: Signal<Option<Session>>,
    mut route: Signal<Route>,
) -> Element {
    // 没有登录态时回登录页（防御性检查）。
    let Some(sess) = session() else {
        route.set(Route::Login);
        return rsx! {};
    };
    let _ = id; // workers 为本地会话，无服务端会话 id
    let mut msgs = use_signal(|| Vec::<ChatMsg>::new());
    let mut input = use_signal(String::new);
    let mut sending = use_signal(|| false);
    let mut think_started = use_signal(|| 0i64);
    let mut error = use_signal(String::new);
    let mut models = use_signal(Vec::<String>::new);
    let mut show_models = use_signal(|| false);
    let mut show_menu = use_signal(|| false);
    let mut attachments = use_signal(Vec::<Attachment>::new);
    let mut show_attach = use_signal(|| false);

    // 进入时拉可用模型：当前模型不在列表则自动切换到第一个可用模型。
    {
        let api = sess.api();
        let current = sess.model.clone();
        use_hook(|| {
            spawn(async move {
                if let Ok(list) = api.models().await {
                    if !list.is_empty() && !list.iter().any(|m| m == &current) {
                        let selected = list[0].clone();
                        let mut p = prefs();
                        p.model = selected.clone();
                        store::save(&p);
                        prefs.set(p);
                        if let Some(s) = session() {
                            session.set(Some(Session {
                                model: selected,
                                ..s
                            }));
                        }
                    }
                    models.set(list);
                }
            });
        });
    }

    let api_send = sess.api();
    let model_send = sess.model.clone();
    let on_send = move |_| {
        let text = input().trim().to_string();
        let atts = attachments();
        // 纯附件（只发图/只发文件）也允许发送
        if sending() || (text.is_empty() && atts.is_empty()) {
            return;
        }
        sending.set(true);
        think_started.set(now_secs());
        error.set(String::new());
        input.set(String::new());
        attachments.set(Vec::new());
        msgs.write().push(ChatMsg {
            role: "user".to_string(),
            text: text.clone(),
            pending: false,
            attachments: atts,
        });
        msgs.write().push(ChatMsg::new("assistant", String::new(), true));
        scroll_to_bottom();

        // workers 无会话状态：携带完整历史（不含正在生成的占位气泡）。
        let history: Vec<api::ChatMessage> = msgs()
            .iter()
            .filter(|m| !m.pending && (!m.text.trim().is_empty() || !m.attachments.is_empty()))
            .map(ChatMsg::to_api)
            .collect();

        let api = api_send.clone();
        let model = model_send.clone();
        spawn(async move {
            let result = api
                .chat_stream(&model, &history, move |delta| {
                    let mut list = msgs.write();
                    if let Some(last) = list.last_mut() {
                        last.text.push_str(delta);
                    }
                })
                .await;
            if let Err(e) = result {
                error.set(e);
            }
            // 无论成功失败都结束 pending；空气泡给一句提示避免看起来像卡住。
            let mut list = msgs.write();
            if let Some(last) = list.last_mut() {
                last.pending = false;
                if last.role == "assistant" && last.text.trim().is_empty() {
                    last.text = "（没有收到回复内容）".to_string();
                }
            }
            drop(list);
            sending.set(false);
            scroll_to_bottom();
        });
    };

    let list = msgs();
    let sending_opacity = if sending() { "0.5" } else { "1" };
    let current_model = sess.model.clone();
    // 思考耗时（秒），用于「思考 N 秒」提示。
    let think_secs = if sending() {
        (now_secs() - think_started()).max(0)
    } else {
        0
    };
    // rsx 的属性位不接受 if/else 块，提前算好。
    let send_icon: &str = if sending() {
        r#"<svg width="14" height="14" viewBox="0 0 24 24" fill="currentColor"><rect x="7" y="7" width="10" height="10" rx="2"/></svg>"#
    } else {
        r#"<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 19V5M5 12l7-7 7 7"/></svg>"#
    };
    let placeholder: &str = if list.is_empty() {
        "AI-N 今天能帮你做什么？"
    } else {
        "向 AI-N 问任何问题"
    };
    rsx! {
        div {
            style: "height:100vh;background:{bg()};color:{text()};display:flex;flex-direction:column;\
                    padding-top:env(safe-area-inset-top);box-sizing:border-box;position:relative;",
            style { dangerous_inner_html: global_css() }

            // 顶部条：左右图标按钮 + 居中标题
            div {
                style: "display:flex;align-items:center;gap:6px;padding:8px 10px;\
                        border-bottom:1px solid {border()};",
                button {
                    r#type: "button",
                    title: "新对话",
                    style: "display:flex;align-items:center;justify-content:center;width:32px;\
                            height:32px;border:0;border-radius:8px;background:transparent;\
                            color:{muted()};cursor:pointer;",
                    onclick: move |_| {
                        msgs.set(Vec::new());
                        error.set(String::new());
                    },
                    dangerous_inner_html: r#"<svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg>"#
                }
                div { style: "flex:1;text-align:center;font-size:15px;font-weight:500;",
                    if list.is_empty() { "新对话" } else { "AI-N" }
                }
                button {
                    r#type: "button",
                    title: "更多",
                    style: "display:flex;align-items:center;justify-content:center;width:32px;\
                            height:32px;border:0;border-radius:8px;background:transparent;\
                            color:{muted()};cursor:pointer;",
                    onclick: move |_| show_menu.set(!show_menu()),
                    dangerous_inner_html: r#"<svg width="17" height="17" viewBox="0 0 24 24" fill="currentColor"><circle cx="5" cy="12" r="1.6"/><circle cx="12" cy="12" r="1.6"/><circle cx="19" cy="12" r="1.6"/></svg>"#
                }
            }

            // 顶部右侧弹出的菜单
            if show_menu() {
                div {
                    style: "position:absolute;top:calc(env(safe-area-inset-top) + 48px);right:10px;\
                            background:{panel()};border:1px solid {border()};border-radius:10px;\
                            padding:4px;z-index:20;min-width:150px;\
                            box-shadow:0 8px 24px rgba(0,0,0,0.35);",
                    button {
                        r#type: "button",
                        style: "display:block;width:100%;text-align:left;padding:9px 12px;\
                                border:0;border-radius:7px;background:transparent;color:{text()};\
                                font-size:13px;cursor:pointer;",
                        onclick: move |_| {
                            show_menu.set(false);
                            msgs.set(Vec::new());
                            error.set(String::new());
                        },
                        "清空对话"
                    }
                    button {
                        r#type: "button",
                        style: "display:block;width:100%;text-align:left;padding:9px 12px;\
                                border:0;border-radius:7px;background:transparent;color:{danger()};\
                                font-size:13px;cursor:pointer;",
                        onclick: move |_| {
                            show_menu.set(false);
                            let mut p = prefs();
                            store::clear_token(&mut p);
                            prefs.set(p);
                            session.set(None);
                            route.set(Route::Login);
                        },
                        "退出登录"
                    }
                }
            }

            // 消息流
            div {
                id: "ain-feed",
                class: "ain-feed",
                style: "flex:1;overflow-y:auto;padding:16px 16px 8px;box-sizing:border-box;",

                if list.is_empty() {
                    // 空状态：与 superbot 一致，只有图标 + 一句话
                    div {
                        style: "height:100%;display:flex;flex-direction:column;\
                                align-items:center;justify-content:center;gap:14px;",
                        img {
                            src: "{app_icon_data_url()}",
                            style: "width:44px;height:44px;border-radius:12px;object-fit:cover;\
                                    opacity:0.9;",
                            alt: "AI-N",
                        }
                        div { style: "font-size:24px;font-weight:400;color:{text()};text-align:center;",
                            "继续。还有什么？"
                        }
                    }
                }

                for (idx, m) in list.iter().enumerate() {
                    if m.role == "user" {
                        div {
                            key: "u{idx}",
                            style: "display:flex;justify-content:flex-end;margin-bottom:14px;",
                            div {
                                style: "max-width:85%;background:{panel()};color:{text()};\
                                        border-radius:16px;padding:8px 12px;font-size:15px;\
                                        line-height:21px;white-space:pre-wrap;word-break:break-word;",
                                // 附件：图片缩略图 + 文件名胶囊
                                if !m.attachments.is_empty() {
                                    div {
                                        style: "display:flex;flex-wrap:wrap;gap:6px;margin-bottom:6px;",
                                        for (ai, a) in m.attachments.iter().enumerate() {
                                            if let Some(url) = &a.image {
                                                img {
                                                    key: "ua{idx}-{ai}",
                                                    src: "{url}",
                                                    style: "width:88px;height:88px;object-fit:cover;\
                                                            border-radius:10px;display:block;",
                                                    alt: "{a.name}",
                                                }
                                            } else {
                                                div {
                                                    key: "ua{idx}-{ai}",
                                                    style: "display:flex;align-items:center;gap:4px;\
                                                            padding:4px 8px;border-radius:8px;\
                                                            background:{ghost()};font-size:11px;\
                                                            color:{muted()};max-width:100%;",
                                                    div {
                                                        style: "display:flex;flex-shrink:0;",
                                                        dangerous_inner_html: r#"<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><path d="M14 2v6h6"/></svg>"#,
                                                    }
                                                    span { "{a.name}" }
                                                }
                                            }
                                        }
                                    }
                                }
                                if !m.text.is_empty() {
                                    "{m.text}"
                                }
                            }
                        }
                    } else {
                        div {
                            key: "a{idx}",
                            style: "margin-bottom:16px;",
                            if m.text.is_empty() && m.pending {
                                div {
                                    style: "display:flex;align-items:center;gap:6px;\
                                            color:{muted()};font-size:11px;",
                                    span {
                                        style: "display:inline-block;width:6px;height:6px;\
                                                border-radius:50%;background:currentColor;\
                                                animation:ain-blink 1.1s ease-in-out infinite;",
                                    }
                                    if think_secs > 0 { "思考 {think_secs} 秒" } else { "思考中…" }
                                }
                            } else {
                                div { class: "ain-md", dangerous_inner_html: render_markdown(&m.text) }
                            }
                        }
                    }
                }

                if !error().is_empty() {
                    div {
                        style: "color:{danger()};font-size:12px;line-height:1.5;\
                                padding:8px 10px;margin-bottom:12px;background:{panel()};\
                                border:1px solid {border()};border-radius:8px;",
                        "{error}"
                    }
                }
            }

            // 输入区：附件预览 + 圆角对话框 + 圆形发送键
            div {
                style: "padding:8px 12px calc(env(safe-area-inset-bottom) + 8px);",

                // 待发送附件预览条
                if !attachments().is_empty() {
                    div {
                        style: "display:flex;gap:8px;overflow-x:auto;padding:0 2px 8px;",
                        for (ai, a) in attachments().iter().enumerate() {
                            div {
                                key: "att{ai}",
                                style: "position:relative;flex-shrink:0;",
                                if let Some(url) = &a.image {
                                    img {
                                        src: "{url}",
                                        style: "width:56px;height:56px;object-fit:cover;\
                                                border-radius:10px;display:block;\
                                                border:1px solid {border()};",
                                        alt: "{a.name}",
                                    }
                                } else {
                                    div {
                                        style: "display:flex;align-items:center;gap:4px;height:56px;\
                                                box-sizing:border-box;padding:0 10px;border-radius:10px;\
                                                background:{panel()};border:1px solid {border()};\
                                                color:{muted()};font-size:11px;max-width:160px;\
                                                overflow:hidden;",
                                        span {
                                            style: "overflow:hidden;text-overflow:ellipsis;\
                                                    white-space:nowrap;",
                                            "{a.name}"
                                        }
                                    }
                                }
                                // 移除附件
                                button {
                                    r#type: "button",
                                    style: "position:absolute;top:-5px;right:-5px;width:18px;height:18px;\
                                            border-radius:50%;border:1px solid {border()};\
                                            background:{panel()};color:{muted()};font-size:11px;\
                                            line-height:1;padding:0;cursor:pointer;",
                                    onclick: move |_| {
                                        attachments.write().remove(ai);
                                    },
                                    "×"
                                }
                            }
                        }
                    }
                }

                div {
                    style: "background:{panel()};border:1px solid {border()};border-radius:16px;\
                            padding:10px 10px 8px;box-shadow:0 4px 8px rgba(0,0,0,0.18);",
                    textarea {
                        rows: 2,
                        placeholder: "{placeholder}",
                        value: "{input}",
                        style: "display:block;width:100%;box-sizing:border-box;resize:none;\
                                border:0;background:transparent;color:{text()};font-size:15px;\
                                line-height:21px;padding:2px 4px 6px;outline:none;",
                        oninput: move |e| input.set(e.value()),
                    }
                    div {
                        style: "display:flex;align-items:center;gap:8px;padding:0 2px;",
                        // 附件：打开 Photo library / Camera / Choose a file / Paste 菜单
                        button {
                            r#type: "button",
                            title: "添加附件",
                            style: "display:flex;align-items:center;justify-content:center;\
                                    width:28px;height:28px;border:0;border-radius:6px;\
                                    background:transparent;color:{muted()};cursor:pointer;",
                            onclick: move |_| show_attach.set(true),
                            dangerous_inner_html: r#"<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg>"#
                        }
                        div { style: "flex:1;" }
                        button {
                            r#type: "button",
                            disabled: sending(),
                            title: "发送",
                            style: "display:flex;align-items:center;justify-content:center;\
                                    width:30px;height:30px;border:0;border-radius:50%;\
                                    background:{accent_bg()};color:{accent_fg()};cursor:pointer;\
                                    opacity:{sending_opacity};",
                            onclick: on_send,
                            dangerous_inner_html: send_icon,
                        }
                    }
                }

                // 模式 / 模型胶囊（对应 superbot 输入框下方工具栏）
                div {
                    style: "display:flex;align-items:center;gap:6px;padding:8px 2px 0;\
                            overflow-x:auto;",
                    button {
                        r#type: "button",
                        style: "{chip()}",
                        "Agent"
                    }
                    button {
                        r#type: "button",
                        style: "{chip()}max-width:60%;overflow:hidden;\
                                text-overflow:ellipsis;white-space:nowrap;",
                        onclick: move |_| {
                            let opening = !show_models();
                            show_models.set(opening);
                            if opening {
                                let api = sess.api();
                                spawn(async move {
                                    if let Ok(l) = api.models().await {
                                        models.set(l);
                                    }
                                });
                            }
                        },
                        "{current_model}"
                    }
                    div { style: "flex:1;" }
                    span { style: "color:{muted()};font-size:11px;", "{sess.username}" }
                }
            }

            // 附件菜单：Photo library / Camera / Choose a file / Paste from clipboard
            if show_attach() {
                div {
                    style: "position:absolute;inset:0;background:rgba(0,0,0,0.55);z-index:30;\
                            display:flex;align-items:flex-end;",
                    onclick: move |_| show_attach.set(false),
                    div {
                        style: "width:100%;background:{panel()};border-top:1px solid {border()};\
                                border-radius:16px 16px 0 0;padding:8px 8px \
                                calc(env(safe-area-inset-bottom) + 12px);",

                        // Photo library：相册多选图片
                        button {
                            r#type: "button",
                            style: "display:flex;align-items:center;gap:12px;width:100%;\
                                    text-align:left;padding:13px 14px;border:0;border-radius:10px;\
                                    background:transparent;color:{text()};font-size:14px;cursor:pointer;",
                            onclick: move |_| {
                                show_attach.set(false);
                                pick_and_attach(file_picker_js("image/*", None), attachments, error);
                            },
                            div {
                                style: "display:flex;color:{muted()};",
                                dangerous_inner_html: r#"<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="18" height="18" rx="2"/><circle cx="8.5" cy="8.5" r="1.5"/><path d="m21 15-5-5L5 21"/></svg>"#,
                            }
                            "Photo library"
                        }

                        // Camera：移动端唤起后置相机，桌面端退化为文件选择
                        button {
                            r#type: "button",
                            style: "display:flex;align-items:center;gap:12px;width:100%;\
                                    text-align:left;padding:13px 14px;border:0;border-radius:10px;\
                                    background:transparent;color:{text()};font-size:14px;cursor:pointer;",
                            onclick: move |_| {
                                show_attach.set(false);
                                pick_and_attach(
                                    file_picker_js("image/*", Some("environment")),
                                    attachments,
                                    error,
                                );
                            },
                            div {
                                style: "display:flex;color:{muted()};",
                                dangerous_inner_html: r#"<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M23 19a2 2 0 0 1-2 2H3a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4l2-3h6l2 3h4a2 2 0 0 1 2 2z"/><circle cx="12" cy="13" r="4"/></svg>"#,
                            }
                            "Camera"
                        }

                        // Choose a file：任意文件（文本/代码内联进对话）
                        button {
                            r#type: "button",
                            style: "display:flex;align-items:center;gap:12px;width:100%;\
                                    text-align:left;padding:13px 14px;border:0;border-radius:10px;\
                                    background:transparent;color:{text()};font-size:14px;cursor:pointer;",
                            onclick: move |_| {
                                show_attach.set(false);
                                pick_and_attach(file_picker_js("*/*", None), attachments, error);
                            },
                            div {
                                style: "display:flex;color:{muted()};",
                                dangerous_inner_html: r#"<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><path d="M14 2v6h6"/></svg>"#,
                            }
                            "Choose a file"
                        }

                        // Paste from clipboard：优先读截图，其次读文本
                        button {
                            r#type: "button",
                            style: "display:flex;align-items:center;gap:12px;width:100%;\
                                    text-align:left;padding:13px 14px;border:0;border-radius:10px;\
                                    background:transparent;color:{text()};font-size:14px;cursor:pointer;",
                            onclick: move |_| {
                                show_attach.set(false);
                                pick_and_attach(CLIPBOARD_JS.to_string(), attachments, error);
                            },
                            div {
                                style: "display:flex;color:{muted()};",
                                dangerous_inner_html: r#"<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2"/><rect x="8" y="2" width="8" height="4" rx="1"/></svg>"#,
                            }
                            "Paste from clipboard"
                        }
                    }
                }
            }

            // 模型选择面板
            if show_models() {
                div {
                    style: "position:absolute;inset:0;background:rgba(0,0,0,0.55);z-index:30;\
                            display:flex;align-items:flex-end;",
                    onclick: move |_| show_models.set(false),
                    div {
                        style: "width:100%;background:{panel()};border-top:1px solid {border()};\
                                border-radius:16px 16px 0 0;padding:14px 14px \
                                calc(env(safe-area-inset-bottom) + 14px);\
                                max-height:60vh;overflow-y:auto;",
                        div { style: "font-size:13px;font-weight:600;margin-bottom:10px;", "选择模型" }
                        for (i, m) in models().iter().enumerate() {
                            button {
                                key: "m{i}",
                                r#type: "button",
                                style: "display:block;width:100%;text-align:left;padding:11px 12px;\
                                        border:0;border-radius:8px;background:transparent;\
                                        color:{text()};font-size:13px;cursor:pointer;",
                                onclick: {
                                    let m = m.clone();
                                    move |_| {
                                        let mut p = prefs();
                                        p.model = m.clone();
                                        store::save(&p);
                                        prefs.set(p);
                                        if let Some(s) = session() {
                                            session.set(Some(Session {
                                                model: m.clone(),
                                                ..s
                                            }));
                                        }
                                        show_models.set(false);
                                    }
                                },
                                "{m}"
                            }
                        }
                        if models().is_empty() {
                            div { style: "color:{muted()};font-size:12px;padding:8px 2px;",
                                "暂无可用模型"
                            }
                        }
                    }
                }
            }
        }
    }
}
