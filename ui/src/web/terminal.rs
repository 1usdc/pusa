//! Web 端集成终端：服务端真 PTY + 浏览器 xterm.js。
//!
//! 与桌面端的区别只在「输入/输出走哪」：这里每个会话对应一条
//! `GET /v1/terminal/ws` WebSocket，服务端在 PTY 里跑交互式 shell；
//! xterm 的渲染、主题、选区等复用 `shell::xterm_bridge`。

use dioxus::prelude::*;
use dioxus_free_icons::icons::ld_icons::{
    LdChevronDown, LdChevronUp, LdPlus, LdSquareTerminal, LdX,
};
use dioxus_free_icons::Icon;
use futures_util::{SinkExt, StreamExt};
use gloo_net::websocket::{futures::WebSocket, Message};

use crate::shell::style::{
    TERMINAL_BODY_XTERM, TERMINAL_ERROR, TERMINAL_MAIN, TERMINAL_PANEL, TERMINAL_RESIZER,
    TERMINAL_SESSION_BTN, TERMINAL_SESSION_CLOSE, TERMINAL_SESSION_RAIL, TERMINAL_TOOLBAR,
    TERMINAL_TOOLBAR_ACTIONS, TERMINAL_TOOLBAR_BTN, TERMINAL_TOOLBAR_TITLE, TERMINAL_XTERM_HOST,
};
use crate::shell::xterm_bridge::{
    install_xterm_bridge_js, xterm_ensure, xterm_fit, xterm_focus, xterm_reset, xterm_write_bytes,
    TermBridgeEvent, XTERM_BRIDGE_VERSION, XTERM_CSS, XTERM_FIT_JS, XTERM_JS, XTERM_UNICODE11_JS,
    XTERM_WEBGL_JS,
};

/// 每个会话的 scrollback 上限（字节），与桌面端一致。
const MAX_SCROLLBACK_BYTES: usize = 400_000;

/// 服务端 WebSocket 地址：`http(s)` → `ws(s)`，令牌走查询参数（浏览器无法加自定义头）。
fn terminal_ws_url() -> String {
    let http_url = super::auth::api_url("/v1/terminal/ws");
    let ws_url = if let Some(rest) = http_url.strip_prefix("https://") {
        format!("wss://{rest}")
    } else if let Some(rest) = http_url.strip_prefix("http://") {
        format!("ws://{rest}")
    } else {
        http_url
    };
    match super::auth::token_get() {
        Some(tok) => format!("{ws_url}?token={}", js_sys::encode_uri_component(&tok).as_string().unwrap_or(tok)),
        None => ws_url,
    }
}

/// 追加原始 PTY 字节；只按字节上限做有界裁剪（对齐行首），ANSI 序列原样保留。
fn append_scrollback(buf: &mut Vec<u8>, chunk: &[u8]) {
    buf.extend_from_slice(chunk);
    if buf.len() <= MAX_SCROLLBACK_BYTES {
        return;
    }
    let drop_to = buf.len() - MAX_SCROLLBACK_BYTES;
    let cut = buf[drop_to..]
        .iter()
        .position(|b| *b == b'\n')
        .map(|rel| drop_to + rel + 1)
        .unwrap_or(drop_to);
    buf.drain(..cut);
}

/// 一条 WebSocket 连接：只保留发送端，读循环在独立任务里。
#[derive(Clone)]
struct WebConn {
    tx: futures_channel::mpsc::UnboundedSender<Message>,
}

impl WebConn {
    fn send_json(&self, value: serde_json::Value) {
        let _ = self.tx.unbounded_send(Message::Text(value.to_string()));
    }
}

/// 单个终端会话的 UI 状态。
#[derive(Clone, Copy)]
struct WebSession {
    id: u64,
    /// 原始 PTY 输出字节（含 ANSI），切会话时回放给 xterm。
    scrollback: Signal<Vec<u8>>,
    err_msg: Signal<Option<String>>,
    conn: Signal<Option<WebConn>>,
}

