//! AI-N 原生移动端（Android / iOS）：通用 AI、仓位诊断、市场与历史对话。
//!
//! 视觉遵循 AI-N 产品 UI 方案：黑白为主，涨跌与警示才使用色彩。
//! 数据层走 [`api`]（reqwest + SSE），AI 由 AI-N Workers 云服务转发。

mod api;
mod store;

use api::WorkersClient;
use base64::Engine;
use dioxus::prelude::*;
use store::Prefs;

/// 应用 Logo 原始字节（编译期内嵌，不依赖 dx 资源打包）。
/// 使用预缩放的 512px 抗锯齿版本，避免超大位图缩小时出现锯齿。
const LOGO_FOR_DARK_BYTES: &[u8] = include_bytes!("../assets/logo-dark-ui.png");
const LOGO_FOR_LIGHT_BYTES: &[u8] = include_bytes!("../assets/logo-light-ui.png");

/// 系统是否为亮色模式（App 启动时通过 matchMedia 检测写入）。
static LIGHT_THEME: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn light() -> bool {
    LIGHT_THEME.load(std::sync::atomic::Ordering::SeqCst)
}

/// 切换主题时同时更新全局状态，下一次渲染的样式 Token 才会跟着变。
fn set_light(value: bool) {
    LIGHT_THEME.store(value, std::sync::atomic::Ordering::SeqCst);
}

/// 当前模式对应的 Logo data URL（base64），两个版本各自缓存。
fn app_icon_data_url() -> &'static str {
    icon_data_url(light())
}

/// `light_surface=true` 用于白色页面，否则用于深色页面。
fn icon_data_url(light_surface: bool) -> &'static str {
    static DARK: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    static LIGHT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let encode = |bytes: &[u8]| {
        format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(bytes)
        )
    };
    if light_surface {
        LIGHT.get_or_init(|| encode(LOGO_FOR_LIGHT_BYTES))
    } else {
        DARK.get_or_init(|| encode(LOGO_FOR_DARK_BYTES))
    }
}

// —— PPT 视觉 Token：黑白为主，涨跌与警示才使用色彩 ——

const INK: &str = "#171717";
const PAPER: &str = "#FFFFFF";
const LIGHT_PANEL: &str = "#F3F3F3";
const LIGHT_BORDER: &str = "#E6E6E6";
const LIGHT_MUTED: &str = "#818181";
const DARK_BG: &str = "#151515";
const DARK_PANEL: &str = "#232323";
const DARK_BORDER: &str = "#373737";
const DARK_TEXT: &str = "#F3F3F3";
const DARK_MUTED: &str = "#A2A2A2";
const UP: &str = "#287D60";
const DOWN: &str = "#B95C61";

fn bg() -> &'static str {
    if light() {
        PAPER
    } else {
        DARK_BG
    }
}
fn panel() -> &'static str {
    if light() {
        LIGHT_PANEL
    } else {
        DARK_PANEL
    }
}
fn field_bg() -> &'static str {
    if light() {
        PAPER
    } else {
        "#1B1B1B"
    }
}
fn border() -> &'static str {
    if light() {
        LIGHT_BORDER
    } else {
        DARK_BORDER
    }
}
fn text() -> &'static str {
    if light() {
        INK
    } else {
        DARK_TEXT
    }
}
fn muted() -> &'static str {
    if light() {
        LIGHT_MUTED
    } else {
        DARK_MUTED
    }
}
fn accent_bg() -> &'static str {
    if light() {
        INK
    } else {
        DARK_TEXT
    }
}
fn accent_fg() -> &'static str {
    if light() {
        PAPER
    } else {
        INK
    }
}
/// 幽灵按钮底色
fn ghost() -> &'static str {
    if light() {
        "rgba(0,0,0,0.05)"
    } else {
        "rgba(255,255,255,0.07)"
    }
}

/// 主操作蓝：取自参考图，用于语音 / 发送按钮与选中态。
const BRAND_BLUE: &str = "#0A84FF";

/// 胶囊按钮底色（深色近黑面板 / 亮色浅灰）。
fn pill() -> &'static str {
    if light() {
        "#f1f1f3"
    } else {
        "#1c1c1e"
    }
}

/// 胶囊内的次级圆形按钮底色。
fn pill_soft() -> &'static str {
    if light() {
        "#e6e6e9"
    } else {
        "#2c2c2f"
    }
}
fn danger() -> &'static str {
    DOWN
}

/// 全局样式：字体、Markdown 排版（助手回复 13px 直排，代码块深色卡片）。
fn global_css() -> String {
    format!(
        "html,body{{margin:0;padding:0;height:100%;background:{bg};overflow:hidden;}}\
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
         {chat_md}\
         @keyframes ain-drawer-in{{from{{transform:translateX(-100%)}}to{{transform:translateX(0)}}}}\
         @keyframes ain-drawer-out{{from{{transform:translateX(0)}}to{{transform:translateX(-100%)}}}}\
         @keyframes ain-fade-in{{from{{opacity:0}}to{{opacity:1}}}}\
         @keyframes ain-fade-out{{from{{opacity:1}}to{{opacity:0}}}}\
         @keyframes ain-loading{{0%{{left:-40%}}100%{{left:100%}}}}\
         @keyframes ain-blink{{0%,100%{{opacity:.25}}50%{{opacity:1}}}}",
        bg = bg(),
        panel = panel(),
        border = border(),
        text = text(),
        muted = muted(),
        // 对话页的 Markdown 排版跟随主题，不写死深色。
        chat_md = if light() {
            ".ain-chat .ain-md{font-size:14px;line-height:22px;}"
        } else {
            ".ain-chat .ain-md{color:#F3F3F3;font-size:14px;line-height:22px;}\
             .ain-chat .ain-md pre{background:#232323;border-color:#373737;}\
             .ain-chat .ain-md :not(pre)>code{background:#232323;}\
             .ain-chat .ain-md blockquote{border-color:#373737;color:#A2A2A2;}\
             .ain-chat .ain-md th,.ain-chat .ain-md td{border-color:#373737;}"
        },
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

/// 原生页面用枚举切换，不引入浏览器路由。
#[derive(Clone, PartialEq)]
enum Route {
    Login,
    EmailLogin,
    Home,
    Chat,
    Code,
    Position,
    Market,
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
                text.push_str(&format!("\n\n【附件 {}】\n```\n{}\n```", a.name, truncated));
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

/// 跨页面共享的界面状态：主题与左侧抽屉。
#[derive(Clone, Copy, PartialEq)]
struct UiState {
    /// true = 亮色模式
    theme: Signal<bool>,
    drawer_open: Signal<bool>,
    /// 关闭动画播放中：先滑出，再从 DOM 移除。
    drawer_closing: Signal<bool>,
    /// 私密对话的 4 位 PIN（空 = 尚未设置）。
    pin: Signal<String>,
    /// PIN 弹层是否可见。
    pin_open: Signal<bool>,
    /// 邀请返利弹层是否可见。
    invite_open: Signal<bool>,
    /// 设置弹层（主题、邀请好友）是否可见。
    settings_open: Signal<bool>,
    /// 邀请码 / 邀请链接缓存：分享按钮优先用缓存，避免每次都等网络。
    invite_code: Signal<String>,
    invite_link: Signal<String>,
}

/// 打开私密对话的 PIN 弹层：首次设置，之后校验。
fn open_pin(mut ui: UiState) {
    ui.pin_open.set(true);
}

/// 打开「我的 AI-N」抽屉。
fn open_drawer(mut ui: UiState) {
    ui.drawer_closing.set(false);
    ui.drawer_open.set(true);
}

/// 触发滑出动画，动画结束后再卸载抽屉。
fn close_drawer(mut ui: UiState) {
    if !(ui.drawer_open)() || (ui.drawer_closing)() {
        return;
    }
    ui.drawer_closing.set(true);
    spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(220)).await;
        ui.drawer_open.set(false);
        ui.drawer_closing.set(false);
    });
}

/// 跨页面共享的聊天状态，切换 Tab 不会中断流式回复。
#[derive(Clone, Copy, PartialEq)]
struct ChatState {
    messages: Signal<Vec<ChatMsg>>,
    draft: Signal<String>,
    attachments: Signal<Vec<Attachment>>,
    sending: Signal<bool>,
    error: Signal<String>,
    think_started: Signal<i64>,
    active_id: Signal<String>,
    conversations: Signal<Vec<store::StoredConversation>>,
    /// true = 当前处于私密对话（不写入本机历史）。
    private: Signal<bool>,
}

/// 将当前对话写入本机历史（不持久化图片字节）。
fn persist_conversation(mut state: ChatState) {
    let messages: Vec<store::StoredMessage> = state
        .messages
        .read()
        .iter()
        .filter(|m| !m.pending)
        .filter(|m| !m.text.trim().is_empty() || !m.attachments.is_empty())
        .map(|m| store::StoredMessage {
            role: m.role.clone(),
            text: m.text.clone(),
            attachments: m.attachments.iter().map(|a| a.name.clone()).collect(),
        })
        .collect();
    if messages.is_empty() {
        return;
    }
    // 私密对话写到独立 key：不进「最近对话」，只有 PIN 解锁后才会读回。
    if (state.private)() {
        store::save_private(&store::StoredConversation {
            id: "private".to_string(),
            title: "私密对话".to_string(),
            updated_at: now_secs(),
            messages,
        });
        return;
    }
    let title = state
        .messages
        .read()
        .iter()
        .find(|m| m.role == "user")
        .map(|m| {
            let title = m.text.trim();
            if title.is_empty() {
                "图片 / 文件研究".to_string()
            } else {
                title.chars().take(28).collect()
            }
        })
        .unwrap_or_else(|| "新的对话".to_string());
    let conversation = store::StoredConversation {
        id: (state.active_id)(),
        title,
        updated_at: now_secs(),
        messages,
    };
    let mut all = (state.conversations)();
    all.retain(|c| c.id != conversation.id);
    all.insert(0, conversation);
    all.truncate(20);
    store::save_conversations(&all);
    state.conversations.set(all);
}

fn new_conversation(mut state: ChatState, mut route: Signal<Route>) {
    if (state.sending)() {
        return;
    }
    persist_conversation(state);
    state.active_id.set(format!(
        "{}-{}",
        now_secs(),
        state.conversations.read().len() + 1
    ));
    state.messages.set(Vec::new());
    state.draft.set(String::new());
    state.attachments.set(Vec::new());
    state.error.set(String::new());
    state.private.set(false);
    route.set(Route::Chat);
}

/// PIN 校验通过后进入私密对话：恢复上次的私密记录（不进入普通历史）。
fn begin_private(mut state: ChatState, mut route: Signal<Route>) {
    persist_conversation(state);
    state.active_id.set(format!("private-{}", now_secs()));
    state.messages.set(Vec::new());
    state.draft.set(String::new());
    state.attachments.set(Vec::new());
    state.error.set(String::new());
    state.private.set(true);
    route.set(Route::Chat);
    // 读回上次的私密对话：空记录时保持空白会话，不回主页。
    spawn(async move {
        if let Some(conversation) = store::load_private().await {
            if conversation.messages.is_empty() {
                return;
            }
            state.messages.set(
                conversation
                    .messages
                    .into_iter()
                    .map(|m| ChatMsg {
                        role: m.role,
                        text: m.text,
                        pending: false,
                        attachments: m
                            .attachments
                            .into_iter()
                            .map(|name| Attachment {
                                name,
                                image: None,
                                text: None,
                            })
                            .collect(),
                    })
                    .collect(),
            );
        }
    });
}

fn restore_conversation(id: String, mut state: ChatState, mut route: Signal<Route>) {
    if (state.sending)() {
        return;
    }
    let Some(conversation) = state
        .conversations
        .read()
        .iter()
        .find(|c| c.id == id)
        .cloned()
    else {
        return;
    };
    state.active_id.set(conversation.id);
    state.messages.set(
        conversation
            .messages
            .into_iter()
            .map(|m| ChatMsg {
                role: m.role,
                text: m.text,
                pending: false,
                attachments: m
                    .attachments
                    .into_iter()
                    .map(|name| Attachment {
                        name,
                        image: None,
                        text: None,
                    })
                    .collect(),
            })
            .collect(),
    );
    state.draft.set(String::new());
    state.attachments.set(Vec::new());
    state.error.set(String::new());
    route.set(Route::Chat);
}

/// 首页、对话、仓位和市场共用一个真实 SSE 发送入口。
fn send_chat(sess: Session, mut state: ChatState) {
    let text = (state.draft)().trim().to_string();
    let atts = (state.attachments)();
    if (state.sending)() || (text.is_empty() && atts.is_empty()) {
        return;
    }
    state.sending.set(true);
    state.think_started.set(now_secs());
    state.error.set(String::new());
    state.draft.set(String::new());
    state.attachments.set(Vec::new());
    state.messages.write().push(ChatMsg {
        role: "user".to_string(),
        text: text.clone(),
        pending: false,
        attachments: atts,
    });
    state
        .messages
        .write()
        .push(ChatMsg::new("assistant", String::new(), true));
    persist_conversation(state);
    scroll_to_bottom();

    let history: Vec<api::ChatMessage> = state
        .messages
        .read()
        .iter()
        .filter(|m| !m.pending && (!m.text.trim().is_empty() || !m.attachments.is_empty()))
        .map(ChatMsg::to_api)
        .collect();
    // 发送可能由首页/市场发起并立即跳转到对话页，任务必须脱离当前组件生命周期。
    dioxus::core::spawn_forever(async move {
        let api = sess.api();
        // 首次从首页发送时，对话页的模型列表可能尚未加载；先排除已失效的旧偏好。
        let model = match api.models().await {
            Ok(list) if !list.is_empty() && !list.iter().any(|m| m == &sess.model) => {
                list[0].clone()
            }
            _ => sess.model.clone(),
        };
        let result = api
            .chat_stream(&model, &history, move |delta| {
                let mut list = state.messages.write();
                if let Some(last) = list.last_mut() {
                    last.text.push_str(delta);
                }
            })
            .await;
        if let Err(e) = result {
            state.error.set(e);
        }
        let mut list = state.messages.write();
        if let Some(last) = list.last_mut() {
            last.pending = false;
            if last.role == "assistant" && last.text.trim().is_empty() {
                last.text = "（没有收到回复内容）".to_string();
            }
        }
        drop(list);
        state.sending.set(false);
        persist_conversation(state);
        scroll_to_bottom();
    });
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
fn pick_and_attach(
    js: String,
    mut attachments: Signal<Vec<Attachment>>,
    mut error: Signal<String>,
) {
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
                        error.set(format!(
                            "暂不支持 {} 这种文件（支持图片和文本/代码文件）",
                            f.name
                        ));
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

/// 去掉上游模型回带的记忆标记（形如 `[始终使用中文回复]((mem://xxx))`），只留可读文本。
fn strip_memory_marks(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(hit) = rest.find("]((mem://") {
        match rest[..hit].rfind('[') {
            Some(open) => {
                out.push_str(&rest[..open]);
                match rest[hit..].find("))") {
                    Some(end) => rest = &rest[hit + end + 2..],
                    None => rest = "",
                }
            }
            None => {
                out.push_str(&rest[..hit + 1]);
                rest = &rest[hit + 1..];
            }
        }
    }
    out.push_str(rest);
    out.trim_end().to_string()
}

/// Markdown → HTML（助手气泡用）。mobile 渲染在 WebView 里，直接 innerHTML 即可。
fn render_markdown(text: &str) -> String {
    let clean = strip_memory_marks(text);
    let mut opts = pulldown_cmark::Options::empty();
    opts.insert(pulldown_cmark::Options::ENABLE_TABLES);
    opts.insert(pulldown_cmark::Options::ENABLE_STRIKETHROUGH);
    let parser = pulldown_cmark::Parser::new_ext(&clean, opts);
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
    let eval = document::eval(js);
    match tokio::time::timeout(std::time::Duration::from_millis(ms), eval.join::<bool>()).await {
        Ok(Ok(v)) => Ok(Some(v)),
        Ok(Err(_)) => Ok(None),
        Err(_) => Err(()),
    }
}

/// 分 → 元（两位小数）。
fn yuan(cents: i64) -> String {
    format!("{:.2}", cents as f64 / 100.0)
}

/// 复制文本到系统剪贴板：优先 navigator.clipboard，失败回退 execCommand。
async fn copy_clipboard(value: &str) -> bool {
    let js = format!(
        r#"
const value = {value};
try {{
  await navigator.clipboard.writeText(value);
  return "ok";
}} catch (e) {{}}
try {{
  const ta = document.createElement("textarea");
  ta.value = value;
  ta.style.position = "fixed";
  ta.style.left = "-9999px";
  document.body.appendChild(ta);
  ta.select();
  const ok = document.execCommand("copy");
  ta.remove();
  return ok ? "ok" : "fail";
}} catch (e) {{}}
return "fail";
"#,
        value = serde_json::to_string(value).unwrap_or_else(|_| "\"\"".to_string()),
    );
    let eval = document::eval(&js);
    matches!(eval.join::<String>().await, Ok(s) if s == "ok")
}

/// 调起系统分享面板（navigator.share）；不支持或出错时回退到剪贴板。
/// 返回 shared / cancelled / copied / failed。
async fn share_invite(code: &str, link: &str) -> String {
    let text = format!("我在用 AI-N，邀请你一起用。邀请码 {code}，好友充值，你返 20%。");
    let js = format!(
        r#"
const text = {text};
const url = {link};
const copyText = async () => {{
  try {{
    await navigator.clipboard.writeText(text + " " + url);
    return "copied";
  }} catch (e) {{}}
  try {{
    const ta = document.createElement("textarea");
    ta.value = text + " " + url;
    ta.style.position = "fixed";
    ta.style.left = "-9999px";
    document.body.appendChild(ta);
    ta.select();
    const ok = document.execCommand("copy");
    ta.remove();
    return ok ? "copied" : "failed";
  }} catch (e) {{}}
  return "failed";
}};
if (!navigator.share) {{
  return await copyText();
}}
try {{
  await navigator.share({{ title: "AI-N 邀请", text: text, url: url }});
  return "shared";
}} catch (e) {{
  // 用户主动取消：静默处理
  if (e && e.name === "AbortError") return "cancelled";
  return await copyText();
}}
"#,
        text = serde_json::to_string(&text).unwrap_or_else(|_| "\"\"".to_string()),
        link = serde_json::to_string(link).unwrap_or_else(|_| "\"\"".to_string()),
    );
    let eval = document::eval(&js);
    eval.join::<String>()
        .await
        .unwrap_or_else(|_| "failed".to_string())
}

/// 拉取邀请返利数据：写入弹层状态，并缓存邀请码/链接给顶部分享按钮复用。
fn load_invite(
    session: Signal<Option<Session>>,
    mut ui: UiState,
    mut info: Signal<Option<api::InviteInfo>>,
    mut loading: Signal<bool>,
    mut error: Signal<String>,
) {
    loading.set(true);
    error.set(String::new());
    spawn(async move {
        let Some(sess) = session() else {
            loading.set(false);
            error.set("请先登录".to_string());
            return;
        };
        match sess.api().invite_me().await {
            Ok(v) => {
                ui.invite_code.set(v.code.clone());
                ui.invite_link.set(v.link.clone());
                info.set(Some(v));
            }
            Err(e) => error.set(e),
        }
        loading.set(false);
    });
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
    let mut state = ChatState {
        messages: use_signal(Vec::<ChatMsg>::new),
        draft: use_signal(String::new),
        attachments: use_signal(Vec::<Attachment>::new),
        sending: use_signal(|| false),
        error: use_signal(String::new),
        think_started: use_signal(|| 0i64),
        active_id: use_signal(|| format!("{}-0", now_secs())),
        conversations: use_signal(Vec::<store::StoredConversation>::new),
        private: use_signal(|| false),
    };
    // 主题与抽屉状态：通过 context 下发给各页面，切换主题立即全局生效。
    let mut ui = UiState {
        theme: use_signal(light),
        drawer_open: use_signal(|| false),
        drawer_closing: use_signal(|| false),
        pin: use_signal(String::new),
        pin_open: use_signal(|| false),
        invite_open: use_signal(|| false),
        settings_open: use_signal(|| false),
        invite_code: use_signal(String::new),
        invite_link: use_signal(String::new),
    };
    use_context_provider(|| ui);

    // 启动：先出界面，再补主题、历史与登录态（都不阻塞首屏）。
    use_hook(|| {
        spawn(async move {
            booted.set(true);
            // 首次启动跟随系统亮/暗模式，之后由「切换主题」按钮控制。
            if let Ok(Some(true)) = eval_bool_timeout(
                "window.matchMedia('(prefers-color-scheme: light)').matches",
                1500,
            )
            .await
            {
                set_light(true);
                ui.theme.set(true);
            }
            let stored = store::load().await;
            prefs.set(stored.clone());
            ui.pin.set(stored.pin.clone());
            state.conversations.set(store::load_conversations().await);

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
                    route.set(Route::Home);
                    // 预热邀请码缓存：分享按钮命中缓存就能直接调起系统分享面板。
                    if let Some(sess) = session() {
                        let api = sess.api();
                        let mut ui2 = ui;
                        spawn(async move {
                            if let Ok(v) = api.invite_me().await {
                                ui2.invite_code.set(v.code);
                                ui2.invite_link.set(v.link);
                            }
                        });
                    }
                }
            }
        });
    });

    // 心跳：窗口可见时每 10s 刷新 last_active；窗口隐藏时 JS 暂停，心跳自然停止。
    use_hook(|| {
        spawn(async move {
            loop {
                let visible = document::eval("document.visibilityState === 'visible'")
                    .join::<bool>()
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

    let screen = match route() {
        Route::Login => rsx! { LoginScreen { prefs, session, route } },
        Route::EmailLogin => rsx! { EmailLoginScreen { prefs, session, route } },
        Route::Home => rsx! { HomeScreen { session, route, state } },
        Route::Chat => rsx! { ChatScreen { prefs, session, route, state } },
        Route::Code => rsx! { CodeScreen { session, route, state } },
        Route::Position => rsx! { PositionScreen { session, route, state } },
        Route::Market => rsx! { MarketScreen { session, route, state } },
    };
    // 侧栏打开时把主页面整体右移，做出「主页被顶到右边」的效果；
    // 收起时和抽屉滑出同步左移，两边一起回到原位。
    let page_shift = if (ui.drawer_open)() && !(ui.drawer_closing)() {
        "translateX(min(76vw,330px))"
    } else {
        "none"
    };
    rsx! {
        div {
            style: "height:100%;transform:{page_shift};\
                    transition:transform .24s cubic-bezier(.22,.61,.36,1);",
            {screen}
        }
        if (ui.drawer_open)() {
            Drawer { prefs, session, route, state, ui }
        }
        if (ui.pin_open)() {
            PinSheet { prefs, state, route, ui }
        }
        if (ui.invite_open)() {
            InviteSheet { session, ui }
        }
        if (ui.settings_open)() {
            SettingsSheet { ui }
        }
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
                        pin: (prefs)().pin.clone(),
                    };
                    store::save(&new_prefs);
                    prefs.set(new_prefs);
                    session.set(Some(Session {
                        server: api::WORKERS_BASE.to_string(),
                        token: auth.token,
                        username: auth.username,
                        model,
                    }));
                    route.set(Route::Home);
                }
                Err(e) => toast.set(e),
            }
            guest_busy.set(false);
        });
    };

    rsx! {
        div {
            style: "min-height:100vh;background:{bg()};color:{text()};display:flex;flex-direction:column;\
                    padding:env(safe-area-inset-top) 20px \
                    calc(env(safe-area-inset-bottom) + 20px);box-sizing:border-box;",
            style { dangerous_inner_html: global_css() }

            // 顶部品牌区：占满卡片上方空间并居中（Logo 与文字居中）
            div {
                style: "flex:1;width:100%;display:flex;align-items:center;justify-content:center;",
                div {
                    style: "display:flex;align-items:center;justify-content:center;gap:16px;",
                    img {
                        src: "{app_icon_data_url()}",
                        style: "width:52px;height:52px;border-radius:14px;object-fit:cover;\
                                image-rendering:auto;",
                        alt: "AI-N",
                    }
                    div { style: "font-size:30px;font-weight:600;letter-spacing:-0.6px;", "AI-N" }
                }
            }

            // 中间：登录提示卡片（对应 superbot 的登录条）
            div {
                style: "width:100%;max-width:400px;margin:0 auto;",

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

                    // 其他登录方式：默认展开，每项左侧带图标
                    div {
                        style: "display:flex;flex-direction:column;gap:8px;margin-top:8px;",
                        button {
                            r#type: "button",
                            style: "display:flex;align-items:center;justify-content:center;gap:8px;\
                                    width:100%;min-height:38px;border-radius:8px;\
                                    border:1px solid {border()};background:transparent;\
                                    color:{text()};font-size:14px;cursor:pointer;",
                            onclick: move |_| route.set(Route::EmailLogin),
                            span {
                                style: "width:17px;height:17px;display:flex;align-items:center;justify-content:center;",
                                dangerous_inner_html: r#"<svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><rect x="3" y="5" width="18" height="14" rx="2.5"/><path d="m4 7 8 6 8-6"/></svg>"#,
                            }
                            "邮箱登录"
                        }
                        button {
                            r#type: "button",
                            style: "display:flex;align-items:center;justify-content:center;gap:8px;\
                                    width:100%;min-height:38px;border-radius:8px;\
                                    border:1px solid {border()};background:transparent;\
                                    color:{text()};font-size:14px;cursor:pointer;",
                            onclick: move |_| toast.set("Apple 登录即将上线，敬请期待".to_string()),
                            span {
                                style: "width:17px;height:17px;display:flex;align-items:center;justify-content:center;",
                                dangerous_inner_html: r#"<svg width="17" height="17" viewBox="0 0 24 24" fill="currentColor"><path d="M16.36 12.63c.02 2.6 2.28 3.47 2.31 3.48-.02.06-.36 1.24-1.19 2.45-.72 1.05-1.47 2.1-2.64 2.12-1.15.02-1.52-.68-2.84-.68-1.31 0-1.73.66-2.82.7-1.13.04-1.99-1.13-2.71-2.18-1.48-2.14-2.61-6.05-1.09-8.69.76-1.31 2.11-2.14 3.58-2.16 1.11-.02 2.15.75 2.83.75.67 0 1.93-.92 3.26-.79.55.02 2.1.22 3.09 1.67-.08.05-1.85 1.08-1.83 3.19M14.2 4.4c.59-.72 1-1.72.89-2.71-.86.03-1.9.57-2.52 1.29-.55.63-1.03 1.64-.9 2.61.96.08 1.94-.48 2.53-1.19"/></svg>"#,
                            }
                            "使用 Apple 登录"
                        }
                        button {
                            r#type: "button",
                            style: "display:flex;align-items:center;justify-content:center;gap:8px;\
                                    width:100%;min-height:38px;border-radius:8px;\
                                    border:1px solid {border()};background:transparent;\
                                    color:{text()};font-size:14px;cursor:pointer;",
                            onclick: move |_| toast.set("Web3 钱包登录即将上线，敬请期待".to_string()),
                            span {
                                style: "width:17px;height:17px;display:flex;align-items:center;justify-content:center;",
                                dangerous_inner_html: r#"<svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><path d="M3 7.5A2.5 2.5 0 0 1 5.5 5H18a3 3 0 0 1 3 3v9a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3z"/><path d="M3 9h15"/><circle cx="16.5" cy="13.5" r="1.2" fill="currentColor" stroke="none"/></svg>"#,
                            }
                            "连接 Web3 钱包"
                        }
                    }
                }
            }

            // 底部：免登录体验（贴底显示，顶部空间与品牌区对称）
            div {
                style: "flex:1;width:100%;max-width:400px;margin:0 auto;display:flex;\
                        flex-direction:column;align-items:center;justify-content:flex-end;gap:12px;\
                        padding-top:16px;",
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
            pin: (prefs)().pin.clone(),
        };
        store::save(&new_prefs);
        prefs.set(new_prefs);
        session.set(Some(Session {
            server: api::WORKERS_BASE.to_string(),
            token: auth.token,
            username: auth.username,
            model,
        }));
        route.set(Route::Home);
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

// —— PPT 移动端共享组件 ——

/// 上下文窗口的粗略估算（与网页版口径一致）。
#[derive(Clone, Copy, PartialEq)]
struct ContextUsage {
    limit: i64,
    sys: i64,
    tools: i64,
    skills: i64,
    conv: i64,
    used: i64,
    free: i64,
}

/// 系统提示词、工具、技能目录按固定开销估算，对话按字数折算。
fn context_usage(state: ChatState) -> ContextUsage {
    let chars: usize = (state.messages)().iter().map(|m| m.text.chars().count()).sum();
    let limit = 1_000_000i64;
    let sys = 26_000i64;
    let tools = 4_100i64;
    let skills = 475i64;
    let conv = (chars / 3) as i64;
    let raw = sys + tools + skills + conv;
    ContextUsage {
        limit,
        sys,
        tools,
        skills,
        conv,
        used: raw.min(limit),
        free: (limit - raw).max(0),
    }
}

/// 26K / 1.2M / 475 这类短数字。
fn compact_tokens(n: i64) -> String {
    if n >= 1_000_000 {
        let v = n as f64 / 1_000_000.0;
        if (v - v.round()).abs() < 0.05 {
            format!("{}M", v.round() as i64)
        } else {
            format!("{v:.1}M")
        }
    } else if n >= 1_000 {
        let v = n as f64 / 1_000.0;
        if n < 10_000 {
            format!("{v:.1}K")
        } else {
            format!("{v:.0}K")
        }
    } else {
        format!("{n}")
    }
}

/// 顶栏右上角的环形用量指示：灰色底环 + 蓝色用量弧。
fn ring_svg(pct: f64) -> String {
    let r = 9.0f64;
    let circumference = 2.0 * std::f64::consts::PI * r;
    let p = pct.clamp(0.0, 100.0).max(12.0);
    let offset = circumference * (1.0 - p / 100.0);
    format!(
        r#"<svg width="24" height="24" viewBox="0 0 24 24" fill="none"><circle cx="12" cy="12" r="{r}" stroke="currentColor" stroke-opacity="0.22" stroke-width="2.4"/><circle cx="12" cy="12" r="{r}" stroke="{blue}" stroke-width="2.4" stroke-linecap="round" stroke-dasharray="{c:.2}" stroke-dashoffset="{offset:.2}" transform="rotate(-90 12 12)"/></svg>"#,
        r = r,
        blue = BRAND_BLUE,
        c = circumference,
        offset = offset,
    )
}

/// 上下文面板的一行：色点 + 名称 + 估算值 + 占比 + 细进度条 + 说明。
#[component]
fn ContextRow(color: String, label: String, value: i64, limit: i64, note: String) -> Element {
    let pct = value as f64 / limit as f64 * 100.0;
    let pct_text = if pct < 0.1 {
        "<0.1%".to_string()
    } else if pct < 10.0 {
        format!("{pct:.1}%")
    } else {
        format!("{pct:.0}%")
    };
    let bar = format!("{:.1}%", (pct * 10.0).min(100.0));
    rsx! {
        div {
            style: "display:flex;gap:9px;margin-bottom:19px;",
            div {
                style: "width:9px;height:9px;border-radius:50%;margin-top:7px;flex-shrink:0;\
                        background:{color};",
            }
            div {
                style: "flex:1;min-width:0;",
                div {
                    style: "display:flex;align-items:baseline;gap:8px;",
                    div {
                        style: "flex:1;min-width:0;font-size:15px;font-weight:600;\
                                overflow:hidden;text-overflow:ellipsis;white-space:nowrap;",
                        "{label}"
                    }
                    div {
                        style: "font-size:14px;color:{muted()};font-variant-numeric:tabular-nums;",
                        "{compact_tokens(value)}"
                    }
                    div {
                        style: "min-width:44px;text-align:right;font-size:14px;color:{muted()};\
                                font-variant-numeric:tabular-nums;",
                        "{pct_text}"
                    }
                }
                div {
                    style: "height:4px;border-radius:2px;background:{pill()};margin:8px 0 9px;\
                            overflow:hidden;",
                    div { style: "height:100%;border-radius:2px;width:{bar};background:{color};" }
                }
                div {
                    style: "font-size:11px;line-height:1.55;color:{muted()};",
                    "{note}"
                }
            }
        }
    }
}

#[component]
fn TopBar(
    title: String,
    dark: bool,
    mut route: Signal<Route>,
    state: ChatState,
    session: Signal<Option<Session>>,
) -> Element {
    let _ = dark;
    let mut ui = use_context::<UiState>();
    let mut hint = use_signal(String::new);
    // 分享进行中：避免重复点按叠加多个系统分享面板。
    let mut sharing = use_signal(|| false);
    // 右上角环形进度条：点击打开上下文估算面板。
    let mut show_ctx = use_signal(|| false);
    let usage = context_usage(state);
    let used_pct = format!("{:.2}%", usage.used as f64 / usage.limit as f64 * 100.0);
    let skill_pct = format!("{:.2}%", usage.skills as f64 / usage.limit as f64 * 100.0);
    let title_text = if title.is_empty() {
        "新建对话".to_string()
    } else {
        title
    };
    rsx! {
        div {
            style: "height:60px;flex-shrink:0;display:flex;align-items:center;gap:8px;\
                    padding:0 14px;color:{text()};",
            button {
                r#type: "button",
                title: "打开侧栏",
                style: "width:42px;height:42px;flex-shrink:0;border:0;border-radius:14px;\
                        background:{pill()};color:{text()};display:flex;align-items:center;\
                        justify-content:center;padding:0;cursor:pointer;",
                onclick: move |_| open_drawer(ui),
                dangerous_inner_html: r#"<svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round"><rect x="3" y="4" width="18" height="16" rx="4"/><path d="M9 4v16"/></svg>"#,
            }
            button {
                r#type: "button",
                title: "新建对话",
                style: "height:42px;display:flex;align-items:center;gap:7px;padding:0 16px;\
                        border:0;border-radius:21px;background:{pill()};color:{text()};\
                        font-size:15px;font-weight:600;cursor:pointer;max-width:190px;",
                onclick: move |_| new_conversation(state, route),
                span {
                    style: "overflow:hidden;text-overflow:ellipsis;white-space:nowrap;",
                    "{title_text}"
                }
                span {
                    style: "display:flex;align-items:center;color:{muted()};",
                    dangerous_inner_html: r#"<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="m6 9 6 6 6-6"/></svg>"#,
                }
            }
            div { style: "flex:1;" }
            div {
                style: "display:flex;align-items:center;gap:2px;padding:4px;border-radius:23px;\
                        background:{pill()};",
                button {
                    r#type: "button",
                    title: "私密对话",
                    style: "width:34px;height:34px;border:0;border-radius:50%;background:transparent;\
                            color:{muted()};display:flex;align-items:center;justify-content:center;\
                            padding:0;cursor:pointer;",
                    onclick: move |_| open_pin(ui),
                    dangerous_inner_html: r#"<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M6.8 9.9 8.3 6.7c.3-.7 1-1.2 1.8-1.2h3.8c.8 0 1.5.5 1.8 1.2l1.5 3.2"/><path d="M3 10.8h18"/><circle cx="7.6" cy="16" r="2.4"/><circle cx="16.4" cy="16" r="2.4"/><path d="M10 16h4"/></svg>"#,
                }
                button {
                    r#type: "button",
                    title: "分享",
                    style: "width:34px;height:34px;border:0;border-radius:50%;background:transparent;\
                            color:{muted()};display:flex;align-items:center;justify-content:center;\
                            padding:0;cursor:pointer;",
                    onclick: move |_| {
                        if sharing() {
                            return;
                        }
                        let Some(sess) = session() else {
                            hint.set("请先登录".to_string());
                            return;
                        };
                        if sess.token.trim().is_empty() {
                            hint.set("请先登录".to_string());
                            return;
                        }
                        // 已缓存邀请链接就直接分享，省掉一次网络往返。
                        let cached_code = (ui.invite_code)();
                        let cached_link = (ui.invite_link)();
                        sharing.set(true);
                        spawn(async move {
                            let (code, link) = if !cached_code.is_empty() && !cached_link.is_empty()
                            {
                                (cached_code, cached_link)
                            } else {
                                match sess.api().invite_me().await {
                                    Ok(v) => {
                                        ui.invite_code.set(v.code.clone());
                                        ui.invite_link.set(v.link.clone());
                                        (v.code, v.link)
                                    }
                                    Err(_) => {
                                        hint.set("分享失败，请稍后重试".to_string());
                                        sharing.set(false);
                                        return;
                                    }
                                }
                            };
                            match share_invite(&code, &link).await.as_str() {
                                // 分享成功不打扰，取消保持静默。
                                "copied" => hint.set("邀请链接已复制".to_string()),
                                "failed" => hint.set("分享失败，请稍后重试".to_string()),
                                _ => {}
                            }
                            sharing.set(false);
                        });
                    },
                    dangerous_inner_html: r#"<svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 16V4"/><path d="m8 8 4-4 4 4"/><path d="M5 14v4a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-4"/></svg>"#,
                }
                button {
                    r#type: "button",
                    title: "上下文用量",
                    style: "width:30px;height:30px;margin-right:2px;border:0;border-radius:50%;\
                            background:transparent;color:{muted()};padding:0;cursor:pointer;\
                            display:flex;align-items:center;justify-content:center;",
                    onclick: move |_| show_ctx.set(true),
                    dangerous_inner_html: ring_svg(usage.used as f64 / usage.limit as f64 * 100.0),
                }
            }
        }

        // 上下文估算面板：结构对齐参考图，底部不提供「完整明细」。
        if show_ctx() {
            div {
                style: "position:fixed;inset:0;background:rgba(0,0,0,0.55);z-index:60;",
                onclick: move |_| show_ctx.set(false),
                div {
                    style: "position:absolute;left:0;right:0;bottom:0;max-height:86%;\
                            overflow-y:auto;box-sizing:border-box;background:{bg()};\
                            color:{text()};border-top:1px solid {border()};\
                            border-radius:22px 22px 0 0;\
                            padding:10px 18px calc(env(safe-area-inset-bottom) + 20px);",
                    onclick: move |e| e.stop_propagation(),
                    div {
                        style: "width:38px;height:4px;border-radius:2px;background:{muted()};\
                                opacity:0.35;margin:2px auto 16px;",
                    }
                    div {
                        style: "display:flex;align-items:baseline;justify-content:space-between;\
                                gap:10px;margin-bottom:13px;",
                        div {
                            style: "font-size:23px;font-weight:600;letter-spacing:-0.5px;",
                            "上下文"
                            span {
                                style: "font-size:12px;font-weight:400;color:{muted()};\
                                        margin-left:8px;",
                                "估算"
                            }
                        }
                        div {
                            style: "font-size:14px;color:{muted()};white-space:nowrap;\
                                    font-variant-numeric:tabular-nums;",
                            "{compact_tokens(usage.used)} / {compact_tokens(usage.limit)}"
                        }
                    }
                    div {
                        style: "display:flex;height:8px;border-radius:4px;overflow:hidden;\
                                background:{pill()};margin-bottom:22px;",
                        div { style: "height:100%;width:{used_pct};background:{BRAND_BLUE};" }
                        div { style: "height:100%;width:{skill_pct};background:#8FBF9F;" }
                    }
                    ContextRow {
                        color: BRAND_BLUE.to_string(),
                        label: "系统提示词".to_string(),
                        value: usage.sys,
                        limit: usage.limit,
                        note: "系统指令与安全策略，按字符数估算".to_string(),
                    }
                    ContextRow {
                        color: BRAND_BLUE.to_string(),
                        label: "工具".to_string(),
                        value: usage.tools,
                        limit: usage.limit,
                        note: "已发送 1 个工具，含名称与说明；按说明长度估算".to_string(),
                    }
                    ContextRow {
                        color: "#8FBF9F".to_string(),
                        label: "技能目录".to_string(),
                        value: usage.skills,
                        limit: usage.limit,
                        note: "12 条技能描述已载入".to_string(),
                    }
                    if usage.conv > 0 {
                        ContextRow {
                            color: BRAND_BLUE.to_string(),
                            label: "对话记录".to_string(),
                            value: usage.conv,
                            limit: usage.limit,
                            note: "当前会话的消息与附件文本".to_string(),
                        }
                    }
                    ContextRow {
                        color: "#8E8E93".to_string(),
                        label: "剩余空间".to_string(),
                        value: usage.free,
                        limit: usage.limit,
                        note: "可用于后续对话与工具调用".to_string(),
                    }
                }
            }
        }

        if !hint().is_empty() {
            div {
                style: "position:fixed;left:50%;bottom:120px;transform:translateX(-50%);z-index:90;\
                        background:{pill()};color:{text()};font-size:12px;padding:10px 16px;\
                        border-radius:20px;box-shadow:0 8px 24px rgba(0,0,0,0.3);",
                onclick: move |_| hint.set(String::new()),
                "{hint}"
            }
        }
    }
}

#[component]
fn BottomNav(mut route: Signal<Route>, state: ChatState, dark: bool) -> Element {
    let _ = state;
    let current = route();
    // 仓位诊断归在 AI 页面下，因此 AI 包含首页、对话与仓位三个子页面。
    let ai_active = matches!(current, Route::Home | Route::Chat | Route::Code | Route::Position);
    let market_active = matches!(current, Route::Market);
    let background = if dark { DARK_BG } else { PAPER };
    let border_color = if dark { DARK_BORDER } else { LIGHT_BORDER };
    let inactive = if dark { DARK_MUTED } else { LIGHT_MUTED };
    let active = if dark { DARK_TEXT } else { INK };
    let market_color = if market_active { active } else { inactive };
    let ai_opacity = if ai_active { "1" } else { "0.45" };
    let market_opacity = if market_active { "1" } else { "0.55" };
    let ai_label = if ai_active { active } else { inactive };
    let market_label = if market_active { active } else { inactive };
    let ai_logo = icon_data_url(!dark);
    rsx! {
        nav {
            style: "height:calc(env(safe-area-inset-bottom) + 62px);flex-shrink:0;box-sizing:border-box;\
                    padding:6px 62px env(safe-area-inset-bottom);display:flex;align-items:center;\
                    justify-content:space-between;background:{background};border-top:1px solid {border_color};",
            button {
                r#type: "button",
                title: "AI",
                style: "width:56px;border:0;background:transparent;padding:4px 0;cursor:pointer;\
                        display:flex;flex-direction:column;align-items:center;gap:3px;",
                onclick: move |_| route.set(Route::Home),
                img {
                    src: "{ai_logo}",
                    style: "width:22px;height:22px;border-radius:50%;object-fit:cover;\
                            opacity:{ai_opacity};",
                    alt: "AI",
                }
                span { style: "font-size:10px;font-weight:600;color:{ai_label};", "AI" }
            }
            button {
                r#type: "button",
                title: "市场",
                style: "width:56px;border:0;background:transparent;padding:4px 0;cursor:pointer;\
                        display:flex;flex-direction:column;align-items:center;gap:3px;",
                onclick: move |_| route.set(Route::Market),
                div {
                    style: "display:flex;align-items:center;justify-content:center;\
                            color:{market_color};opacity:{market_opacity};",
                    dangerous_inner_html: r#"<svg width="21" height="21" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linejoin="round"><path d="M13 2 4 14h6l-1 8 9-12h-6z"/></svg>"#,
                }
                span { style: "font-size:10px;font-weight:600;color:{market_label};", "市场" }
            }
        }
    }
}

/// 首页与对话页共用的输入框：参考图样式（圆角面板 + 圆形加号 / 麦克风 / 蓝色主按钮）。
#[component]
fn Composer(sess: Session, state: ChatState, dark: bool, mut route: Signal<Route>) -> Element {
    let _ = dark;
    let mut show_attach = use_signal(|| false);
    let mut hint = use_signal(String::new);
    // 输入面板上拉 / 下拉：展开后多一行模式按钮，收起只留输入行。
    let mut expanded = use_signal(|| false);
    let mut drag_from = use_signal(|| 0.0f64);
    let foreground = text();
    let secondary = muted();
    let border_color = border();
    let sending = (state.sending)();
    let send_opacity = if sending { "0.5" } else { "1" };
    let rows = if light() { 1 } else { 1 };
    let atts = (state.attachments)();
    let has_text = !(state.draft)().trim().is_empty();
    let send_icon = if has_text {
        r#"<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 19V5M5 12l7-7 7 7"/></svg>"#
    } else {
        r#"<svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M4 10v4M8 7v10M12 4v16M16 7v10M20 10v4"/></svg>"#
    };
    let sess_enter = sess.clone();
    let expand_max = if expanded() { "52px" } else { "0px" };
    rsx! {
        div {
            style: "flex-shrink:0;padding:0;background:transparent;",
            if !atts.is_empty() {
                div {
                    style: "display:flex;gap:8px;overflow-x:auto;padding:0 12px 8px;",
                    for (ai, a) in atts.iter().enumerate() {
                        div {
                            key: "att{ai}",
                            style: "position:relative;flex-shrink:0;",
                            if let Some(url) = &a.image {
                                img {
                                    src: "{url}",
                                    style: "width:56px;height:56px;object-fit:cover;border-radius:10px;\
                                            display:block;border:1px solid {border_color};",
                                    alt: "{a.name}",
                                }
                            } else {
                                div {
                                    style: "display:flex;align-items:center;height:56px;box-sizing:border-box;\
                                            padding:0 10px;border-radius:10px;background:{pill()};\
                                            border:1px solid {border_color};color:{secondary};font-size:11px;\
                                            max-width:160px;overflow:hidden;",
                                    span { style: "overflow:hidden;text-overflow:ellipsis;white-space:nowrap;", "{a.name}" }
                                }
                            }
                            button {
                                r#type: "button",
                                style: "position:absolute;top:-5px;right:-5px;width:18px;height:18px;\
                                        border-radius:50%;border:1px solid {border_color};background:{pill()};\
                                        color:{secondary};font-size:11px;line-height:1;padding:0;cursor:pointer;",
                                onclick: move |_| { state.attachments.write().remove(ai); },
                                "×"
                            }
                        }
                    }
                }
            }
            if !hint().is_empty() {
                div {
                    style: "text-align:center;color:{secondary};font-size:11px;padding:0 12px 6px;",
                    "{hint}"
                }
            }
            // 输入面板：通栏贴住底部导航，顶部两角圆角，可上拉展开 / 下拉收起
            div {
                style: "width:100%;box-sizing:border-box;background:{pill()};\
                        border-radius:22px 22px 0 0;padding:6px 12px 10px;",
                button {
                    r#type: "button",
                    title: if expanded() { "下拉收起" } else { "上拉展开" },
                    style: "display:block;width:100%;padding:4px 0 8px;border:0;\
                            background:transparent;cursor:pointer;",
                    onmousedown: move |e| drag_from.set(e.data().client_coordinates().y),
                    onclick: move |e| {
                        let dy = e.data().client_coordinates().y - drag_from();
                        if dy < -16.0 {
                            expanded.set(true);
                        } else if dy > 16.0 {
                            expanded.set(false);
                        } else {
                            let next = !expanded();
                            expanded.set(next);
                        }
                    },
                    div {
                        style: "width:38px;height:4px;border-radius:2px;background:{secondary};\
                                opacity:0.35;margin:0 auto;",
                    }
                }
                div {
                    style: "display:flex;align-items:flex-end;gap:8px;",
                    button {
                        r#type: "button",
                        title: "添加附件",
                        style: "flex-shrink:0;width:36px;height:36px;border:0;border-radius:50%;\
                                background:{pill_soft()};color:{foreground};display:flex;\
                                align-items:center;justify-content:center;padding:0;cursor:pointer;",
                        onclick: move |_| show_attach.set(true),
                        dangerous_inner_html: r#"<svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg>"#,
                    }
                    textarea {
                        rows,
                        placeholder: "问 AI-N 任何问题…",
                        value: (state.draft)(),
                        style: "flex:1;min-width:0;display:block;box-sizing:border-box;resize:none;\
                                border:0;background:transparent;color:{foreground};font-size:15px;\
                                line-height:22px;padding:7px 0;outline:none;max-height:110px;",
                        oninput: move |e| state.draft.set(e.value()),
                        // 回车直接发送（Shift+Enter 换行），避免依赖点击蓝色按钮
                        onkeydown: move |e| {
                            if e.key() == Key::Enter && !e.modifiers().shift() {
                                e.prevent_default();
                                if !(state.draft)().trim().is_empty() || !(state.attachments)().is_empty() {
                                    send_chat(sess_enter.clone(), state);
                                    route.set(Route::Chat);
                                }
                            }
                        },
                    }
                    button {
                        r#type: "button",
                        title: "语音输入",
                        style: "flex-shrink:0;width:36px;height:36px;border:0;border-radius:50%;\
                                background:{pill_soft()};color:{foreground};display:flex;\
                                align-items:center;justify-content:center;padding:0;cursor:pointer;",
                        onclick: move |_| hint.set("语音输入即将上线，敬请期待".to_string()),
                        dangerous_inner_html: r#"<svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5 11a7 7 0 0 0 14 0"/><path d="M12 18v3"/></svg>"#,
                    }
                    button {
                        r#type: "button",
                        disabled: sending,
                        title: if has_text { "发送" } else { "语音" },
                        style: "flex-shrink:0;width:36px;height:36px;border:0;border-radius:50%;\
                                background:{BRAND_BLUE};color:#ffffff;display:flex;align-items:center;\
                                justify-content:center;padding:0;cursor:pointer;opacity:{send_opacity};",
                        onclick: move |_| {
                            if has_text {
                                send_chat(sess.clone(), state);
                                route.set(Route::Chat);
                            } else {
                                hint.set("语音输入即将上线，敬请期待".to_string());
                            }
                        },
                        dangerous_inner_html: send_icon,
                    }
                }
                // 上拉后展开的模式行：对齐参考图的三段胶囊
                div {
                    style: "max-height:{expand_max};\
                            overflow:hidden;transition:max-height .22s ease;",
                    div {
                        style: "display:flex;align-items:center;justify-content:center;gap:16px;\
                                padding:10px 0 2px;color:{secondary};",
                        button {
                            r#type: "button",
                            style: "display:flex;align-items:center;gap:4px;border:0;\
                                    background:transparent;color:{secondary};font-size:12px;\
                                    padding:4px 2px;cursor:pointer;",
                            onclick: move |_| hint.set("深度思考开关即将上线".to_string()),
                            span { "✦" }
                            span { "关闭" }
                            span { "⌄" }
                        }
                        button {
                            r#type: "button",
                            style: "display:flex;align-items:center;gap:4px;border:0;\
                                    background:transparent;color:{secondary};font-size:12px;\
                                    padding:4px 2px;cursor:pointer;",
                            onclick: move |_| hint.set("智能体选择即将上线".to_string()),
                            span { "◎" }
                            span { "智能体" }
                            span { "⌄" }
                        }
                        button {
                            r#type: "button",
                            style: "display:flex;align-items:center;gap:4px;border:0;\
                                    background:transparent;color:{secondary};font-size:12px;\
                                    padding:4px 2px;cursor:pointer;max-width:46%;overflow:hidden;",
                            onclick: move |_| hint.set("模型切换请到对话页顶部".to_string()),
                            span { "◈" }
                            span {
                                style: "overflow:hidden;text-overflow:ellipsis;white-space:nowrap;",
                                "{sess.model}"
                            }
                            span { "⌄" }
                        }
                    }
                }
            }
            if !(state.error)().is_empty() {
                div { style: "color:{DOWN};font-size:11px;line-height:16px;padding:7px 6px 0;", "{state.error}" }
            }
        }

        if show_attach() {
            div {
                style: "position:fixed;inset:0;background:rgba(0,0,0,0.55);z-index:50;\
                        display:flex;align-items:flex-end;",
                onclick: move |_| show_attach.set(false),
                div {
                    style: "width:100%;background:{pill()};border-top:1px solid {border_color};\
                            border-radius:20px 20px 0 0;padding:10px 8px \
                            calc(env(safe-area-inset-bottom) + 14px);color:{foreground};",
                    div { style: "width:34px;height:4px;border-radius:2px;background:{secondary};\
                               opacity:0.35;margin:0 auto 8px;" }
                    button {
                        r#type: "button",
                        style: "display:flex;align-items:center;gap:12px;width:100%;text-align:left;\
                                padding:14px;border:0;border-radius:10px;background:transparent;\
                                color:{foreground};font-size:14px;cursor:pointer;",
                        onclick: move |_| {
                            show_attach.set(false);
                            pick_and_attach(file_picker_js("image/*", None), state.attachments, state.error);
                        },
                        span { "▧" }
                        "Photo library"
                    }
                    button {
                        r#type: "button",
                        style: "display:flex;align-items:center;gap:12px;width:100%;text-align:left;\
                                padding:14px;border:0;border-radius:10px;background:transparent;\
                                color:{foreground};font-size:14px;cursor:pointer;",
                        onclick: move |_| {
                            show_attach.set(false);
                            pick_and_attach(file_picker_js("image/*", Some("environment")), state.attachments, state.error);
                        },
                        span { "◉" }
                        "Camera"
                    }
                    button {
                        r#type: "button",
                        style: "display:flex;align-items:center;gap:12px;width:100%;text-align:left;\
                                padding:14px;border:0;border-radius:10px;background:transparent;\
                                color:{foreground};font-size:14px;cursor:pointer;",
                        onclick: move |_| {
                            show_attach.set(false);
                            pick_and_attach(file_picker_js("*/*", None), state.attachments, state.error);
                        },
                        span { "▤" }
                        "Choose a file"
                    }
                    button {
                        r#type: "button",
                        style: "display:flex;align-items:center;gap:12px;width:100%;text-align:left;\
                                padding:14px;border:0;border-radius:10px;background:transparent;\
                                color:{foreground};font-size:14px;cursor:pointer;",
                        onclick: move |_| {
                            show_attach.set(false);
                            pick_and_attach(CLIPBOARD_JS.to_string(), state.attachments, state.error);
                        },
                        span { "▣" }
                        "Paste from clipboard"
                    }
                    div { style: "height:1px;background:{border_color};margin:4px 14px;" }
                    button {
                        r#type: "button",
                        style: "display:flex;align-items:center;gap:12px;width:100%;text-align:left;\
                                padding:14px;border:0;border-radius:10px;background:transparent;\
                                color:{foreground};font-size:14px;cursor:pointer;",
                        onclick: move |_| {
                            show_attach.set(false);
                            route.set(Route::Position);
                        },
                        span { "◈" }
                        "仓位诊断"
                    }
                }
            }
        }
    }
}

// —— UI/01：通用 AI 首页 ——
#[component]
fn HomeScreen(
    mut session: Signal<Option<Session>>,
    mut route: Signal<Route>,
    state: ChatState,
) -> Element {
    let Some(sess) = session() else {
        route.set(Route::Login);
        return rsx! {};
    };
    let ui = use_context::<UiState>();
    let dark = !(ui.theme)();
    rsx! {
        div {
            style: "height:100vh;background:{bg()};color:{text()};display:flex;flex-direction:column;\
                    padding-top:env(safe-area-inset-top);box-sizing:border-box;overflow:hidden;",
            style { dangerous_inner_html: global_css() }
            TopBar { title: "", dark, route, state, session }
            main {
                style: "flex:1;min-height:0;overflow-y:auto;display:flex;flex-direction:column;\
                        justify-content:center;padding:20px 22px 12px;box-sizing:border-box;",
                div {
                    style: "max-width:360px;width:100%;margin:auto;",
                    div { style: "font-size:30px;line-height:40px;font-weight:600;letter-spacing:-1px;",
                        "今天，有什么可以帮您？"
                    }
                }
            }
            Composer { sess, state, dark, route }
            BottomNav { route, state, dark }
        }
    }
}

// —— UI/01：深色多轮对话 ——
#[component]
fn ChatScreen(
    mut prefs: Signal<Prefs>,
    mut session: Signal<Option<Session>>,
    mut route: Signal<Route>,
    state: ChatState,
) -> Element {
    let Some(sess) = session() else {
        route.set(Route::Login);
        return rsx! {};
    };
    let mut models = use_signal(Vec::<String>::new);
    let mut show_models = use_signal(|| false);
    let ui = use_context::<UiState>();
    let dark = !(ui.theme)();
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
    let list = (state.messages)();
    let think_secs = if (state.sending)() {
        (now_secs() - (state.think_started)()).max(0)
    } else {
        0
    };
    let current_model = sess.model.clone();
    let model_api = sess.api();
    // 顶栏胶囊显示当前对话标题（取首条用户消息），没有消息时回退到「新建对话」。
    let header_title = if (state.private)() {
        "私密对话".to_string()
    } else {
        (state.messages)
            .read()
            .iter()
            .find(|m| m.role == "user")
            .map(|m| {
                let t = m.text.trim();
                if t.is_empty() {
                    "图片 / 文件研究".to_string()
                } else {
                    t.chars().take(16).collect::<String>()
                }
            })
            .unwrap_or_default()
    };
    rsx! {
        div {
            class: "ain-chat",
            style: "height:100vh;background:{bg()};color:{text()};display:flex;flex-direction:column;\
                    padding-top:env(safe-area-inset-top);box-sizing:border-box;overflow:hidden;\
                    position:relative;",
            style { dangerous_inner_html: global_css() }
            TopBar { title: header_title, dark, route, state, session }
            div {
                style: "height:28px;flex-shrink:0;display:flex;justify-content:center;align-items:center;",
                button {
                    r#type: "button",
                    style: "border:0;border-radius:999px;background:{panel()};color:{muted()};\
                            font-size:10px;padding:4px 10px;cursor:pointer;max-width:75%;overflow:hidden;\
                            text-overflow:ellipsis;white-space:nowrap;",
                    onclick: move |_| {
                        let opening = !show_models();
                        show_models.set(opening);
                        if opening {
                            let api = model_api.clone();
                            spawn(async move {
                                if let Ok(l) = api.models().await { models.set(l); }
                            });
                        }
                    },
                    "{current_model}"
                }
            }
            div {
                id: "ain-feed",
                class: "ain-feed",
                style: "flex:1;min-height:0;overflow-y:auto;padding:18px 18px 10px;box-sizing:border-box;",
                if list.is_empty() {
                    div {
                        style: "height:100%;display:flex;flex-direction:column;align-items:center;\
                                justify-content:center;text-align:center;gap:13px;padding-bottom:50px;",
                        if (state.private)() {
                            div {
                                style: "color:{muted()};",
                                dangerous_inner_html: r#"<svg width="34" height="34" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M6.8 9.9 8.3 6.7c.3-.7 1-1.2 1.8-1.2h3.8c.8 0 1.5.5 1.8 1.2l1.5 3.2"/><path d="M3 10.8h18"/><circle cx="7.6" cy="16" r="2.4"/><circle cx="16.4" cy="16" r="2.4"/><path d="M10 16h4"/></svg>"#,
                            }
                            div { style: "font-size:23px;line-height:32px;font-weight:500;", "私密对话" }
                            div {
                                style: "font-size:12px;line-height:19px;color:{muted()};max-width:230px;",
                                "还没有私密记录。发送第一条消息后会保存在这里，只有输入 PIN 码才能查看。"
                            }
                        } else {
                            img {
                                src: "{icon_data_url(false)}",
                                style: "width:42px;height:42px;border-radius:50%;object-fit:cover;",
                                alt: "AI-N",
                            }
                            div { style: "font-size:23px;line-height:32px;font-weight:500;", "继续。还有什么？" }
                        }
                    }
                }
                for (idx, m) in list.iter().enumerate() {
                    if m.role == "user" {
                        div {
                            key: "u{idx}",
                            style: "display:flex;justify-content:flex-end;margin:0 0 22px;",
                            div {
                                style: "max-width:86%;background:{panel()};color:{text()};\
                                        border:1px solid {border()};border-radius:18px 18px 4px 18px;\
                                        padding:11px 14px;font-size:14px;line-height:22px;\
                                        white-space:pre-wrap;word-break:break-word;",
                                if !m.attachments.is_empty() {
                                    div {
                                        style: "display:flex;flex-wrap:wrap;gap:6px;margin-bottom:7px;",
                                        for (ai, a) in m.attachments.iter().enumerate() {
                                            if let Some(url) = &a.image {
                                                img {
                                                    key: "ua{idx}-{ai}",
                                                    src: "{url}",
                                                    style: "width:104px;height:104px;object-fit:cover;\
                                                            border-radius:10px;display:block;",
                                                    alt: "{a.name}",
                                                }
                                            } else {
                                                div {
                                                    key: "ua{idx}-{ai}",
                                                    style: "padding:4px 8px;border-radius:8px;background:{border()};\
                                                            color:{muted()};font-size:11px;max-width:100%;",
                                                    "▤ {a.name}"
                                                }
                                            }
                                        }
                                    }
                                }
                                if !m.text.is_empty() { "{m.text}" }
                            }
                        }
                    } else {
                        div {
                            key: "a{idx}",
                            style: "margin-bottom:25px;",
                            div {
                                style: "display:flex;align-items:center;gap:7px;margin-bottom:10px;",
                                img {
                                    src: "{icon_data_url(false)}",
                                    style: "width:21px;height:21px;border-radius:50%;object-fit:cover;",
                                    alt: "AI-N",
                                }
                                span { style: "font-size:11px;font-weight:600;", "AI-N" }
                                span { style: "font-size:10px;color:{muted()};", "· 金融智能" }
                            }
                            if m.text.is_empty() && m.pending {
                                div {
                                    style: "display:flex;align-items:center;gap:7px;color:{muted()};font-size:11px;",
                                    span {
                                        style: "display:inline-block;width:6px;height:6px;border-radius:50%;\
                                                background:currentColor;animation:ain-blink 1.1s ease-in-out infinite;",
                                    }
                                    if think_secs > 0 { "思考 {think_secs} 秒" } else { "思考中…" }
                                }
                            } else {
                                div { class: "ain-md", dangerous_inner_html: render_markdown(&m.text) }
                            }
                        }
                    }
                }
            }
            Composer { sess, state, dark, route }
            BottomNav { route, state, dark }

            if show_models() {
                div {
                    style: "position:fixed;inset:0;background:rgba(0,0,0,0.6);z-index:60;\
                            display:flex;align-items:flex-end;",
                    onclick: move |_| show_models.set(false),
                    div {
                        style: "width:100%;background:{panel()};border-top:1px solid {border()};\
                                border-radius:20px 20px 0 0;padding:18px 14px \
                                calc(env(safe-area-inset-bottom) + 16px);max-height:60vh;overflow-y:auto;",
                        div { style: "font-size:14px;font-weight:600;margin-bottom:10px;", "选择模型" }
                        for (i, m) in models().iter().enumerate() {
                            button {
                                key: "m{i}",
                                r#type: "button",
                                style: "display:block;width:100%;text-align:left;padding:12px;border:0;\
                                        border-radius:8px;background:transparent;color:{text()};\
                                        font-size:13px;cursor:pointer;",
                                onclick: {
                                    let m = m.clone();
                                    move |_| {
                                        let mut p = prefs();
                                        p.model = m.clone();
                                        store::save(&p);
                                        prefs.set(p);
                                        if let Some(s) = session() {
                                            session.set(Some(Session { model: m.clone(), ..s }));
                                        }
                                        show_models.set(false);
                                    }
                                },
                                "{m}"
                            }
                        }
                        if models().is_empty() {
                            div { style: "color:{muted()};font-size:12px;padding:8px 2px;", "暂无可用模型" }
                        }
                    }
                }
            }
        }
    }
}

// —— POSITION UI：截图与示例仓位入口 ——
#[component]
fn PositionScreen(
    mut session: Signal<Option<Session>>,
    mut route: Signal<Route>,
    state: ChatState,
) -> Element {
    let Some(sess) = session() else {
        route.set(Route::Login);
        return rsx! {};
    };
    let atts = (state.attachments)();
    let ui = use_context::<UiState>();
    let dark = !(ui.theme)();
    rsx! {
        div {
            style: "height:100vh;background:{bg()};color:{text()};display:flex;flex-direction:column;\
                    padding-top:env(safe-area-inset-top);overflow:hidden;box-sizing:border-box;",
            style { dangerous_inner_html: global_css() }
            TopBar { title: "", dark, route, state, session }
            main {
                style: "flex:1;min-height:0;overflow-y:auto;padding:20px 22px 18px;box-sizing:border-box;",
                button {
                    r#type: "button",
                    style: "border:0;background:transparent;color:{muted()};font-size:12px;\
                            padding:0 0 20px;cursor:pointer;",
                    onclick: move |_| route.set(Route::Home),
                    "‹ AI"
                }
                div { style: "font-size:28px;line-height:38px;font-weight:600;letter-spacing:-0.8px;",
                    "看懂你的每一笔仓位。"
                }
                div { style: "font-size:13px;color:{muted()};margin:8px 0 30px;", "截图 · 识别 · 逐层诊断" }

                if atts.is_empty() {
                    button {
                        r#type: "button",
                        style: "width:100%;min-height:196px;border:1px dashed {muted()};border-radius:18px;\
                                background:{panel()};color:{text()};display:flex;flex-direction:column;\
                                align-items:center;justify-content:center;gap:12px;cursor:pointer;",
                        onclick: move |_| pick_and_attach(
                            file_picker_js("image/*", None),
                            state.attachments,
                            state.error,
                        ),
                        span { style: "font-size:32px;font-weight:300;", "＋" }
                        span { style: "font-size:15px;font-weight:600;", "上传仓位截图" }
                        span { style: "font-size:11px;color:{muted()};", "由 AI 识别，发送前可继续补充说明" }
                    }
                } else {
                    div {
                        style: "border:1px solid {border()};border-radius:18px;background:{panel()};\
                                padding:16px;",
                        div {
                            style: "display:flex;gap:10px;overflow-x:auto;margin-bottom:14px;",
                            for (idx, a) in atts.iter().enumerate() {
                                if let Some(url) = &a.image {
                                    img {
                                        key: "position-{idx}",
                                        src: "{url}",
                                        style: "width:130px;height:130px;object-fit:cover;border-radius:12px;",
                                        alt: "{a.name}",
                                    }
                                }
                            }
                        }
                        button {
                            r#type: "button",
                            disabled: (state.sending)(),
                            style: "width:100%;height:45px;border:0;border-radius:12px;background:{accent_bg()};\
                                    color:{accent_fg()};font-size:14px;font-weight:600;cursor:pointer;",
                            onclick: {
                                let sess = sess.clone();
                                move |_| {
                                    state.draft.set("请识别并诊断这张仓位截图。先列出识别字段和不确定项，等我确认后再分析风险；不要编造缺失数据。".to_string());
                                    send_chat(sess.clone(), state);
                                    route.set(Route::Chat);
                                }
                            },
                            "开始 AI 仓位诊断"
                        }
                        button {
                            r#type: "button",
                            style: "width:100%;border:0;background:transparent;color:{muted()};\
                                    font-size:12px;padding:12px 0 0;cursor:pointer;",
                            onclick: move |_| state.attachments.set(Vec::new()),
                            "重新选择"
                        }
                    }
                }

                button {
                    r#type: "button",
                    disabled: (state.sending)(),
                    style: "width:100%;height:45px;margin-top:12px;border:1px solid {border()};\
                            border-radius:12px;background:transparent;color:{text()};font-size:14px;cursor:pointer;",
                    onclick: {
                        let sess = sess.clone();
                        move |_| {
                            state.draft.set("请用以下模拟仓位演示诊断流程：BTCUSDT 多仓 10×，开仓价 90,000，标记价 87,000，强平价 81,000，数量 0.1 BTC，逐仓。先展示需要确认的信息，再解释强平距离与主要风险。所有数字均为模拟。".to_string());
                            send_chat(sess.clone(), state);
                            route.set(Route::Chat);
                        }
                    },
                    "体验示例仓位"
                }
                div { style: "font-size:11px;color:{muted()};text-align:center;margin-top:16px;",
                    "请先遮挡 UID、账号等信息 · 模拟仓位须由用户确认"
                }
                if !(state.error)().is_empty() {
                    div { style: "color:{DOWN};font-size:12px;line-height:18px;margin-top:12px;", "{state.error}" }
                }
            }
            BottomNav { route, state, dark }
        }
    }
}

/// 千分位数字格式化（原生端不引入格式化库，手写分组）。
fn fmt_number(value: f64, digits: usize) -> String {
    if !value.is_finite() {
        return "—".to_string();
    }
    let fixed = format!("{value:.digits$}");
    let (int_part, frac) = match fixed.split_once('.') {
        Some((i, f)) => (i.to_string(), Some(f.to_string())),
        None => (fixed, None),
    };
    let negative = int_part.starts_with('-');
    let digits_only = int_part.trim_start_matches('-');
    let mut grouped = String::new();
    for (i, ch) in digits_only.chars().enumerate() {
        if i > 0 && (digits_only.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    out.push_str(&grouped);
    if let Some(f) = frac {
        out.push('.');
        out.push_str(&f);
    }
    out
}

/// 行情价格：DXY 用 4 位小数，其余 2 位；美元资产带 $。
fn fmt_market_price(asset: &api::MarketAsset) -> String {
    let digits = if asset.symbol == "DXY" && asset.price < 200.0 {
        4
    } else {
        2
    };
    let body = fmt_number(asset.price, digits);
    if asset.symbol == "DXY" {
        body
    } else {
        format!("${body}")
    }
}

/// 涨跌幅：带正负号，保留 2 位。
fn fmt_market_pct(value: f64) -> String {
    if !value.is_finite() {
        return "—".to_string();
    }
    if value > 0.0 {
        format!("+{value:.2}%")
    } else if value < 0.0 {
        format!("-{:.2}%", value.abs())
    } else {
        "0.00%".to_string()
    }
}

/// 涨跌颜色：涨绿、跌红、平盘次要色。
fn market_color(value: f64) -> &'static str {
    if value > 0.0 {
        UP
    } else if value < 0.0 {
        DOWN
    } else {
        muted()
    }
}

/// 更新时间只取 ISO 字符串里的 HH:MM（UTC），避免引入时区库。
fn fmt_market_time(iso: &str) -> String {
    iso.get(11..16)
        .map(|t| format!("{t} UTC"))
        .unwrap_or_default()
}

/// 代码模式：把代码片段连同指令发给 AI，结果进入对话页。
fn ask_code(
    sess: Session,
    mut state: ChatState,
    mut route: Signal<Route>,
    mut hint: Signal<String>,
    code: String,
    lang: String,
    instruction: &str,
) {
    let body = code.trim().to_string();
    if body.is_empty() {
        hint.set("先粘贴或输入代码，再交给 AI 分析".to_string());
        return;
    }
    hint.set(String::new());
    state
        .draft
        .set(format!("请{}（语言：{}）：\n```\n{}\n```", instruction, lang, body));
    send_chat(sess, state);
    route.set(Route::Chat);
}

// —— 代码模式：粘贴代码 → AI 解释 / 排错 / 优化 ——
#[component]
fn CodeScreen(mut session: Signal<Option<Session>>, mut route: Signal<Route>, state: ChatState) -> Element {
    let Some(sess) = session() else {
        route.set(Route::Login);
        return rsx! {};
    };
    let ui = use_context::<UiState>();
    let dark = !(ui.theme)();
    let mut code = use_signal(String::new);
    let mut lang = use_signal(|| "自动".to_string());
    let mut hint = use_signal(String::new);
    let langs = ["自动", "JavaScript", "TypeScript", "Python", "Rust", "Go"];
    let s1 = sess.clone();
    let s2 = sess.clone();
    let s3 = sess.clone();
    let s4 = sess.clone();
    rsx! {
        div {
            style: "height:100vh;background:{bg()};color:{text()};display:flex;flex-direction:column;\
                    padding-top:env(safe-area-inset-top);box-sizing:border-box;overflow:hidden;",
            style { dangerous_inner_html: global_css() }
            TopBar { title: "代码模式".to_string(), dark, route, state, session }
            div {
                style: "flex:1;min-height:0;overflow-y:auto;padding:16px 18px 10px;box-sizing:border-box;",
                div { style: "font-size:23px;font-weight:600;letter-spacing:-0.4px;", "代码模式" }
                div {
                    style: "font-size:12px;line-height:18px;color:{muted()};margin:4px 0 14px;",
                    "粘贴代码，让 AI 解释、排错或优化；分析结果会进入对话页。"
                }
                div {
                    style: "display:flex;gap:6px;overflow-x:auto;padding-bottom:12px;",
                    for l in langs {
                        button {
                            key: "{l}",
                            r#type: "button",
                            style: if lang() == l {
                                format!(
                                    "flex-shrink:0;border:0;border-radius:999px;padding:6px 12px;\
                                     font-size:12px;cursor:pointer;background:{};color:{};",
                                    if light() { INK } else { PAPER },
                                    if light() { PAPER } else { INK },
                                )
                            } else {
                                format!(
                                    "flex-shrink:0;border:1px solid {};border-radius:999px;\
                                     padding:6px 12px;font-size:12px;cursor:pointer;\
                                     background:transparent;color:{};",
                                    border(),
                                    muted(),
                                )
                            },
                            onclick: move |_| lang.set(l.to_string()),
                            "{l}"
                        }
                    }
                }
                textarea {
                    placeholder: "在此粘贴或输入代码…",
                    value: code(),
                    style: "display:block;width:100%;box-sizing:border-box;min-height:220px;\
                            resize:vertical;border:1px solid {border()};border-radius:16px;\
                            background:{panel()};color:{text()};padding:14px;font-size:13px;\
                            line-height:20px;font-family:ui-monospace,SFMono-Regular,Menlo,monospace;\
                            outline:none;",
                    oninput: move |e| code.set(e.value()),
                }
                div {
                    style: "min-height:16px;font-size:11px;color:{DOWN};margin:8px 2px 0;",
                    "{hint}"
                }
                div {
                    style: "display:grid;grid-template-columns:1fr 1fr;gap:8px;margin-top:4px;",
                    button {
                        r#type: "button",
                        style: "padding:12px 10px;border:1px solid {border()};border-radius:12px;\
                                background:{pill()};color:{text()};font-size:13px;cursor:pointer;",
                        onclick: move |_| ask_code(s1.clone(), state, route, hint, (code)(), (lang)(), "解释这段代码"),
                        "解释代码"
                    }
                    button {
                        r#type: "button",
                        style: "padding:12px 10px;border:1px solid {border()};border-radius:12px;\
                                background:{pill()};color:{text()};font-size:13px;cursor:pointer;",
                        onclick: move |_| ask_code(s2.clone(), state, route, hint, (code)(), (lang)(), "找出这段代码的潜在问题"),
                        "找潜在问题"
                    }
                    button {
                        r#type: "button",
                        style: "padding:12px 10px;border:1px solid {border()};border-radius:12px;\
                                background:{pill()};color:{text()};font-size:13px;cursor:pointer;",
                        onclick: move |_| ask_code(s3.clone(), state, route, hint, (code)(), (lang)(), "优化这段代码的性能与可读性"),
                        "优化代码"
                    }
                    button {
                        r#type: "button",
                        style: "padding:12px 10px;border:1px solid {border()};border-radius:12px;\
                                background:{pill()};color:{text()};font-size:13px;cursor:pointer;",
                        onclick: move |_| ask_code(s4.clone(), state, route, hint, (code)(), (lang)(), "为这段代码补充单元测试"),
                        "补充测试"
                    }
                }
                div {
                    style: "font-size:11px;line-height:18px;color:{muted()};margin-top:14px;",
                    "当前版本会把代码片段作为上下文发给 AI；本地运行、文件读写与仓库索引尚未开放。"
                }
            }
            BottomNav { route, state, dark }
        }
    }
}

// —— UI/02：市场、资产详情与示例研究 ——
#[component]
fn MarketScreen(
    mut session: Signal<Option<Session>>,
    mut route: Signal<Route>,
    state: ChatState,
) -> Element {
    let Some(sess) = session() else {
        route.set(Route::Login);
        return rsx! {};
    };
    let mut filter = use_signal(|| "全部".to_string());
    let mut selected = use_signal(|| Option::<String>::None);
    let mut show_research = use_signal(|| false);
    // reload 自增即触发重新请求，与网页端 /api/market 同源。
    let mut reload = use_signal(|| 0u32);
    let market = use_resource(move || async move {
        reload();
        api::load_market().await
    });
    let result = market();
    let snapshot = result.as_ref().and_then(|r| r.as_ref().ok()).cloned();
    let load_error = result.as_ref().and_then(|r| r.as_ref().err()).cloned();
    let loading = result.is_none();
    let selected_asset = selected().as_ref().and_then(|symbol| {
        snapshot
            .as_ref()
            .and_then(|s| s.assets.iter().find(|a| &a.symbol == symbol).cloned())
    });
    let visible: Vec<api::MarketAsset> = snapshot
        .as_ref()
        .map(|s| {
            s.assets
                .iter()
                .filter(|a| filter() == "全部" || a.category == filter())
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let meta_line = snapshot
        .as_ref()
        .map(|s| {
            format!(
                "更新于 {} · {} · 来源：{}",
                fmt_market_time(&s.updated_at),
                if s.delayed {
                    "延迟行情"
                } else {
                    "实时行情"
                },
                s.source
            )
        })
        .unwrap_or_default();
    let ui = use_context::<UiState>();
    let dark = !(ui.theme)();
    rsx! {
        div {
            style: "height:100vh;background:{bg()};color:{text()};display:flex;flex-direction:column;\
                    overflow:hidden;box-sizing:border-box;",
            style { dangerous_inner_html: global_css() }
            TopBar { title: "", dark, route, state, session }
            main {
                style: "flex:1;min-height:0;overflow-y:auto;padding:18px 18px 22px;box-sizing:border-box;",
                if let Some(a) = selected_asset {
                    button {
                        r#type: "button",
                        style: "border:0;background:transparent;color:{muted()};font-size:12px;\
                                padding:0 0 24px;cursor:pointer;",
                        onclick: move |_| {
                            selected.set(None);
                            show_research.set(false);
                        },
                        "‹ 全球市场"
                    }
                    div { style: "font-size:22px;font-weight:600;", "{a.symbol}" }
                    div { style: "font-size:12px;color:{muted()};margin-top:4px;",
                        "{a.name} · {a.category} · 延迟行情"
                    }
                    div {
                        style: "font-size:38px;font-weight:600;letter-spacing:-1px;margin-top:20px;\
                                font-variant-numeric:tabular-nums;",
                        "{fmt_market_price(&a)}"
                    }
                    div {
                        style: format!(
                            "font-size:14px;margin-top:3px;color:{};",
                            market_color(a.change_pct),
                        ),
                        "{fmt_market_pct(a.change_pct)}  {fmt_number(a.change, 2)}"
                    }
                    if !meta_line.is_empty() {
                        div { style: "font-size:10px;color:{muted()};margin-top:8px;", "{meta_line}" }
                    }

                    div {
                        style: "margin-top:24px;background:{panel()};border:1px solid {border()};\
                                border-radius:14px;padding:18px 15px;",
                        div { style: "font-size:13px;font-weight:600;", "历史走势暂未接入" }
                        div { style: "font-size:11px;color:{muted()};margin-top:6px;line-height:18px;",
                            "当前展示真实延迟报价；K 线与历史走势数据尚未接入，因此不绘制示意曲线。"
                        }
                    }

                    if !show_research() {
                        button {
                            r#type: "button",
                            style: "width:100%;height:48px;margin-top:22px;border:0;border-radius:13px;\
                                    background:{accent_bg()};color:{accent_fg()};font-size:14px;font-weight:600;cursor:pointer;",
                            onclick: move |_| show_research.set(true),
                            "AI 深度研究"
                        }
                    } else {
                        section {
                            style: "margin-top:24px;border-top:1px solid {border()};padding-top:22px;",
                            div { style: "font-size:20px;font-weight:600;", "{a.symbol} 深度研究" }
                            div { style: "font-size:11px;color:{muted()};margin:5px 0 20px;",
                                "基于当前延迟报价 · 不构成投资建议"
                            }
                            div {
                                style: "background:{panel()};border-radius:13px;padding:15px;margin-bottom:12px;",
                                div { style: "font-size:12px;color:{muted()};margin-bottom:5px;", "当前报价" }
                                div {
                                    style: "font-size:15px;font-weight:600;font-variant-numeric:tabular-nums;",
                                    "{fmt_market_price(&a)}  {fmt_market_pct(a.change_pct)}"
                                }
                                div { style: "font-size:11px;color:{muted()};margin-top:5px;", "{meta_line}" }
                            }
                            for item in ["市场状态与波动率", "资金流向与合约数据", "宏观与关键事件", "失效条件与风险情景"] {
                                div {
                                    key: "{item}",
                                    style: "display:flex;justify-content:space-between;padding:14px 2px;\
                                            border-bottom:1px solid {border()};font-size:13px;",
                                    span { "{item}" }
                                    span { style: "color:{muted()};", "›" }
                                }
                            }
                            button {
                                r#type: "button",
                                disabled: (state.sending)(),
                                style: "width:100%;height:46px;margin-top:18px;border:0;border-radius:12px;\
                                        background:{accent_bg()};color:{accent_fg()};font-size:14px;font-weight:600;cursor:pointer;",
                                onclick: {
                                    let sess = sess.clone();
                                    let symbol = a.symbol.clone();
                                    let price_text = fmt_market_price(&a);
                                    let pct_text = fmt_market_pct(a.change_pct);
                                    let meta = meta_line.clone();
                                    move |_| {
                                        state.draft.set(format!(
                                            "请对 {symbol} 做一份深度研究，覆盖市场状态、波动率、资金流向、宏观事件和失效条件。当前报价 {price_text}（{pct_text}），{meta}；这是延迟行情，请注明数据可能滞后并避免编造未提供的指标。"
                                        ));
                                        send_chat(sess.clone(), state);
                                        route.set(Route::Chat);
                                    }
                                },
                                "继续向 AI-N 提问"
                            }
                        }
                    }
                } else {
                    div { style: "font-size:28px;font-weight:600;letter-spacing:-0.7px;", "全球市场" }
                    div { style: "font-size:13px;color:{muted()};margin-top:5px;", "洞察市场，不止于数据。" }
                    div {
                        style: "display:flex;justify-content:space-between;gap:2px;margin:22px 0 18px;\
                                border-bottom:1px solid {border()};",
                        for item in ["全部", "币圈", "美股", "ETF", "宏观"] {
                            button {
                                key: "{item}",
                                r#type: "button",
                                style: format!(
                                    "border:0;background:transparent;color:{};font-size:12px;font-weight:600;\
                                     padding:8px 7px 10px;cursor:pointer;border-bottom:2px solid {};",
                                    if filter() == item { text() } else { muted() },
                                    if filter() == item { text() } else { "transparent" },
                                ),
                                onclick: move |_| filter.set(item.to_string()),
                                "{item}"
                            }
                        }
                    }
                    if loading {
                        div {
                            style: "padding:22px 0;color:{muted()};font-size:12px;text-align:center;",
                            "行情加载中…"
                        }
                    }
                    if let Some(err) = load_error.clone() {
                        div {
                            style: "background:{panel()};border:1px solid {border()};border-radius:12px;\
                                    padding:14px;margin-bottom:12px;",
                            div { style: "font-size:13px;font-weight:600;color:{DOWN};", "行情暂时不可用" }
                            div { style: "font-size:11px;color:{muted()};margin-top:6px;line-height:17px;", "{err}" }
                            button {
                                r#type: "button",
                                style: "margin-top:10px;border:1px solid {border()};border-radius:9px;\
                                        background:transparent;color:{text()};font-size:12px;\
                                        padding:7px 14px;cursor:pointer;",
                                onclick: move |_| reload += 1,
                                "重试"
                            }
                        }
                    }
                    button {
                        r#type: "button",
                        style: "width:100%;background:{accent_bg()};color:{accent_fg()};border:0;border-radius:14px;\
                                padding:16px;text-align:left;cursor:pointer;",
                        onclick: {
                            let sess = sess.clone();
                            move |_| {
                                if !(state.sending)() {
                                    state.draft.set("请介绍如何从趋势、资金和风险三个维度做今日市场研究。不要假设你能访问实时数据。".to_string());
                                    send_chat(sess.clone(), state);
                                    route.set(Route::Chat);
                                }
                            }
                        },
                        div { style: "display:flex;align-items:center;justify-content:space-between;",
                            span { style: "font-size:14px;font-weight:600;", "AI-N 今日洞察" }
                            span { style: "font-size:19px;", "›" }
                        }
                        div { style: "font-size:11px;color:#A2A2A2;margin-top:5px;", "趋势 · 资金 · 风险" }
                    }
                    div { style: "margin-top:14px;", for a in visible {
                        button {
                            key: "{a.symbol}",
                            r#type: "button",
                            style: "width:100%;display:flex;align-items:center;gap:11px;padding:15px 0;\
                                    border:0;border-bottom:1px solid {border()};background:transparent;\
                                    color:{text()};text-align:left;cursor:pointer;",
                            onclick: move |_| {
                                selected.set(Some(a.symbol.to_string()));
                                show_research.set(false);
                            },
                            div {
                                style: "width:36px;height:36px;border-radius:50%;background:{panel()};\
                                        display:flex;align-items:center;justify-content:center;\
                                        font-size:13px;font-weight:600;flex-shrink:0;",
                                "{a.symbol.chars().next().unwrap_or('A')}"
                            }
                            div {
                                style: "flex:1;min-width:0;",
                                div { style: "font-size:14px;font-weight:600;", "{a.symbol}" }
                                div { style: "font-size:10px;color:{muted()};margin-top:2px;", "{a.name}" }
                            }
                            div {
                                style: "text-align:right;",
                                div {
                                    style: "font-size:14px;font-weight:600;font-variant-numeric:tabular-nums;",
                                    "{fmt_market_price(&a)}"
                                }
                                div {
                                    style: format!("font-size:11px;margin-top:3px;color:{};", market_color(a.change_pct)),
                                    "{fmt_market_pct(a.change_pct)}"
                                }
                            }
                        }
                    } }
                    div {
                        style: "display:flex;align-items:center;justify-content:space-between;\
                                margin-top:14px;gap:10px;",
                        div { style: "font-size:10px;color:{muted()};line-height:15px;",
                            if meta_line.is_empty() {
                                "公开行情源 · 不构成投资建议"
                            } else {
                                "{meta_line} · 不构成投资建议"
                            }
                        }
                        button {
                            r#type: "button",
                            disabled: loading,
                            style: "flex-shrink:0;border:1px solid {border()};border-radius:9px;\
                                    background:transparent;color:{text()};font-size:11px;\
                                    padding:6px 12px;cursor:pointer;",
                            onclick: move |_| reload += 1,
                            "刷新"
                        }
                    }
                }
            }
            BottomNav { route, state, dark }
        }
    }
}

/// 历史对话的相对时间：刚刚 / 分钟 / 小时 / 天。
fn relative_time(ts: i64) -> String {
    let diff = (now_secs() - ts).max(0);
    if diff < 60 {
        "刚刚".to_string()
    } else if diff < 3600 {
        format!("{}m", diff / 60)
    } else if diff < 86400 {
        format!("{}h", diff / 3600)
    } else {
        format!("{}d", diff / 86400)
    }
}

/// 私密对话 PIN 弹层：首次设置 4 位数字，之后每次进入都要校验。
#[component]
fn PinSheet(
    mut prefs: Signal<Prefs>,
    state: ChatState,
    route: Signal<Route>,
    mut ui: UiState,
) -> Element {
    let existing = (ui.pin)();
    let first_time = existing.is_empty();
    let mut buf = use_signal(String::new);
    let mut error = use_signal(String::new);
    // 打开弹层即对焦隐藏输入框，直接敲数字就能输入。
    use_hook(|| {
        let _ = document::eval(
            "setTimeout(function(){var el=document.getElementById('pin-input');\
             if(el){el.focus();}},60);",
        );
    });
    let title = if first_time {
        "设置私密对话 PIN 码"
    } else {
        "输入 PIN 码"
    };
    let hint = if first_time {
        "首次进入需要设置 4 位数字，仅保存在本机"
    } else {
        "输入 4 位数字解锁私密对话"
    };
    rsx! {
        div {
            style: "position:fixed;inset:0;background:rgba(0,0,0,0.55);z-index:95;\
                    display:flex;align-items:center;justify-content:center;padding:24px;",
            onclick: move |_| ui.pin_open.set(false),
            div {
                style: "width:100%;max-width:330px;box-sizing:border-box;background:{bg()};\
                        color:{text()};border:1px solid {border()};border-radius:22px;\
                        padding:22px 20px 16px;text-align:center;",
                onclick: move |e| e.stop_propagation(),
                div { style: "font-size:18px;font-weight:600;margin-bottom:6px;", "{title}" }
                div {
                    style: "font-size:12px;color:{muted()};line-height:1.6;margin-bottom:16px;",
                    "{hint}"
                }
                div {
                    style: "position:relative;width:max-content;margin:0 auto;display:flex;gap:10px;",
                    for i in 0..4usize {
                        div {
                            key: "pin-box-{i}",
                            style: if i == buf().chars().count() {
                                format!(
                                    "width:52px;height:56px;box-sizing:border-box;border:1px solid {};\
                                     border-radius:14px;background:{};display:flex;align-items:center;\
                                     justify-content:center;",
                                    text(),
                                    pill(),
                                )
                            } else {
                                format!(
                                    "width:52px;height:56px;box-sizing:border-box;border:1px solid {};\
                                     border-radius:14px;background:{};display:flex;align-items:center;\
                                     justify-content:center;",
                                    border(),
                                    pill(),
                                )
                            },
                            if i < buf().chars().count() {
                                div {
                                    style: "width:10px;height:10px;border-radius:50%;background:{text()};",
                                }
                            }
                        }
                    }
                    input {
                        id: "pin-input",
                        r#type: "text",
                        inputmode: "numeric",
                        autocomplete: "off",
                        autofocus: true,
                        maxlength: 4,
                        value: "{buf}",
                        style: "position:absolute;inset:0;width:100%;height:100%;\
                                box-sizing:border-box;padding:0;opacity:0;border:0;\
                                background:transparent;font-size:16px;color:transparent;\
                                caret-color:transparent;outline:none;",
                        oninput: move |e| {
                            let v: String = e
                                .value()
                                .chars()
                                .filter(|c| c.is_ascii_digit())
                                .take(4)
                                .collect();
                            buf.set(v.clone());
                            if v.chars().count() < 4 {
                                error.set(String::new());
                                return;
                            }
                            if first_time {
                                ui.pin.set(v.clone());
                                let mut p = prefs();
                                p.pin = v;
                                prefs.set(p.clone());
                                store::save(&p);
                                ui.drawer_open.set(false);
                                ui.pin_open.set(false);
                                begin_private(state, route);
                            } else if v == existing {
                                ui.drawer_open.set(false);
                                ui.pin_open.set(false);
                                begin_private(state, route);
                            } else {
                                error.set("PIN 码不正确，请重试".to_string());
                                buf.set(String::new());
                            }
                        },
                    }
                }
                div {
                    style: "min-height:18px;font-size:11px;color:{DOWN};margin-top:8px;",
                    "{error}"
                }
                button {
                    r#type: "button",
                    style: "width:100%;height:44px;border:0;border-radius:12px;\
                            background:{pill()};color:{text()};font-size:14px;\
                            margin-top:8px;cursor:pointer;",
                    onclick: move |_| ui.pin_open.set(false),
                    "取消"
                }
            }
        }
    }
}

// —— 我的 AI-N：点击左上角按钮从左侧滑出的抽屉（参考图样式） ——
#[component]
fn Drawer(
    mut prefs: Signal<Prefs>,
    mut session: Signal<Option<Session>>,
    mut route: Signal<Route>,
    state: ChatState,
    mut ui: UiState,
) -> Element {
    let _ = session;
    let mut show_member = use_signal(|| false);
    let mut query = use_signal(String::new);
    let conversations = (state.conversations)();
    let total = conversations.len();
    let keyword = query().trim().to_lowercase();
    let filtered: Vec<store::StoredConversation> = conversations
        .iter()
        .filter(|c| keyword.is_empty() || c.title.to_lowercase().contains(&keyword))
        .cloned()
        .collect();
    let closing = (ui.drawer_closing)();
    let panel_anim = if closing {
        "ain-drawer-out .22s cubic-bezier(.4,0,.6,1) forwards"
    } else {
        "ain-drawer-in .24s cubic-bezier(.22,.61,.36,1)"
    };
    // 模式选中态：暗色下白底黑图标，亮色下反转为黑底白图标。
    let private_on = (state.private)() && matches!(route(), Route::Home | Route::Chat);
    let code_on = matches!(route(), Route::Code);
    let chat_on = !private_on && !code_on;
    let seg_on_bg = if light() { INK } else { PAPER };
    let seg_on_fg = if light() { PAPER } else { INK };
    let seg_btn = |on: bool| {
        format!(
            "width:34px;height:34px;border:0;border-radius:50%;display:flex;align-items:center;\
             justify-content:center;padding:0;cursor:pointer;background:{};color:{};",
            if on { seg_on_bg } else { "transparent" },
            if on { seg_on_fg } else { muted() }
        )
    };
    let private_btn_style = seg_btn(private_on);
    let chat_btn_style = seg_btn(chat_on);
    let code_btn_style = seg_btn(code_on);
    rsx! {
        // 主页已被推到右侧，这里只做点击关闭，不再压暗。
        div {
            style: "position:fixed;inset:0;background:transparent;z-index:70;",
            onclick: move |_| close_drawer(ui),
        }
        aside {
            style: "position:fixed;top:0;bottom:0;left:0;width:min(76vw,330px);z-index:71;\
                    display:flex;flex-direction:column;background:{bg()};color:{text()};\
                    padding:calc(env(safe-area-inset-top) + 12px) 14px \
                    calc(env(safe-area-inset-bottom) + 10px);box-sizing:border-box;\
                    animation:{panel_anim};",
            // 右侧分隔线：上下留白并做圆角收口，不贴边。
            div {
                style: "position:absolute;top:10px;bottom:10px;right:0;width:1.5px;\
                        background:{border()};border-radius:2px;pointer-events:none;",
            }
            // 顶部：私密 / 对话 / 代码 + 更多 / 收起
            div {
                style: "display:flex;align-items:center;gap:8px;margin-bottom:14px;",
                div {
                    style: "display:flex;align-items:center;gap:2px;padding:4px;border-radius:24px;\
                            background:{pill()};",
                    button {
                        r#type: "button",
                        title: "私密对话",
                        style: private_btn_style,
                        onclick: move |_| open_pin(ui),
                        dangerous_inner_html: r#"<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M6.8 9.9 8.3 6.7c.3-.7 1-1.2 1.8-1.2h3.8c.8 0 1.5.5 1.8 1.2l1.5 3.2"/><path d="M3 10.8h18"/><circle cx="7.6" cy="16" r="2.4"/><circle cx="16.4" cy="16" r="2.4"/><path d="M10 16h4"/></svg>"#,
                    }
                    button {
                        r#type: "button",
                        title: "对话",
                        style: chat_btn_style,
                        onclick: move |_| {
                            // 私密 → 普通：私密记录已落盘，切回时开一段新的普通对话；其余情况保留当前对话。
                            if (state.private)() {
                                new_conversation(state, route);
                            }
                            route.set(Route::Chat);
                            close_drawer(ui);
                        },
                        dangerous_inner_html: r#"<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><path d="M4 6a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H9l-5 4z"/></svg>"#,
                    }
                    button {
                        r#type: "button",
                        title: "代码",
                        style: code_btn_style,
                        onclick: move |_| {
                            route.set(Route::Code);
                            close_drawer(ui);
                        },
                        dangerous_inner_html: r#"<svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="m9 7-5 5 5 5M15 7l5 5-5 5"/></svg>"#,
                    }
                }
                div { style: "flex:1;" }
                button {
                    r#type: "button",
                    title: "会员与更多",
                    style: "width:38px;height:38px;border:0;border-radius:50%;background:{pill()};\
                            color:{text()};display:flex;align-items:center;justify-content:center;\
                            padding:0;cursor:pointer;font-size:16px;letter-spacing:1px;",
                    onclick: move |_| show_member.set(true),
                    "···"
                }
                button {
                    r#type: "button",
                    title: "收起侧栏",
                    style: "width:38px;height:38px;border:0;border-radius:50%;background:{pill()};\
                            color:{text()};display:flex;align-items:center;justify-content:center;\
                            padding:0;cursor:pointer;",
                    onclick: move |_| close_drawer(ui),
                    dangerous_inner_html: r#"<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m8 9 4-4 4 4M8 15l4 4 4-4"/></svg>"#,
                }
            }
            button {
                r#type: "button",
                disabled: (state.sending)(),
                style: "width:100%;height:48px;display:flex;align-items:center;gap:10px;\
                        padding:0 14px;border:0;border-radius:14px;background:{pill()};\
                        color:{text()};font-size:15px;cursor:pointer;",
                onclick: move |_| {
                    new_conversation(state, route);
                    close_drawer(ui);
                },
                dangerous_inner_html: r#"<svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg>"#,
                "新建对话"
            }
            div {
                style: "font-size:11px;color:{muted()};margin:18px 2px 4px;", "最近对话"
            }
            div {
                style: "flex:1;min-height:0;overflow-y:auto;margin:0 -4px;padding:0 4px;",
                if filtered.is_empty() {
                    div {
                        style: "padding:20px 2px;color:{muted()};font-size:12px;line-height:20px;",
                        if total == 0 {
                            "还没有历史对话。从首页提问后会自动保存在这里。"
                        } else {
                            "没有匹配的对话"
                        }
                    }
                }
                for conversation in filtered {
                    button {
                        key: "{conversation.id}",
                        r#type: "button",
                        disabled: (state.sending)(),
                        style: "width:100%;display:flex;align-items:center;justify-content:space-between;\
                                gap:10px;border:0;border-radius:10px;background:transparent;\
                                color:{text()};text-align:left;padding:15px 6px;cursor:pointer;",
                        onclick: move |_| {
                            restore_conversation(conversation.id.clone(), state, route);
                            close_drawer(ui);
                        },
                        span {
                            style: "font-size:15px;overflow:hidden;text-overflow:ellipsis;\
                                    white-space:nowrap;",
                            "{conversation.title}"
                        }
                        span {
                            style: "flex-shrink:0;font-size:12px;color:{muted()};",
                            "{relative_time(conversation.updated_at)}"
                        }
                    }
                }
            }
            // 底部区域上方的分割线（圆角收口）。
            div {
                style: "height:1px;flex-shrink:0;background:{border()};border-radius:1px;\
                        margin:4px 2px 12px;",
            }
            // 底部：主题 / 搜索 / 新建
            div {
                style: "display:flex;align-items:center;gap:8px;",
                button {
                    r#type: "button",
                    title: "设置",
                    style: "flex-shrink:0;width:44px;height:44px;border:0;border-radius:50%;\
                            background:{pill()};color:{text()};display:flex;align-items:center;\
                            justify-content:center;padding:0;cursor:pointer;",
                    onclick: move |_| ui.settings_open.set(true),
                    dangerous_inner_html: r#"<svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3.1"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1.08-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 8.9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.14.63.7 1.09 1.36 1.09H21a2 2 0 1 1 0 4h-.09c-.66 0-1.22.46-1.36 1.09Z"/></svg>"#,
                }
                div {
                    style: "flex:1;min-width:0;height:44px;display:flex;align-items:center;gap:7px;\
                            padding:0 12px;border-radius:22px;background:{pill()};color:{muted()};",
                    span {
                        style: "display:flex;align-items:center;",
                        dangerous_inner_html: r#"<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="11" cy="11" r="6.5"/><path d="m16 16 4 4"/></svg>"#,
                    }
                    input {
                        r#type: "text",
                        placeholder: "搜索对话",
                        value: query(),
                        style: "flex:1;min-width:0;border:0;background:transparent;color:{text()};\
                                font-size:13px;outline:none;padding:0;",
                        oninput: move |e| query.set(e.value()),
                    }
                    span {
                        style: "display:flex;align-items:center;",
                        dangerous_inner_html: r#"<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><path d="M4 7h16M7 12h10M10 17h4"/></svg>"#,
                    }
                }
                button {
                    r#type: "button",
                    title: "新建对话",
                    style: "flex-shrink:0;width:44px;height:44px;border:0;border-radius:50%;\
                            background:{BRAND_BLUE};color:#ffffff;display:flex;align-items:center;\
                            justify-content:center;padding:0;cursor:pointer;",
                    onclick: move |_| {
                        new_conversation(state, route);
                        close_drawer(ui);
                    },
                    dangerous_inner_html: r#"<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M14 4H6a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-8"/><path d="M18.5 2.5a2.1 2.1 0 0 1 3 3L12 15l-4 1 1-4z"/></svg>"#,
                }
            }
            button {
                r#type: "button",
                disabled: (state.sending)(),
                style: "border:0;background:transparent;color:{muted()};font-size:11px;\
                        padding:12px 0 2px;cursor:pointer;",
                onclick: move |_| {
                    if (state.sending)() {
                        return;
                    }
                    persist_conversation(state);
                    let mut p = prefs();
                    store::clear_token(&mut p);
                    prefs.set(p);
                    session.set(None);
                    // 换账号后邀请链接会变，清掉缓存避免分享到上一个人的链接。
                    ui.invite_code.set(String::new());
                    ui.invite_link.set(String::new());
                    close_drawer(ui);
                    route.set(Route::Login);
                },
                "退出登录"
            }
        }

        if show_member() {
            div {
                style: "position:fixed;inset:0;background:rgba(0,0,0,0.62);z-index:80;\
                        display:flex;align-items:flex-end;",
                onclick: move |_| show_member.set(false),
                div {
                    style: "width:100%;background:{pill()};color:{text()};border-top:1px solid {border()};\
                            border-radius:20px 20px 0 0;padding:24px 20px \
                            calc(env(safe-area-inset-bottom) + 22px);box-sizing:border-box;",
                    div { style: "font-size:23px;font-weight:600;", "AI-N Pro" }
                    div { style: "font-size:13px;color:{muted()};margin-top:5px;", "专业研究，持续洞察。" }
                    div { style: "font-size:28px;font-weight:600;margin:20px 0;", "$19.99 / 月" }
                    for item in ["个性化金融简报", "深度研究与风险监测", "历史仓位比较与复盘", "更高模型使用额度"] {
                        div { key: "{item}", style: "font-size:13px;line-height:28px;", "✓  {item}" }
                    }
                    div { style: "font-size:10px;color:{muted()};margin:15px 0;", "会员界面预览 · 尚未开放真实订阅" }
                    button {
                        r#type: "button",
                        style: "width:100%;height:44px;border:0;border-radius:12px;\
                                background:{BRAND_BLUE};color:#ffffff;font-size:14px;\
                                font-weight:600;cursor:pointer;",
                        onclick: move |_| show_member.set(false),
                        "知道了"
                    }
                }
            }
        }
    }
}

// —— 设置：主题切换与邀请好友入口（Drawer 底部齿轮打开） ——

#[component]
fn SettingsSheet(mut ui: UiState) -> Element {
    let theme_now = if (ui.theme)() { "浅色" } else { "深色" };
    rsx! {
        div {
            style: "position:fixed;inset:0;background:rgba(0,0,0,0.55);z-index:95;\
                    display:flex;align-items:flex-end;",
            onclick: move |_| ui.settings_open.set(false),
            div {
                style: "width:100%;box-sizing:border-box;background:{bg()};color:{text()};\
                        border-top:1px solid {border()};border-radius:22px 22px 0 0;\
                        padding:10px 20px calc(env(safe-area-inset-bottom) + 20px);",
                onclick: move |e| e.stop_propagation(),
                div {
                    style: "width:38px;height:4px;border-radius:2px;background:{muted()};\
                            opacity:0.35;margin:2px auto 18px;",
                }
                div {
                    style: "font-size:23px;font-weight:600;letter-spacing:-0.3px;margin-bottom:16px;",
                    "设置"
                }
                button {
                    r#type: "button",
                    title: "切换主题",
                    style: "width:100%;display:flex;align-items:center;gap:12px;padding:15px 14px;\
                            margin-bottom:10px;border:0;border-radius:14px;background:{pill()};\
                            color:{text()};font-size:15px;text-align:left;cursor:pointer;",
                    onclick: move |_| {
                        let next = !(ui.theme)();
                        set_light(next);
                        ui.theme.set(next);
                    },
                    dangerous_inner_html: r#"<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round"><circle cx="12" cy="12" r="3.2"/><path d="M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3M5.2 5.2l2.1 2.1M16.7 16.7l2.1 2.1M18.8 5.2l-2.1 2.1M7.3 16.7l-2.1 2.1"/></svg>"#,
                    span { style: "flex:1;", "切换主题" }
                    span { style: "font-size:12px;color:{muted()};", "当前{theme_now}" }
                }
                button {
                    r#type: "button",
                    title: "邀请好友",
                    style: "width:100%;display:flex;align-items:center;gap:12px;padding:15px 14px;\
                            border:0;border-radius:14px;background:{pill()};color:{text()};\
                            font-size:15px;text-align:left;cursor:pointer;",
                    onclick: move |_| {
                        ui.settings_open.set(false);
                        ui.invite_open.set(true);
                    },
                    dangerous_inner_html: r#"<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="8.5" width="18" height="11.5" rx="2.2"/><path d="M3 13h18"/><path d="M12 8.5V20"/><path d="M12 8.5C10.4 8.5 7.5 8.2 7.5 6.1 7.5 4.4 8.8 3.5 10.2 3.5c2 0 1.8 3 1.8 5 0-2-.2-5 1.8-5 1.4 0 2.7.9 2.7 2.6 0 2.1-2.9 2.4-4.5 2.4Z"/></svg>"#,
                    span { style: "flex:1;", "邀请好友" }
                    span { style: "font-size:12px;color:{muted()};", "返利 20%" }
                }
            }
        }
    }
}

// —— 邀请好友：常规分享 + 邀请返利（Drawer 入口，与顶部分享按钮共用邀请码缓存） ——
#[component]
fn InviteSheet(mut ui: UiState, session: Signal<Option<Session>>) -> Element {
    let mut info = use_signal(|| Option::<api::InviteInfo>::None);
    let loading = use_signal(|| true);
    let error = use_signal(String::new);
    let mut code_input = use_signal(String::new);
    let mut binding = use_signal(|| false);
    let mut notice = use_signal(String::new);
    let mut notice_ok = use_signal(|| false);
    let mut toast = use_signal(String::new);
    // 弹层是条件挂载的，每次打开都会执行一次 → 打开即拉数据。
    use_hook(move || load_invite(session, ui, info, loading, error));

    let data = info();
    let subtitle = match &data {
        Some(v) => format!("好友充值，你返 {:.0}%", (v.rate * 100.0).round()),
        None => "好友充值，你返 20%".to_string(),
    };
    let (code_text, invited_text, total_text, pending_text) = match &data {
        Some(v) => (
            v.code.clone(),
            format!("{} 人", v.invited),
            format!("¥{}", yuan(v.total_amount_cents)),
            format!("¥{}", yuan(v.pending_amount_cents)),
        ),
        None => (
            String::new(),
            "-".to_string(),
            "¥0.00".to_string(),
            "¥0.00".to_string(),
        ),
    };
    let share_code = code_text.clone();
    let share_link = data.as_ref().map(|v| v.link.clone()).unwrap_or_default();
    let notice_color = if notice_ok() { UP } else { danger() };
    let bind_opacity = if binding() { "0.55" } else { "1" };
    let solid_btn = format!(
        "flex:1;display:flex;align-items:center;justify-content:center;padding:11px 12px;\
         border:0;border-radius:10px;background:{bgc};color:{fgc};font-size:14px;\
         font-weight:500;cursor:pointer;",
        bgc = accent_bg(),
        fgc = accent_fg(),
    );
    let line_btn = format!(
        "flex:1;display:flex;align-items:center;justify-content:center;padding:11px 12px;\
         border:1px solid {border};border-radius:10px;background:transparent;color:{color};\
         font-size:14px;font-weight:500;cursor:pointer;",
        border = border(),
        color = text(),
    );
    rsx! {
        div {
            style: "position:fixed;inset:0;background:rgba(0,0,0,0.55);z-index:95;\
                    display:flex;align-items:flex-end;",
            onclick: move |_| ui.invite_open.set(false),
            div {
                style: "width:100%;max-height:88%;overflow-y:auto;box-sizing:border-box;\
                        background:{bg()};color:{text()};border-top:1px solid {border()};\
                        border-radius:22px 22px 0 0;\
                        padding:10px 20px calc(env(safe-area-inset-bottom) + 20px);",
                onclick: move |e| e.stop_propagation(),
                div {
                    style: "width:38px;height:4px;border-radius:2px;background:{muted()};\
                            opacity:0.35;margin:2px auto 16px;",
                }
                div {
                    style: "display:flex;align-items:flex-start;justify-content:space-between;\
                            gap:10px;",
                    div {
                        div {
                            style: "font-size:23px;font-weight:600;letter-spacing:-0.5px;",
                            "邀请好友"
                        }
                        div {
                            style: "font-size:13px;color:{muted()};margin-top:5px;",
                            "{subtitle}"
                        }
                    }
                    button {
                        r#type: "button",
                        title: "关闭",
                        style: "flex-shrink:0;width:32px;height:32px;border:0;border-radius:50%;\
                                background:{pill()};color:{text()};display:flex;align-items:center;\
                                justify-content:center;padding:0;cursor:pointer;",
                        onclick: move |_| ui.invite_open.set(false),
                        dangerous_inner_html: r#"<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="m6 6 12 12M18 6 6 18"/></svg>"#,
                    }
                }

                if loading() {
                    div {
                        style: "padding:30px 0;text-align:center;font-size:13px;color:{muted()};",
                        "加载中…"
                    }
                } else if !error().is_empty() {
                    div {
                        style: "padding:22px 0 8px;text-align:center;",
                        div { style: "font-size:13px;color:{text()};", "邀请信息加载失败" }
                        div {
                            style: "font-size:11px;color:{muted()};line-height:1.6;margin-top:6px;",
                            "{error}"
                        }
                        button {
                            r#type: "button",
                            style: "margin-top:14px;padding:9px 22px;border:0;border-radius:999px;\
                                    background:{accent_bg()};color:{accent_fg()};font-size:13px;\
                                    font-weight:500;cursor:pointer;",
                            onclick: move |_| load_invite(session, ui, info, loading, error),
                            "重试"
                        }
                    }
                } else if data.is_some() {
                    // 邀请码：等宽 + 字距加宽
                    div {
                        style: "margin-top:20px;padding:16px 14px;border-radius:16px;\
                                background:{pill()};text-align:center;",
                        div {
                            style: "font-family:ui-monospace,SFMono-Regular,Menlo,monospace;\
                                    font-size:26px;font-weight:600;letter-spacing:4px;\
                                    font-variant-numeric:tabular-nums;word-break:break-all;",
                            "{code_text}"
                        }
                        div {
                            style: "font-size:11px;color:{muted()};margin-top:7px;",
                            "我的邀请码"
                        }
                    }
                    div {
                        style: "display:flex;gap:8px;margin-top:12px;",
                        button {
                            r#type: "button",
                            style: "{solid_btn}",
                            onclick: move |_| {
                                let Some(v) = info() else {
                                    return;
                                };
                                spawn(async move {
                                    if copy_clipboard(&v.code).await {
                                        toast.set("邀请码已复制".to_string());
                                    } else {
                                        toast.set("复制失败，请手动复制邀请码".to_string());
                                    }
                                });
                            },
                            "复制邀请码"
                        }
                        button {
                            r#type: "button",
                            style: "{line_btn}",
                            onclick: move |_| {
                                let code = share_code.clone();
                                let link = share_link.clone();
                                spawn(async move {
                                    let status = share_invite(&code, &link).await;
                                    toast.set(match status.as_str() {
                                        "copied" => "邀请链接已复制".to_string(),
                                        "failed" => "分享失败，请稍后重试".to_string(),
                                        _ => String::new(),
                                    });
                                });
                            },
                            "分享邀请链接"
                        }
                    }
                    if !toast().is_empty() {
                        div {
                            style: "text-align:center;font-size:11px;color:{muted()};\
                                    margin-top:9px;",
                            "{toast}"
                        }
                    }

                    // 数据行：已邀请 / 累计返利 / 待结算
                    div {
                        style: "display:flex;margin:18px 0 6px;padding:14px 0;\
                                border-top:1px solid {border()};border-bottom:1px solid {border()};",
                        div {
                            style: "flex:1;text-align:center;",
                            div {
                                style: "font-size:17px;font-weight:600;\
                                        font-variant-numeric:tabular-nums;",
                                "{invited_text}"
                            }
                            div {
                                style: "font-size:11px;color:{muted()};margin-top:4px;",
                                "已邀请"
                            }
                        }
                        div {
                            style: "flex:1;text-align:center;",
                            div {
                                style: "font-size:17px;font-weight:600;\
                                        font-variant-numeric:tabular-nums;",
                                "{total_text}"
                            }
                            div {
                                style: "font-size:11px;color:{muted()};margin-top:4px;",
                                "累计返利"
                            }
                        }
                        div {
                            style: "flex:1;text-align:center;",
                            div {
                                style: "font-size:17px;font-weight:600;\
                                        font-variant-numeric:tabular-nums;",
                                "{pending_text}"
                            }
                            div {
                                style: "font-size:11px;color:{muted()};margin-top:4px;",
                                "待结算"
                            }
                        }
                    }

                    // 被邀请人：填写好友邀请码
                    div {
                        style: "margin-top:16px;",
                        div {
                            style: "font-size:12px;color:{muted()};margin-bottom:8px;",
                            "被邀请？填写好友的邀请码"
                        }
                        div {
                            style: "display:flex;align-items:center;gap:8px;",
                            input {
                                r#type: "text",
                                placeholder: "邀请码",
                                autocomplete: "off",
                                autocapitalize: "characters",
                                value: "{code_input}",
                                style: "{input_style()}flex:1;min-width:0;",
                                oninput: move |e| code_input.set(e.value()),
                            }
                            button {
                                r#type: "button",
                                disabled: binding(),
                                style: "flex-shrink:0;height:42px;padding:0 18px;border:0;\
                                        border-radius:10px;background:{accent_bg()};\
                                        color:{accent_fg()};font-size:14px;font-weight:500;\
                                        cursor:pointer;opacity:{bind_opacity};",
                                onclick: move |_| {
                                    if binding() {
                                        return;
                                    }
                                    let code = code_input().trim().to_string();
                                    if code.is_empty() {
                                        notice_ok.set(false);
                                        notice.set("请输入邀请码".to_string());
                                        return;
                                    }
                                    let Some(sess) = session() else {
                                        notice_ok.set(false);
                                        notice.set("请先登录".to_string());
                                        return;
                                    };
                                    binding.set(true);
                                    notice.set(String::new());
                                    toast.set(String::new());
                                    spawn(async move {
                                        match sess.api().invite_bind(&code).await {
                                            Ok(inviter) => {
                                                notice_ok.set(true);
                                                notice.set(if inviter.is_empty() {
                                                    "已绑定邀请人".to_string()
                                                } else {
                                                    format!("已绑定邀请人：{inviter}")
                                                });
                                                code_input.set(String::new());
                                                if let Ok(v) = sess.api().invite_me().await {
                                                    ui.invite_code.set(v.code.clone());
                                                    ui.invite_link.set(v.link.clone());
                                                    info.set(Some(v));
                                                }
                                            }
                                            Err(e) => {
                                                notice_ok.set(false);
                                                notice.set(e);
                                            }
                                        }
                                        binding.set(false);
                                    });
                                },
                                if binding() { "绑定中…" } else { "绑定" }
                            }
                        }
                        if !notice().is_empty() {
                            div {
                                style: "margin-top:9px;font-size:12px;line-height:1.6;\
                                        color:{notice_color};",
                                "{notice}"
                            }
                        }
                    }
                }
            }
        }
    }
}