impl WebSession {
    fn new(id: u64) -> Self {
        Self {
            id,
            scrollback: Signal::new(Vec::new()),
            err_msg: Signal::new(None::<String>),
            conn: Signal::new(None::<WebConn>),
        }
    }

    /// 建立到服务端 PTY 的 WebSocket；尺寸用 xterm 量到的真实值。
    fn connect(&self, active_id: Signal<Option<u64>>, rows: u16, cols: u16) {
        // `WebSocket::open` 是同步的：成功时立刻写入 conn，避免重复连接；
        // 失败只记录错误，后续 resize 事件会再试一次。
        if self.conn.peek().is_some() {
            return;
        }
        let ws = match WebSocket::open(&terminal_ws_url()) {
            Ok(ws) => ws,
            Err(e) => {
                let mut err_msg = self.err_msg;
                err_msg.set(Some(format!(
                    "连接终端失败：{e:?}（请确认账号已被授予「集成终端」权限）"
                )));
                return;
            }
        };
        let (mut sink, mut stream) = ws.split();
        let (tx, mut rx) = futures_channel::mpsc::unbounded::<Message>();

        // 发送任务：输入 / resize 都排进同一条 sink。
        spawn(async move {
            while let Some(msg) = rx.next().await {
                if sink.send(msg).await.is_err() {
                    break;
                }
            }
            let _ = sink.close().await;
        });

        // 接收任务：原始字节写进 scrollback；当前会话直送 xterm。
        let id = self.id;
        let mut scrollback = self.scrollback;
        let mut err_msg = self.err_msg;
        spawn(async move {
            while let Some(msg) = stream.next().await {
                match msg {
                    Ok(Message::Bytes(bytes)) => {
                        scrollback.with_mut(|buf| append_scrollback(buf, &bytes));
                        if active_id() == Some(id) {
                            xterm_write_bytes(&bytes);
                        }
                    }
                    Ok(Message::Text(text)) => {
                        // 服务端控制帧（PTY 启动失败等）。
                        let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
                            continue;
                        };
                        if v["type"].as_str() == Some("error") {
                            let msg = v["message"]
                                .as_str()
                                .unwrap_or("终端连接出错。")
                                .to_string();
                            err_msg.set(Some(msg));
                        }
                    }
                    Err(e) => {
                        err_msg.set(Some(format!(
                            "终端连接中断：{e:?}（请确认账号已被授予「集成终端」权限）"
                        )));
                        break;
                    }
                }
            }
            let bye = b"\r\n[shell \xe5\xb7\xb2\xe6\x96\xad\xe5\xbc\x80]\r\n";
            scrollback.with_mut(|buf| buf.extend_from_slice(bye));
            if active_id() == Some(id) {
                xterm_write_bytes(bye);
            }
        });

        let conn = WebConn { tx };
        conn.send_json(serde_json::json!({
            "type": "resize",
            "cols": cols.max(2),
            "rows": rows.max(2),
        }));
        let mut slot = self.conn;
        slot.set(Some(conn));
    }
}

fn push_session(
    mut sessions: Signal<Vec<WebSession>>,
    mut active_id: Signal<Option<u64>>,
    mut next_id: Signal<u64>,
) {
    let id = next_id();
    next_id.set(id + 1);
    sessions.write().push(WebSession::new(id));
    active_id.set(Some(id));
}

fn attach_pending_conns(
    sessions: Signal<Vec<WebSession>>,
    active_id: Signal<Option<u64>>,
    rows: u16,
    cols: u16,
) {
    let list: Vec<WebSession> = sessions.read().iter().copied().collect();
    for session in list {
        session.connect(active_id, rows, cols);
    }
}

/// Web 终端面板：xterm.js 模拟器 + 多会话 rail。
#[component]
pub fn WebTerminal(
    mut show_terminal: Signal<bool>,
    on_resize_start: EventHandler<MouseEvent>,
    is_maximized: bool,
    on_maximize: EventHandler<()>,
    on_minimize: EventHandler<()>,
) -> Element {
    let mut sessions = use_signal(Vec::<WebSession>::new);
    let mut active_id = use_signal(|| None::<u64>);
    let next_id = use_signal(|| 1u64);
    let mut bridge_version = use_signal(|| 0u32);
    let mut xterm_size = use_signal(|| None::<(u16, u16)>);

    // 安装 xterm 桥：键盘 → WS，resize → WS。
    use_effect(move || {
        if bridge_version() >= XTERM_BRIDGE_VERSION {
            return;
        }
        bridge_version.set(XTERM_BRIDGE_VERSION);
        let css = XTERM_CSS.to_string();
        let js = XTERM_JS.to_string();
        let fit = XTERM_FIT_JS.to_string();
        let webgl = XTERM_WEBGL_JS.to_string();
        let unicode11 = XTERM_UNICODE11_JS.to_string();
        spawn(async move {
            let mut eval = document::eval(&install_xterm_bridge_js(
                &css, &js, &fit, &webgl, &unicode11,
            ));
            loop {
                let Ok(ev) = eval.recv::<TermBridgeEvent>().await else {
                    break;
                };
                match ev.kind.as_str() {
                    "ready" => {
                        xterm_fit();
                        xterm_focus();
                    }
                    "data" => {
                        let Some(id) = active_id() else {
                            continue;
                        };
                        let conn = sessions
                            .read()
                            .iter()
                            .find(|s| s.id == id)
                            .and_then(|s| (s.conn)());
                        if let Some(conn) = conn {
                            conn.send_json(serde_json::json!({
                                "type": "input",
                                "data": ev.data,
                            }));
                        }
                    }
                    "resize" => {
                        if ev.cols < 2 || ev.rows < 2 {
                            continue;
                        }
                        xterm_size.set(Some((ev.rows, ev.cols)));
                        attach_pending_conns(sessions, active_id, ev.rows, ev.cols);
                        let Some(id) = active_id() else {
                            continue;
                        };
                        let conn = sessions
                            .read()
                            .iter()
                            .find(|s| s.id == id)
                            .and_then(|s| (s.conn)());
                        if let Some(conn) = conn {
                            conn.send_json(serde_json::json!({
                                "type": "resize",
                                "cols": ev.cols,
                                "rows": ev.rows,
                            }));
                        }
                    }
                    "error" => {
                        let _ = web_sys::console::log_1(&format!("[ac-terminal] {}", ev.data).into());
                    }
                    _ => {}
                }
            }
        });
    });

    // 首次打开面板：先画会话 rail，再 fit 拿真实尺寸后连 WS。
    use_effect(move || {
        if !show_terminal() {
            return;
        }
        if sessions.read().is_empty() {
            push_session(sessions, active_id, next_id);
        }
        xterm_ensure();
        xterm_fit();
        xterm_focus();
    });

    // 切换活动会话：回放 scrollback；尺寸已知则立刻补连。
    use_effect(move || {
        let Some(id) = active_id() else {
            return;
        };
        let sb = sessions
            .peek()
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.scrollback.peek().clone())
            .unwrap_or_default();
        xterm_ensure();
        xterm_reset(&sb);
        xterm_focus();
        if let Some((rows, cols)) = *xterm_size.peek() {
            attach_pending_conns(sessions, active_id, rows, cols);
        }
    });

    // xterm 量到真实尺寸后再连接，避免默认尺寸导致提示符重排。
    use_effect(move || {
        let Some((rows, cols)) = xterm_size() else {
            return;
        };
        attach_pending_conns(sessions, active_id, rows, cols);
    });

    let active_err = active_id().and_then(|id| {
        sessions
            .read()
            .iter()
            .find(|s| s.id == id)
            .and_then(|s| (s.err_msg)())
    });
    let session_count = sessions.read().len();

    rsx! {
        div { class: TERMINAL_PANEL,
            div {
                class: TERMINAL_RESIZER,
                title: "拖动调整终端高度",
                onmousedown: move |event| on_resize_start.call(event),
            }
            div { class: TERMINAL_TOOLBAR,
                span { class: TERMINAL_TOOLBAR_TITLE, "终端" }
                div { class: TERMINAL_TOOLBAR_ACTIONS,
                    if is_maximized {
                        button {
                            r#type: "button",
                            class: TERMINAL_TOOLBAR_BTN,
                            title: "最小化终端",
                            aria_label: "最小化终端",
                            onclick: move |_| {
                                on_minimize.call(());
                                spawn(async move {
                                    gloo_timers::future::TimeoutFuture::new(40).await;
                                    xterm_fit();
                                });
                            },
                            Icon { icon: LdChevronDown, width: 14, height: 14, fill: "currentColor" }
                        }
                    } else {
                        button {
                            r#type: "button",
                            class: TERMINAL_TOOLBAR_BTN,
                            title: "最大化终端",
                            aria_label: "最大化终端",
                            onclick: move |_| {
                                on_maximize.call(());
                                spawn(async move {
                                    gloo_timers::future::TimeoutFuture::new(40).await;
                                    xterm_fit();
                                });
                            },
                            Icon { icon: LdChevronUp, width: 14, height: 14, fill: "currentColor" }
                        }
                    }
                    button {
                        r#type: "button",
                        class: TERMINAL_TOOLBAR_BTN,
                        title: "关闭终端",
                        aria_label: "关闭终端",
                        onclick: move |_| show_terminal.set(false),
                        Icon { icon: LdX, width: 14, height: 14, fill: "currentColor" }
                    }
                }
            }
            div { class: TERMINAL_MAIN,
                div { class: TERMINAL_BODY_XTERM,
                    if let Some(err) = active_err {
                        div { class: TERMINAL_ERROR, "data-err": true, "{err}" }
                    }
                    div {
                        id: "ac-xterm-host",
                        class: TERMINAL_XTERM_HOST,
                        onmounted: move |_| {
                            xterm_ensure();
                            xterm_fit();
                            xterm_focus();
                        },
                        onclick: move |_| {
                            xterm_focus();
                        },
                    }
                }
                div { class: TERMINAL_SESSION_RAIL,
                    for session in sessions.read().iter().copied() {
                        {
                            let id = session.id;
                            let label = format!("终端 {id}");
                            let is_active = active_id() == Some(id);
                            let btn_class = TERMINAL_SESSION_BTN;
                            rsx! {
                                button {
                                    key: "{id}",
                                    r#type: "button",
                                    class: "{btn_class}",
                                    "data-active": is_active,
                                    title: "{label}",
                                    aria_label: "切换到 {label}",
                                    aria_current: if is_active { "true" } else { "false" },
                                    onclick: move |_| active_id.set(Some(id)),
                                    Icon { icon: LdSquareTerminal, width: 14, height: 14, fill: "currentColor" }
                                }
                            }
                        }
                    }
                    button {
                        r#type: "button",
                        class: "{TERMINAL_SESSION_BTN} text-secondary-2",
                        title: "添加终端",
                        aria_label: "添加终端",
                        onclick: move |_| push_session(sessions, active_id, next_id),
                        Icon { icon: LdPlus, width: 14, height: 14, fill: "currentColor" }
                    }
                    if session_count > 1 {
                        if let Some(id) = active_id() {
                            button {
                                r#type: "button",
                                class: "{TERMINAL_SESSION_BTN} {TERMINAL_SESSION_CLOSE}",
                                title: "关闭当前终端",
                                aria_label: "关闭当前终端",
                                onclick: move |_| {
                                    let mut next_focus = None;
                                    sessions.with_mut(|list| {
                                        if let Some(idx) = list.iter().position(|s| s.id == id) {
                                            list.remove(idx);
                                            next_focus = if idx < list.len() {
                                                Some(list[idx].id)
                                            } else {
                                                list.last().map(|s| s.id)
                                            };
                                        }
                                    });
                                    active_id.set(next_focus);
                                },
                                Icon { icon: LdX, width: 14, height: 14, fill: "currentColor" }
                            }
                        }
                    }
                }
            }
        }
    }
}
