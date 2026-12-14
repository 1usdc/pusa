//! 桌面端集成终端：本机 PTY + xterm.js 真终端模拟器（键直通）。
//! 多会话右侧 rail；输出保留 ANSI，由 xterm 渲染。

use std::io::{Read, Write};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

use crate::shell::style::{
    TERMINAL_ADD_PUSA_BTN, TERMINAL_BODY_XTERM, TERMINAL_ERROR, TERMINAL_MAIN, TERMINAL_PANEL,
    TERMINAL_RESIZER, TERMINAL_SESSION_BTN, TERMINAL_SESSION_CLOSE, TERMINAL_SESSION_RAIL,
    TERMINAL_TOOLBAR, TERMINAL_TOOLBAR_ACTIONS, TERMINAL_TOOLBAR_BTN, TERMINAL_TOOLBAR_TITLE,
    TERMINAL_XTERM_HOST,
};
use dioxus::prelude::*;
use dioxus_free_icons::icons::ld_icons::{
    LdChevronDown, LdChevronUp, LdPlus, LdSquareTerminal, LdX,
};
use dioxus_free_icons::Icon;
use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};
use serde::Deserialize;

const MAX_SCROLLBACK_BYTES: usize = 400_000;
/// 随聊天请求附带的终端快照上限（尾部字节数）。
const SNAPSHOT_MAX_BYTES: usize = 64_000;
///  bump 后强制重装 xterm 桥（选区 / Add to Pusa / 主题等）。
const XTERM_BRIDGE_VERSION: u32 = 13;

const XTERM_CSS: Asset = asset!("/assets/terminal/xterm.css");
const XTERM_JS: Asset = asset!("/assets/terminal/xterm.js");
const XTERM_FIT_JS: Asset = asset!("/assets/terminal/addon-fit.js");
const XTERM_WEBGL_JS: Asset = asset!("/assets/terminal/addon-webgl.js");
const XTERM_UNICODE11_JS: Asset = asset!("/assets/terminal/addon-unicode11.js");

/// 外部请求：在指定命名会话中执行命令。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalRunRequest {
    /// 会话显示名。
    pub session_name: String,
    /// 先 `cd` 到此目录（若有）。
    pub cwd: Option<String>,
    /// 写入 PTY 的命令（自动追加换行）。
    pub command: String,
}

#[derive(Debug, Deserialize)]
struct TermBridgeEvent {
    kind: String,
    #[serde(default)]
    data: String,
    #[serde(default)]
    cols: u16,
    #[serde(default)]
    rows: u16,
    /// 选区起始行（1-based，buffer 绝对行号）；仅 `selection` 事件。
    #[serde(default)]
    start_line: Option<u32>,
    /// 选区结束行（1-based，含）。
    #[serde(default)]
    end_line: Option<u32>,
}

/// 终端选区交给 Chat：正文 + 起止行号（用于引用标签）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalSelectionPayload {
    pub text: String,
    pub start_line: Option<u32>,
    pub end_line: Option<u32>,
}

/// 向 PTY 写入的句柄（可在 UI 线程克隆）；持有 master 以便 resize。
#[derive(Clone)]
pub struct TerminalWriter {
    tx: Sender<Vec<u8>>,
    master: Arc<Mutex<Box<dyn MasterPty + Send>>>,
    last_size: Arc<Mutex<(u16, u16)>>,
}

impl TerminalWriter {
    pub fn write_bytes(&self, bytes: &[u8]) {
        let _ = self.tx.send(bytes.to_vec());
    }

    pub fn write_str(&self, s: &str) {
        self.write_bytes(s.as_bytes());
    }

    pub fn resize(&self, rows: u16, cols: u16) {
        let rows = rows.max(2);
        let cols = cols.max(2);
        {
            let Ok(mut last) = self.last_size.lock() else {
                return;
            };
            if *last == (rows, cols) {
                return;
            }
            *last = (rows, cols);
        }
        if let Ok(master) = self.master.lock() {
            let _ = master.resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            });
        }
    }
}

/// 单个终端会话的 UI 状态。
#[derive(Clone, Copy)]
struct TerminalSession {
    id: u64,
    /// 空字符串表示普通会话；非空为命名会话（如 `pusa`）。
    name: Signal<String>,
    /// 原始 PTY 输出字节（含 ANSI），切会话时回放给 xterm。
    scrollback: Signal<Vec<u8>>,
    err_msg: Signal<Option<String>>,
    pty: Signal<Option<TerminalWriter>>,
}

impl TerminalSession {
    fn spawn(id: u64, name: String) -> Self {
        Self {
            id,
            name: Signal::new(name),
            scrollback: Signal::new(Vec::new()),
            err_msg: Signal::new(None::<String>),
            pty: Signal::new(None::<TerminalWriter>),
        }
    }

    fn start_pty(&self, active_id: Signal<Option<u64>>, rows: u16, cols: u16) {
        // 「Agent」会话只镜像 Agent 命令的输出，不挂交互式 shell。
        if (self.name)() == AGENT_SESSION_NAME {
            return;
        }
        if self.pty.peek().is_some() || self.err_msg.peek().is_some() {
            return;
        }
        match spawn_interactive_shell(self.id, active_id, self.scrollback, rows, cols) {
            Ok(w) => {
                let mut pty = self.pty;
                pty.set(Some(w));
            }
            Err(e) => {
                let mut err_msg = self.err_msg;
                err_msg.set(Some(e));
            }
        }
    }

    /// 尽力结束会话：向 shell 发 exit。
    fn request_exit(&self) {
        if let Some(writer) = (self.pty)() {
            writer.write_str("exit\n");
        }
        let mut pty = self.pty;
        pty.set(None);
    }
}

fn push_new_session(
    sessions: Signal<Vec<TerminalSession>>,
    active_id: Signal<Option<u64>>,
    next_id: Signal<u64>,
) {
    push_named_session(sessions, active_id, next_id, String::new());
}

fn push_named_session(
    mut sessions: Signal<Vec<TerminalSession>>,
    mut active_id: Signal<Option<u64>>,
    mut next_id: Signal<u64>,
    name: String,
) -> u64 {
    let id = next_id();
    next_id.set(id + 1);
    let session = TerminalSession::spawn(id, name);
    sessions.write().push(session);
    active_id.set(Some(id));
    id
}

/// 复用同名会话，否则新建并激活。
fn ensure_named_session(
    sessions: Signal<Vec<TerminalSession>>,
    mut active_id: Signal<Option<u64>>,
    next_id: Signal<u64>,
    name: &str,
) -> u64 {
    if let Some(existing) = sessions
        .read()
        .iter()
        .find(|s| (s.name)() == name)
        .map(|s| s.id)
    {
        active_id.set(Some(existing));
        return existing;
    }
    push_named_session(sessions, active_id, next_id, name.to_string())
}

fn attach_pending_ptys(
    sessions: Signal<Vec<TerminalSession>>,
    active_id: Signal<Option<u64>>,
    rows: u16,
    cols: u16,
) {
    let list: Vec<TerminalSession> = sessions.read().iter().copied().collect();
    for session in list {
        session.start_pty(active_id, rows, cols);
    }
}

fn shell_quote(path: &str) -> String {
    format!("\"{}\"", path.replace('\\', "\\\\").replace('"', "\\\""))
}

fn default_shell() -> String {
    if cfg!(windows) {
        // Windows 上 Git/Cursor 常设置 SHELL=bash，GUI 进程里拉 bash 会弹出真实控制台窗口。
        std::env::var("COMSPEC").unwrap_or_else(|_| "powershell.exe".to_string())
    } else {
        std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".to_string())
    }
}

/// 终端默认工作目录：当前项目根；不可用时回退进程 cwd。
fn shell_initial_cwd() -> Option<std::path::PathBuf> {
    let root = crate::desktop::files::workspace_root();
    if root.is_dir() {
        return Some(normalize_cwd(&root));
    }
    std::env::current_dir().ok()
}

/// Windows 的 `canonicalize` 会产出 `\\?\C:\...` 形式的 verbatim 路径。
/// 直接把它当 cmd.exe 的当前目录时，cmd 会视作 UNC 路径（"CMD does not support
/// UNC paths as current directories"）然后回退到 `C:\Windows`；这里先还原成普通路径。
fn normalize_cwd(path: &std::path::Path) -> std::path::PathBuf {
    #[cfg(windows)]
    {
        let text = path.to_string_lossy();
        if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
            return std::path::PathBuf::from(format!(r"\\{rest}"));
        }
        if let Some(rest) = text.strip_prefix(r"\\?\") {
            return std::path::PathBuf::from(rest.to_string());
        }
    }
    path.to_path_buf()
}

/// 追加原始 PTY 字节；只按字节上限做有界裁剪（对齐行首）。
/// 清屏等控制序列原样保留，交给 xterm 自己解释——与 VSCode 一致。
fn append_pty_scrollback(buf: &mut Vec<u8>, chunk: &[u8]) {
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

fn xterm_js_call(expr: &str) {
    let _ = document::eval(&format!(
        r#"(() => {{ try {{ {expr} }} catch (_) {{}} }})()"#
    ));
}

/// 原始字节直送 xterm：由 JS 侧转成 Uint8Array，xterm 内部按 UTF-8 解码，
/// 避免跨 chunk 切断多字节字符产生 U+FFFD。
fn xterm_write_bytes(data: &[u8]) {
    if data.is_empty() {
        return;
    }
    let mut nums = String::with_capacity(data.len() * 4);
    for (i, b) in data.iter().enumerate() {
        if i > 0 {
            nums.push(',');
        }
        let _ = std::fmt::Write::write_fmt(&mut nums, format_args!("{b}"));
    }
    xterm_js_call(&format!(
        "window.__acXterm && window.__acXterm.writeBytes([{nums}])"
    ));
}

/// 切换会话时回放原始历史；整段一次性解码，不会在字符中间断开。
fn xterm_reset(scrollback: &[u8]) {
    let text = String::from_utf8_lossy(scrollback);
    let payload = serde_json::to_string(text.as_ref()).unwrap_or_else(|_| "\"\"".into());
    xterm_js_call(&format!(
        "window.__acXterm && window.__acXterm.reset({payload})"
    ));
}

fn xterm_focus() {
    xterm_js_call("window.__acXterm && window.__acXterm.focus()");
}

fn xterm_fit() {
    xterm_js_call("window.__acXterm && window.__acXterm.fit()");
}

fn xterm_ensure() {
    xterm_js_call("window.__acXtermEnsure && window.__acXtermEnsure()");
}

fn xterm_clear_selection() {
    xterm_js_call(
        "window.__acXterm && window.__acXterm.clearSelection && window.__acXterm.clearSelection()",
    );
}

/// 启动交互式登录 shell；原始输出写入字节缓冲，若为当前会话则直送 xterm。
pub fn spawn_interactive_shell(
    session_id: u64,
    active_id: Signal<Option<u64>>,
    mut scrollback: Signal<Vec<u8>>,
    rows: u16,
    cols: u16,
) -> Result<TerminalWriter, String> {
    let rows = rows.max(2);
    let cols = cols.max(2);
    let pty_system = native_pty_system();
    let pair = pty_system
        .openpty(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|e| format!("打开 PTY 失败：{e}"))?;

    let shell = default_shell();
    let mut cmd = CommandBuilder::new(&shell);
    if !cfg!(windows) {
        cmd.arg("-l");
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        // 避免 zsh 在无完整行末尾画孤立的 `%`（PROMPT_EOL_MARK）。
        cmd.env("PROMPT_EOL_MARK", "");
        // GUI 启动时常丢 Homebrew；与 Agent exec_bash 共用增强 PATH。
        cmd.env("PATH", shared::tools::file::enriched_path());
    }
    if let Some(cwd) = shell_initial_cwd() {
        cmd.cwd(cwd);
    }

    let _child = pair
        .slave
        .spawn_command(cmd)
        .map_err(|e| format!("启动 shell（{shell}）失败：{e}"))?;

    let mut reader = pair
        .master
        .try_clone_reader()
        .map_err(|e| format!("克隆 PTY reader 失败：{e}"))?;
    let writer = pair
        .master
        .take_writer()
        .map_err(|e| format!("获取 PTY writer 失败：{e}"))?;

    let master: Arc<Mutex<Box<dyn MasterPty + Send>>> = Arc::new(Mutex::new(pair.master));
    let last_size = Arc::new(Mutex::new((rows, cols)));

    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    let writer = Arc::new(Mutex::new(writer));
    let writer_for_thread = Arc::clone(&writer);

    thread::Builder::new()
        .name("ac-terminal-writer".into())
        .spawn(move || {
            while let Ok(bytes) = rx.recv() {
                let mut w = match writer_for_thread.lock() {
                    Ok(g) => g,
                    Err(_) => break,
                };
                if w.write_all(&bytes).is_err() {
                    break;
                }
                let _ = w.flush();
            }
        })
        .map_err(|e| format!("启动终端写线程失败：{e}"))?;

    let (out_tx, mut out_rx) = tokio::sync::mpsc::unbounded_channel::<Vec<u8>>();

    thread::Builder::new()
        .name("ac-terminal-reader".into())
        .spawn(move || {
            let mut buf = [0u8; 4096];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        if out_tx.send(buf[..n].to_vec()).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        })
        .map_err(|e| format!("启动终端读线程失败：{e}"))?;

    spawn(async move {
        while let Some(bytes) = out_rx.recv().await {
            scrollback.with_mut(|buf| append_pty_scrollback(buf, &bytes));
            if active_id() == Some(session_id) {
                xterm_write_bytes(&bytes);
            }
        }
        let bye = b"\r\n[shell \xe5\xb7\xb2\xe9\x80\x80\xe5\x87\xba]\r\n";
        scrollback.with_mut(|buf| buf.extend_from_slice(bye));
        if active_id() == Some(session_id) {
            xterm_write_bytes(bye);
        }
    });

    // 子进程随 master/writer 生命周期；勿 forget master（resize 需要）。
    std::mem::forget(_child);

    Ok(TerminalWriter {
        tx,
        master,
        last_size,
    })
}

fn install_xterm_bridge_js(
    css_href: &str,
    js_src: &str,
    fit_src: &str,
    webgl_src: &str,
    unicode11_src: &str,
) -> String {
    format!(
        r#"(async () => {{
  const CSS_HREF = {css};
  const JS_SRC = {js};
  const FIT_SRC = {fit};
  const WEBGL_SRC = {webgl};
  const UNICODE11_SRC = {unicode11};

  function loadCss(href) {{
    if (document.querySelector('link[data-ac-xterm-css]')) return;
    const l = document.createElement('link');
    l.rel = 'stylesheet';
    l.href = href;
    l.setAttribute('data-ac-xterm-css', '1');
    document.head.appendChild(l);
  }}

  function loadScript(src, marker) {{
    return new Promise((resolve, reject) => {{
      if (document.querySelector('script[' + marker + ']')) {{
        resolve();
        return;
      }}
      const s = document.createElement('script');
      s.src = src;
      s.async = false;
      s.setAttribute(marker, '1');
      s.onload = () => resolve();
      s.onerror = () => reject(new Error('load failed: ' + src));
      document.head.appendChild(s);
    }});
  }}

  loadCss(CSS_HREF);
  await loadScript(JS_SRC, 'data-ac-xterm-js');
  await loadScript(FIT_SRC, 'data-ac-xterm-fit');
  // 渲染器与字宽 addon 属可选增强：加载失败仍用 DOM 渲染 + 内置字宽。
  await loadScript(WEBGL_SRC, 'data-ac-xterm-webgl').catch(() => {{}});
  await loadScript(UNICODE11_SRC, 'data-ac-xterm-unicode11').catch(() => {{}});

  const TermCtor = window.Terminal;
  const FitCtor = (window.FitAddon && window.FitAddon.FitAddon) || window.FitAddon;
  if (!TermCtor || !FitCtor) {{
    try {{ dioxus.send({{ kind: 'error', data: 'xterm 未能加载' }}); }} catch (_) {{}}
    return;
  }}

  // 每次新桥安装必须换新实例：旧 term.onData 绑的是已失效的 dioxus 通道，
  // 复用会导致「能显示、不能输入」。
  try {{
    if (window.__acXtermRo) {{ window.__acXtermRo.disconnect(); }}
  }} catch (_) {{}}
  window.__acXtermRo = null;
  try {{
    if (window.__acXterm && window.__acXterm.term) {{
      window.__acXterm.term.dispose();
    }}
  }} catch (_) {{}}
  window.__acXterm = null;

  const BRIDGE_MARK = 16;

  function ensure() {{
    const host = document.getElementById('ac-xterm-host');
    if (!host) return null;
    if (window.__acXterm && window.__acXterm.term) {{
      if (window.__acXterm.term.__acSelBound === BRIDGE_MARK
          && window.__acXterm.__acBridgeGen === BRIDGE_MARK) {{
        if (!host.contains(window.__acXterm.term.element)) {{
          host.innerHTML = '';
          host.appendChild(window.__acXterm.term.element);
        }}
        try {{
          // 同一 eval 内 ping/重挂：把 onData 重新绑到当前 dioxus 通道。
          if (window.__acXterm.rebindChannel) window.__acXterm.rebindChannel();
          if (window.__acXterm.applyTheme) window.__acXterm.applyTheme();
        }} catch (_) {{}}
        return window.__acXterm;
      }}
      try {{ window.__acXterm.term.dispose(); }} catch (_) {{}}
      window.__acXterm = null;
      host.innerHTML = '';
    }}
    host.innerHTML = '';
    function readIsDark() {{
      try {{
        return (document.documentElement.getAttribute('data-theme') || '') === 'dark';
      }} catch (_) {{
        return false;
      }}
    }}
    function themeFor(dark) {{
      // ANSI yellow / brightYellow：WARNING 等用黄的输出改为截图同款暖橙（非刺眼黄）
      const warnOrange = '#C9974E';
      if (dark) {{
        return {{
          background: '#0e0e10',
          foreground: '#cccccc',
          cursor: '#cccccc',
          cursorAccent: '#0e0e10',
          selectionBackground: '#264f78',
          selectionForeground: '#ffffff',
          yellow: warnOrange,
          brightYellow: warnOrange,
        }};
      }}
      // Light: --text-primary / --secondary-color-1 (#2a2f37), not near-black #1f2328.
      return {{
        background: '#ffffff',
        foreground: '#2a2f37',
        cursor: '#2a2f37',
        cursorAccent: '#ffffff',
        selectionBackground: '#b3d4fc',
        selectionForeground: '#2a2f37',
        // ratatui 颜色命名反直觉：.gray()→ANSI 37(white)、.white()→97(brightWhite)、
        // .dark_gray()→90(brightBlack)。dx 标签用 .gray() 走 white，白底上默认 #e5e5e5
        // 几乎不可见，故把 white/brightWhite 也压到深色。
        black: '#000000',
        brightBlack: '#2a2f37',
        white: '#5a5f67',
        brightWhite: '#2a2f37',
        yellow: warnOrange,
        brightYellow: warnOrange,
      }};
    }}
    const isDark = readIsDark();
    const term = new TermCtor({{
      cursorBlink: true,
      fontSize: 13,
      lineHeight: 1.2,
      letterSpacing: 0,
      fontFamily: 'SF Mono, Menlo, Monaco, ui-monospace, Cascadia Mono, Consolas, monospace',
      theme: themeFor(isDark),
      fontWeight: 'normal',
      // Light: PTY SGR 1 (just/ls) should not render heavier than the prompt.
      fontWeightBold: isDark ? 'bold' : 'normal',
      allowProposedApi: true,
      scrollback: 5000,
    }});
    const fitAddon = new FitCtor();
    term.loadAddon(fitAddon);
    // unicode11：CJK / emoji 宽度与 VSCode 一致，避免列宽错位和行尾裁切。
    try {{
      if (window.Unicode11Addon) {{
        term.loadAddon(new window.Unicode11Addon.Unicode11Addon());
        term.unicode.activeVersion = '11';
      }}
    }} catch (_) {{}}
    term.open(host);
    // WebGL 渲染器：字形与 VSCode 一致（无 DOM 行高偏移），不可用时静默回退。
    try {{
      if (window.WebglAddon && window.WebglAddon.WebglAddon) {{
        const webgl = new window.WebglAddon.WebglAddon();
        term.loadAddon(webgl);
        if (webgl.onContextLoss) {{
          webgl.onContextLoss(() => {{ try {{ webgl.dispose(); }} catch (_) {{}} }});
        }}
      }}
    }} catch (_) {{}}
    // macOS 拼音 + Caps Lock / 输入法切换：
    // 1) WKWebView 可能把 CapsLock 报成非 keyCode 20，xterm 默认会误走 _finalizeComposition(false)
    //    导致叠字，这里按 key/code 兜底拦截。
    // 2) 更关键：compositionend 提交组合串后，WKWebView 会在 keyup（_keyDownSeen 被清零）之后
    //    再补发一记 input(insertText)，xterm 的 _inputEvent 会把同一段文本再发一次给 PTY，
    //    出现 "cd" → "c dc d" 式重复。这里在组合结束后的短窗口内吞掉紧随的 insertText。
    try {{
      const isCapsEv = (ev) =>
        !!(ev && (ev.keyCode === 20 || ev.key === 'CapsLock' || ev.code === 'CapsLock'));
      const core = term._core;
      const helper = core && (core._compositionHelper || core.compositionHelper);
      if (helper && !helper.__acCapsImePatched) {{
        helper.__acCapsImePatched = true;
        const origKeydown = helper.keydown.bind(helper);
        helper.keydown = function (ev) {{
          if ((this._isComposing || this._isSendingComposition) && isCapsEv(ev)) {{
            return false;
          }}
          return origKeydown(ev);
        }};
        // compositionend 提交后置位，随后吞掉一记重复的 insertText。
        const origCompositionend = helper.compositionend.bind(helper);
        helper.compositionend = function () {{
          helper.__acJustCommitted = true;
          setTimeout(() => {{ helper.__acJustCommitted = false; }}, 200);
          return origCompositionend();
        }};
        if (core._inputEvent) {{
          const origInput = core._inputEvent.bind(core);
          core._inputEvent = function (ev) {{
            if (helper.__acJustCommitted && ev && ev.inputType === 'insertText') {{
              helper.__acJustCommitted = false;
              return false;
            }}
            return origInput(ev);
          }};
        }}
      }}
    }} catch (_) {{}}
    try {{ fitAddon.fit(); }} catch (_) {{}}

    let dataDisp = null;
    let resizeDisp = null;
    function rebindChannel() {{
      try {{ if (dataDisp) dataDisp.dispose(); }} catch (_) {{}}
      try {{ if (resizeDisp) resizeDisp.dispose(); }} catch (_) {{}}
      dataDisp = term.onData((data) => {{
        try {{ dioxus.send({{ kind: 'data', data: String(data) }}); }} catch (_) {{}}
      }});
      resizeDisp = term.onResize(({{cols, rows}}) => {{
        try {{ dioxus.send({{ kind: 'resize', cols, rows }}); }} catch (_) {{}}
      }});
    }}
    rebindChannel();

    const api = {{
      term,
      fitAddon,
      __acBridgeGen: BRIDGE_MARK,
      rebindChannel,
      write(data) {{ try {{ term.write(data); }} catch (_) {{}} }},
      // PTY 原始字节：xterm 自行按 UTF-8 解码，跨 chunk 多字节字符不会被破坏。
      writeBytes(data) {{
        try {{ term.write(data instanceof Uint8Array ? data : new Uint8Array(data)); }} catch (_) {{}}
      }},
      reset(data) {{
        try {{
          term.reset();
          if (data) term.write(data);
        }} catch (_) {{}}
      }},
      focus() {{ try {{ term.focus(); }} catch (_) {{}} }},
      fit() {{
        try {{
          if (!host || host.offsetWidth < 16 || host.offsetHeight < 16) return;
          fitAddon.fit();
          const cols = term.cols | 0;
          const rows = term.rows | 0;
          try {{ dioxus.send({{ kind: 'resize', cols, rows }}); }} catch (_) {{}}
        }} catch (_) {{}}
      }},
      applyTheme() {{
        try {{
          const dark = readIsDark();
          term.options.theme = themeFor(dark);
          term.options.fontWeightBold = dark ? 'bold' : 'normal';
          if (host) {{
            host.style.background = dark ? '#0e0e10' : '#ffffff';
          }}
        }} catch (_) {{}}
      }},
    }};
    window.__acXterm = api;
    api.applyTheme();

    function lineStr(buf, y) {{
      const line = buf.getLine(y);
      return line ? line.translateToString(true) : '';
    }}

    function trimLine(y) {{
      return lineStr(term.buffer.active, y).replace(/\s+$/g, '');
    }}

    function isPromptLine(t) {{
      const s = (t || '').trimEnd();
      if (!s) return false;
      return /[%$#❯]\s*$/.test(s) || /\S+@\S+\s+.*[%$#❯]\s*$/.test(s);
    }}

    function isErrorStart(t) {{
      const s = (t || '').trim();
      if (!s) return false;
      return /^(error:|error\[|Error:|ERROR|panic!|thread '.+' panicked|Traceback \(most recent call last\):|FAILED|FAILURES|错误[:：]|失败[:：])/i.test(s)
        || /^cargo:error=/i.test(s);
    }}

    function isErrorRelated(t) {{
      const s = (t || '').trimEnd();
      if (!s) return true; // 块内允许空行
      if (isErrorStart(s)) return true;
      if (isPromptLine(s)) return false;
      return /^(Caused by:|note:|warning:|help:|-->|\.\.\.|---\s*(stdout|stderr)|Process finished|exit status)/i.test(s.trim())
        || /^\s+/.test(s)
        || /^[=-]{{3,}}/.test(s.trim())
        || /^\|/.test(s.trim())
        || /^`/.test(s.trim());
    }}

    function notifySelection() {{
      const text = (term.getSelection && term.getSelection()) || '';
      let startLine = null;
      let endLine = null;
      try {{
        const pos = term.getSelectionPosition && term.getSelectionPosition();
        if (pos && pos.start && pos.end && text) {{
          startLine = Math.min(pos.start.y, pos.end.y) + 1;
          endLine = Math.max(pos.start.y, pos.end.y) + 1;
        }}
      }} catch (_) {{}}
      try {{
        dioxus.send({{
          kind: 'selection',
          data: String(text),
          start_line: startLine,
          end_line: endLine,
        }});
      }} catch (_) {{}}
    }}

    function bufferYFromEvent(e) {{
      try {{
        const buf = term.buffer.active;
        const core = term._core;
        const cellH = core && core._renderService && core._renderService.dimensions
          && core._renderService.dimensions.css
          && core._renderService.dimensions.css.cell
          && core._renderService.dimensions.css.cell.height;
        const target = term.screenElement || term.element || host;
        const rect = target.getBoundingClientRect();
        if (!cellH || cellH <= 0) return null;
        const row = Math.floor((e.clientY - rect.top) / cellH);
        if (row < 0 || row >= term.rows) return null;
        return Math.max(0, Math.min(buf.length - 1, buf.viewportY + row));
      }} catch (_) {{
        return null;
      }}
    }}

    function findNearestContentY(buf, y) {{
      if (y < 0) y = 0;
      if (y >= buf.length) y = buf.length - 1;
      if (trimLine(y)) return y;
      for (let d = 1; d < buf.length; d++) {{
        if (y - d >= 0 && trimLine(y - d)) return y - d;
        if (y + d < buf.length && trimLine(y + d)) return y + d;
      }}
      return y;
    }}

    function findErrorStart(buf, anchor) {{
      // 从锚点向上找最近的 error 起始行（允许穿过空行）
      for (let y = anchor; y >= 0 && anchor - y < 120; y--) {{
        const t = trimLine(y);
        if (isErrorStart(t)) return y;
        if (y < anchor && isPromptLine(t)) break;
      }}
      // 回退：缓冲区中最后一次 error 起始
      for (let y = buf.length - 1; y >= 0; y--) {{
        if (isErrorStart(trimLine(y))) return y;
      }}
      return -1;
    }}

    function expandErrorBlock(start) {{
      const buf = term.buffer.active;
      let end = start;
      let blankRun = 0;
      for (let y = start + 1; y < buf.length; y++) {{
        const t = trimLine(y);
        if (isPromptLine(t)) break;
        if (!t) {{
          blankRun += 1;
          // 单空行仍视为块内；连续两空行结束
          if (blankRun >= 2) break;
          continue;
        }}
        blankRun = 0;
        // 新的另一段 error（且已离开当前块）则停
        if (isErrorStart(t) && y > start) break;
        if (!isErrorRelated(t) && !isErrorStart(t)) break;
        end = y;
      }}
      // 去掉首尾空行，避免顶部多出一行高亮
      while (start < end && !trimLine(start)) start += 1;
      while (end > start && !trimLine(end)) end -= 1;
      return {{ start, end }};
    }}

    function expandErrorSelection(e) {{
      try {{
        const buf = term.buffer.active;
        if (!buf || buf.length <= 0) {{
          notifySelection();
          return;
        }}
        let anchor = null;
        if (e) anchor = bufferYFromEvent(e);
        if (anchor == null) {{
          const pos = term.getSelectionPosition && term.getSelectionPosition();
          if (pos && pos.start && pos.end) {{
            anchor = Math.min(pos.start.y, pos.end.y);
          }} else {{
            anchor = buf.baseY + buf.cursorY;
          }}
        }}
        anchor = findNearestContentY(buf, anchor);
        const errorStart = findErrorStart(buf, anchor);
        if (errorStart < 0) {{
          notifySelection();
          return;
        }}
        const range = expandErrorBlock(errorStart);
        if (term.selectLines) {{
          term.selectLines(range.start, range.end);
        }}
      }} catch (_) {{}}
      notifySelection();
    }}

    function bindSelection() {{
      if (term.__acSelBound === BRIDGE_MARK) return;
      term.__acSelBound = BRIDGE_MARK;
      if (term.onSelectionChange) {{
        term.onSelectionChange(() => notifySelection());
      }}
      const el = term.element || host;
      el.addEventListener('dblclick', (e) => {{
        // 阻止默认「选词」，改为选整段错误块
        e.preventDefault();
        e.stopPropagation();
        setTimeout(() => expandErrorSelection(e), 0);
      }}, true);
    }}

    bindSelection();

    api.clearSelection = () => {{
      try {{
        if (term.clearSelection) term.clearSelection();
        notifySelection();
      }} catch (_) {{}}
    }};
    api.bindSelection = bindSelection;

    const ro = new ResizeObserver(() => {{
      try {{ api.fit(); }} catch (_) {{}}
    }});
    ro.observe(host);
    window.__acXtermRo = ro;

    if (!window.__acXtermThemeObs) {{
      try {{
        const obs = new MutationObserver(() => {{
          try {{
            if (window.__acXterm && window.__acXterm.applyTheme) {{
              window.__acXterm.applyTheme();
            }}
          }} catch (_) {{}}
        }});
        obs.observe(document.documentElement, {{ attributes: true, attributeFilter: ['data-theme'] }});
        window.__acXtermThemeObs = obs;
      }} catch (_) {{}}
    }}

    try {{ dioxus.send({{ kind: 'ready' }}); }} catch (_) {{}}
    try {{ api.fit(); api.focus(); }} catch (_) {{}}
    return api;
  }}

  window.__acXtermEnsure = ensure;

  // 宿主可能晚于脚本就绪（先画「点击 +」再创建会话）；持续重试直到挂上。
  for (let i = 0; i < 120; i++) {{
    if (ensure()) break;
    await new Promise((r) => setTimeout(r, 50));
  }}

  while (true) {{
    let msg;
    try {{ msg = await dioxus.recv(); }} catch (_) {{ break; }}
    if (!msg || typeof msg !== 'object') continue;
    if (msg.kind === 'ping') {{
      ensure();
    }}
  }}
}})()"#,
        css = serde_json::to_string(css_href).unwrap_or_else(|_| "\"\"".into()),
        js = serde_json::to_string(js_src).unwrap_or_else(|_| "\"\"".into()),
        fit = serde_json::to_string(fit_src).unwrap_or_else(|_| "\"\"".into()),
        webgl = serde_json::to_string(webgl_src).unwrap_or_else(|_| "\"\"".into()),
        unicode11 = serde_json::to_string(unicode11_src).unwrap_or_else(|_| "\"\"".into()),
    )
}

/// 桌面终端面板：xterm.js 模拟器 + 多会话 rail。
#[component]
pub fn DesktopTerminal(
    mut show_terminal: Signal<bool>,
    /// 外部请求：打开终端后 `cd` 到该目录（一次性消费）。
    mut pending_cd: Signal<Option<String>>,
    /// 外部请求：在命名会话（如 `pusa`）中执行命令。
    mut pending_run: Signal<Option<TerminalRunRequest>>,
    on_resize_start: EventHandler<MouseEvent>,
    is_maximized: bool,
    on_maximize: EventHandler<()>,
    on_minimize: EventHandler<()>,
    /// 将终端选区加入 Pusa Chat。
    on_add_to_pusa: EventHandler<TerminalSelectionPayload>,
) -> Element {
    let mut sessions = use_signal(Vec::<TerminalSession>::new);
    let mut active_id = use_signal(|| None::<u64>);
    let next_id = use_signal(|| 1u64);
    let mut bridge_version = use_signal(|| 0u32);
    let mut selection_text = use_signal(String::new);
    let mut selection_lines = use_signal(|| None::<(u32, u32)>);
    let mut xterm_size = use_signal(|| None::<(u16, u16)>);

    // Agent 命令输出镜像：轮询全局日志，把新增字节喂给「Agent」会话。
    // 用轮询而不是事件订阅，面板晚挂载（命令先跑起来）时也能补齐全部历史输出。
    use_hook(move || {
        spawn(async move {
            let mut seen_serial = 0u64;
            let mut seen_len = 0usize;
            loop {
                tokio::time::sleep(std::time::Duration::from_millis(80)).await;
                let (serial, len) = agent_log_stat();
                if serial == 0 {
                    continue;
                }
                if serial != seen_serial {
                    seen_serial = serial;
                    seen_len = 0;
                    let id = ensure_named_session(
                        sessions,
                        active_id,
                        next_id,
                        AGENT_SESSION_NAME,
                    );
                    sessions.with_mut(|list| {
                        if let Some(pos) = list.iter().position(|s| s.id == id) {
                            list[pos].scrollback.set(Vec::new());
                        }
                    });
                    // 只在 Agent 会话是当前会话时清屏，别把用户正在看的终端擦掉。
                    if active_id() == Some(id) {
                        xterm_reset(&[]);
                    }
                    // 等切换会话的 effect 跑完再灌内容，避免被随后的 reset 擦掉。
                    continue;
                }
                if len == seen_len {
                    continue;
                }
                // 日志超上限裁掉前缀后长度会变小，丢掉的就丢掉。
                if len < seen_len {
                    seen_len = len;
                    continue;
                }
                let chunk = agent_log_bytes_from(seen_len);
                if chunk.is_empty() {
                    continue;
                }
                seen_len += chunk.len();
                let id = sessions
                    .read()
                    .iter()
                    .find(|s| (s.name)() == AGENT_SESSION_NAME)
                    .map(|s| s.id);
                let Some(id) = id else {
                    continue;
                };
                sessions.with_mut(|list| {
                    if let Some(pos) = list.iter().position(|s| s.id == id) {
                        list[pos]
                            .scrollback
                            .with_mut(|buf| append_pty_scrollback(buf, &chunk));
                    }
                });
                if active_id() == Some(id) {
                    xterm_write_bytes(&chunk);
                }
            }
        });
    });

    // 把当前会话尾部镜像到全局，供 chat 层随请求附带终端快照。
    // 面板卸载时清空，避免请求带上过期终端的残留内容。
    use_drop(|| {
        if let Ok(mut slot) = scrollback_mirror().lock() {
            *slot = None;
        }
    });
    use_effect(move || {
        let snap = active_id
            .read()
            .and_then(|id| {
                sessions
                    .read()
                    .iter()
                    .find(|s| s.id == id)
                    .map(|s| tail_bytes(&s.scrollback.read(), SNAPSHOT_MAX_BYTES))
            })
            .filter(|s| !s.is_empty());
        if let Ok(mut slot) = scrollback_mirror().lock() {
            *slot = snap;
        }
    });

    // 安装 xterm 桥：键盘 → PTY，resize → PTY，选区 → Add to Pusa。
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
                        let writer = sessions
                            .read()
                            .iter()
                            .find(|s| s.id == id)
                            .and_then(|s| (s.pty)());
                        if let Some(writer) = writer {
                            writer.write_str(&ev.data);
                        }
                    }
                    "resize" => {
                        if ev.cols < 2 || ev.rows < 2 {
                            continue;
                        }
                        xterm_size.set(Some((ev.rows, ev.cols)));
                        attach_pending_ptys(sessions, active_id, ev.rows, ev.cols);
                        let Some(id) = active_id() else {
                            continue;
                        };
                        let writer = sessions
                            .read()
                            .iter()
                            .find(|s| s.id == id)
                            .and_then(|s| (s.pty)());
                        if let Some(writer) = writer {
                            writer.resize(ev.rows, ev.cols);
                        }
                    }
                    "selection" => {
                        selection_text.set(ev.data);
                        selection_lines.set(match (ev.start_line, ev.end_line) {
                            (Some(s), Some(e)) if s > 0 && e > 0 => Some((s.min(e), s.max(e))),
                            _ => None,
                        });
                    }
                    "error" => {
                        eprintln!("[ac-terminal] {}", ev.data);
                    }
                    _ => {}
                }
            }
        });
    });

    // 首次打开面板：先 fit 拿到真实尺寸，再启动 shell（避免默认 24×100 后再 WINCH 重打提示符）。
    use_effect(move || {
        if !show_terminal() {
            return;
        }
        if pending_run().is_some() {
            xterm_ensure();
            xterm_fit();
            return;
        }
        if sessions.read().is_empty() {
            push_new_session(sessions, active_id, next_id);
        }
        xterm_ensure();
        xterm_fit();
        xterm_focus();
    });

    // 切换活动会话：先回放 scrollback；尺寸已知则立刻启动 PTY（peek 避免尺寸变化时再次 reset）。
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
            attach_pending_ptys(sessions, active_id, rows, cols);
        }
    });

    // xterm 量到真实尺寸后再 spawn，避免默认尺寸 → WINCH 重打提示符。
    use_effect(move || {
        let Some((rows, cols)) = xterm_size() else {
            return;
        };
        attach_pending_ptys(sessions, active_id, rows, cols);
    });

    // 消费 pending_cd：确保有会话后写入 `cd …`。
    use_effect(move || {
        let Some(dir) = pending_cd() else {
            return;
        };
        if !show_terminal() {
            return;
        }
        if sessions.read().is_empty() {
            push_new_session(sessions, active_id, next_id);
        }
        let Some(id) = active_id() else {
            return;
        };
        let writer = sessions
            .read()
            .iter()
            .find(|s| s.id == id)
            .and_then(|s| (s.pty)());
        if let Some(writer) = writer {
            writer.write_str(&format!("cd {}\n", shell_quote(&dir)));
            pending_cd.set(None);
            xterm_focus();
        }
    });

    // 消费 pending_run：复用/创建命名会话，cd 后执行命令。
    use_effect(move || {
        let Some(req) = pending_run() else {
            return;
        };
        if !show_terminal() {
            return;
        }
        let id = ensure_named_session(sessions, active_id, next_id, &req.session_name);
        let writer = sessions
            .read()
            .iter()
            .find(|s| s.id == id)
            .and_then(|s| (s.pty)());
        let Some(writer) = writer else {
            return;
        };
        let mut line = String::new();
        if let Some(cwd) = req.cwd.as_ref().map(|s| s.trim()).filter(|s| !s.is_empty()) {
            // 同样要去掉 `\\?\` 前缀，否则 cmd 的 `cd` 会落到错误目录。
            let cwd = normalize_cwd(std::path::Path::new(cwd));
            line.push_str("cd ");
            line.push_str(&shell_quote(&cwd.to_string_lossy()));
            line.push_str(" && ");
        }
        line.push_str(&crate::desktop::plugins::unwrap_shell_c_command(
            req.command.trim(),
        ));
        if line.trim().is_empty() {
            pending_run.set(None);
            return;
        }
        line.push('\n');
        writer.write_str(&line);
        pending_run.set(None);
        xterm_focus();
    });

    let active_err = active_id().and_then(|id| {
        sessions
            .read()
            .iter()
            .find(|s| s.id == id)
            .and_then(|s| (s.err_msg)())
    });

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
                    if !selection_text().trim().is_empty() {
                        button {
                            r#type: "button",
                            class: TERMINAL_ADD_PUSA_BTN,
                            title: "Add to Pusa",
                            aria_label: "Add to Pusa",
                            onclick: move |_| {
                                let text = selection_text();
                                if text.trim().is_empty() {
                                    return;
                                }
                                let (start_line, end_line) = match selection_lines() {
                                    Some((s, e)) => (Some(s), Some(e)),
                                    None => (None, None),
                                };
                                on_add_to_pusa.call(TerminalSelectionPayload {
                                    text,
                                    start_line,
                                    end_line,
                                });
                                selection_text.set(String::new());
                                selection_lines.set(None);
                                xterm_clear_selection();
                            },
                            "Add to Pusa"
                        }
                    }
                    if is_maximized {
                        button {
                            r#type: "button",
                            class: TERMINAL_TOOLBAR_BTN,
                            title: "最小化终端",
                            aria_label: "最小化终端",
                            onclick: move |_| {
                                on_minimize.call(());
                                spawn(async move {
                                    tokio::time::sleep(std::time::Duration::from_millis(40)).await;
                                    xterm_fit();
                                });
                            },
                            Icon {
                                icon: LdChevronDown,
                                width: 14,
                                height: 14,
                                fill: "currentColor",
                            }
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
                                    tokio::time::sleep(std::time::Duration::from_millis(40)).await;
                                    xterm_fit();
                                });
                            },
                            Icon {
                                icon: LdChevronUp,
                                width: 14,
                                height: 14,
                                fill: "currentColor",
                            }
                        }
                    }
                    button {
                        r#type: "button",
                        class: TERMINAL_TOOLBAR_BTN,
                        title: "关闭终端",
                        aria_label: "关闭终端",
                        onclick: move |_| show_terminal.set(false),
                        Icon {
                            icon: LdX,
                            width: 14,
                            height: 14,
                            fill: "currentColor",
                        }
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
                    {
                        let list = sessions();
                        rsx! {
                            for session in list.iter().copied() {
                                {
                                    let id = session.id;
                                    let label = {
                                        let n = (session.name)();
                                        if n.is_empty() {
                                            format!("终端 {id}")
                                        } else {
                                            n
                                        }
                                    };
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
                                            Icon {
                                                icon: LdSquareTerminal,
                                                width: 14,
                                                height: 14,
                                                fill: "currentColor",
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    button {
                        r#type: "button",
                        class: "{TERMINAL_SESSION_BTN} text-secondary-2",
                        title: "添加终端",
                        aria_label: "添加终端",
                        onclick: move |_| {
                            push_new_session(sessions, active_id, next_id);
                        },
                        Icon {
                            icon: LdPlus,
                            width: 14,
                            height: 14,
                            fill: "currentColor",
                        }
                    }
                    {
                        let list = sessions();
                        let can_close = list.len() > 1;
                        if let Some(id) = active_id() {
                            if can_close {
                                rsx! {
                                    button {
                                        r#type: "button",
                                        class: "{TERMINAL_SESSION_BTN} {TERMINAL_SESSION_CLOSE}",
                                        title: "关闭当前终端",
                                        aria_label: "关闭当前终端",
                                        onclick: move |_| {
                                            let mut next_focus = None;
                                            sessions.with_mut(|list| {
                                                if let Some(idx) = list.iter().position(|s| s.id == id) {
                                                    list[idx].request_exit();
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
                                        Icon {
                                            icon: LdX,
                                            width: 14,
                                            height: 14,
                                            fill: "currentColor",
                                        }
                                    }
                                }
                            } else {
                                rsx! {}
                            }
                        } else {
                            rsx! {}
                        }
                    }
                }
            }
        }
    }
}

/// 终端快照桥：`DesktopTerminal` 挂载后把「读当前会话尾部」的回调登记到这里，
/// 供 chat 层在发送请求时附带给 Agent 工具 `read_terminal_error` 使用。
/// 终端面板未挂载时返回 `None`（如 Web 端或从未打开过终端）。
///
/// 回调里不能碰 Dioxus 运行时（调用方可能在任意上下文），因此登记的是
/// 组件侧写入的全局快照镜像，而不是信号本身。
static SCROLLBACK_MIRROR: OnceLock<std::sync::Mutex<Option<String>>> = OnceLock::new();

fn scrollback_mirror() -> &'static std::sync::Mutex<Option<String>> {
    SCROLLBACK_MIRROR.get_or_init(|| std::sync::Mutex::new(None))
}

/// 读取集成终端当前会话的尾部原文（可能含 ANSI）。
/// 供 chat 层附带终端快照；从未渲染终端时返回 `None`。
pub fn read_active_terminal_tail() -> Option<String> {
    scrollback_mirror().lock().ok().and_then(|s| s.clone())
}

/// 截取字节缓冲区尾部 `max_bytes`，按行边界对齐（丢弃首行残片）。
fn tail_bytes(buf: &[u8], max_bytes: usize) -> String {
    if buf.is_empty() {
        return String::new();
    }
    let start = buf.len().saturating_sub(max_bytes);
    let start = if start == 0 {
        0
    } else {
        buf[start..]
            .iter()
            .position(|b| *b == b'\n')
            .map(|rel| start + rel + 1)
            .unwrap_or(start)
    };
    String::from_utf8_lossy(&buf[start..]).into_owned()
}

// ---------- Agent 命令在集成终端里执行 ----------

/// Agent 专用会话名（会话 rail 上显示，不挂交互式 shell）。
const AGENT_SESSION_NAME: &str = "Agent";
/// Agent 命令输出回传模型的上限（字符）。
const AGENT_CAPTURE_MAX_CHARS: usize = 60_000;
/// Windows 临时 .cmd 脚本序号（文件名去重）。
static AGENT_CMD_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// 当前 / 最近一次 Agent 终端命令的输出镜像。
#[derive(Default)]
struct AgentTerminalLog {
    /// 每条命令自增；面板据此判断要清空并重建 Agent 会话。
    serial: u64,
    running: bool,
    bytes: Vec<u8>,
}

fn agent_terminal_log() -> &'static Mutex<AgentTerminalLog> {
    static LOG: OnceLock<Mutex<AgentTerminalLog>> = OnceLock::new();
    LOG.get_or_init(|| Mutex::new(AgentTerminalLog::default()))
}

fn agent_log_begin(command: &str) {
    let Ok(mut g) = agent_terminal_log().lock() else {
        return;
    };
    g.serial = g.serial.wrapping_add(1);
    g.running = true;
    g.bytes.clear();
    let header = format!(
        "\r\n\x1b[90m[Agent]\x1b[0m \x1b[36m{}\x1b[0m\r\n",
        command.replace('\n', "\r\n")
    );
    g.bytes.extend_from_slice(header.as_bytes());
}

fn agent_log_append(chunk: &[u8]) {
    if let Ok(mut g) = agent_terminal_log().lock() {
        append_pty_scrollback(&mut g.bytes, chunk);
    }
}

fn agent_log_end(exit_code: i32) {
    if let Ok(mut g) = agent_terminal_log().lock() {
        g.running = false;
        let tail = format!("\r\n\x1b[90m[exit {exit_code}]\x1b[0m\r\n");
        append_pty_scrollback(&mut g.bytes, tail.as_bytes());
    }
}

/// 读取 `(serial, 当前字节长度)`，供面板轮询判断是否有新输出。
fn agent_log_stat() -> (u64, usize) {
    agent_terminal_log()
        .lock()
        .map(|g| (g.serial, g.bytes.len()))
        .unwrap_or((0, 0))
}

fn agent_log_bytes_from(offset: usize) -> Vec<u8> {
    match agent_terminal_log().lock() {
        Ok(g) if offset < g.bytes.len() => g.bytes[offset..].to_vec(),
        _ => Vec::new(),
    }
}

/// core 请求在集成终端执行一条命令：实时镜像到「Agent」会话，结束后回传结果。
///
/// 用独立 PTY 跑命令（而不是写进用户正在输入的 shell），这样能准确拿到退出码，
/// 也不会把用户敲了一半的命令行搅乱；输出仍显示在终端面板里。
pub fn exec_in_terminal(id: i64, command: String, cwd: String, timeout_sec: u64) {
    agent_log_begin(&command);
    // 这个函数可能从 core 的事件泵线程被调用（不是 Dioxus 运行时上下文），
    // 所以只做纯 tokio 任务，不碰 Dioxus 的 spawn / eval；面板靠轮询全局日志显示。
    let Ok(handle) = tokio::runtime::Handle::try_current() else {
        shared::terminal_result(
            id,
            -1,
            "错误: 没有可用的异步运行时，无法在集成终端执行命令。",
        );
        return;
    };
    handle.spawn(async move {
        let run_cmd = command.clone();
        let run_cwd = cwd.clone();
        let outcome = tokio::task::spawn_blocking(move || {
            run_command_in_pty(&run_cwd, &run_cmd, timeout_sec)
        })
        .await;
        let (exit_code, output) = match outcome {
            Ok(Ok(v)) => v,
            Ok(Err(e)) => (-1, format!("错误: {e}")),
            Err(e) => (-1, format!("错误: 终端执行任务失败: {e}")),
        };
        agent_log_end(exit_code);
        shared::terminal_result(id, exit_code, &output);
    });
}

/// 在独立 PTY 里跑一条命令：输出实时写入 Agent 镜像，返回 `(exit_code, 去 ANSI 的文本)`。
fn run_command_in_pty(
    cwd: &str,
    command: &str,
    timeout_sec: u64,
) -> Result<(i32, String), String> {
    let pty_system = native_pty_system();
    let pair = pty_system
        .openpty(PtySize {
            rows: 40,
            cols: 200,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|e| format!("打开 PTY 失败：{e}"))?;

    let (mut cmd, script) = agent_shell_command(command);
    let dir = if cwd.trim().is_empty() {
        shell_initial_cwd()
    } else {
        let path = normalize_cwd(std::path::Path::new(cwd.trim()));
        if path.is_dir() {
            Some(path)
        } else {
            shell_initial_cwd()
        }
    };
    if let Some(dir) = dir {
        cmd.cwd(dir);
    }

    let mut child = pair
        .slave
        .spawn_command(cmd)
        .map_err(|e| format!("启动命令失败：{e}"))?;
    let mut reader = pair
        .master
        .try_clone_reader()
        .map_err(|e| format!("克隆 PTY reader 失败：{e}"))?;
    // 关掉 stdin 并释放 slave，让命令退出后 reader 立刻看到 EOF。
    drop(pair.master.take_writer().ok());
    drop(pair.slave);
    let _master = pair.master;

    let capture = Arc::new(Mutex::new(Vec::<u8>::new()));
    let capture_for_thread = Arc::clone(&capture);
    thread::Builder::new()
        .name("ac-agent-pty".into())
        .spawn(move || {
            let mut buf = [0u8; 4096];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        let chunk = &buf[..n];
                        if let Ok(mut g) = capture_for_thread.lock() {
                            g.extend_from_slice(chunk);
                        }
                        agent_log_append(chunk);
                    }
                    Err(_) => break,
                }
            }
        })
        .map_err(|e| format!("启动终端读线程失败：{e}"))?;

    let deadline =
        std::time::Instant::now() + std::time::Duration::from_secs(timeout_sec.clamp(1, 600));
    let mut timed_out = false;
    let mut exit_code = -1;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                exit_code = status.exit_code() as i32;
                break;
            }
            Ok(None) => {}
            Err(_) => break,
        }
        if std::time::Instant::now() >= deadline {
            timed_out = true;
            let _ = child.kill();
            let _ = child.wait();
            break;
        }
        thread::sleep(std::time::Duration::from_millis(50));
    }
    // 等 reader 把管道里剩余的输出读完。
    thread::sleep(std::time::Duration::from_millis(150));

    let raw = capture.lock().map(|g| g.clone()).unwrap_or_default();
    if let Some(path) = script {
        let _ = std::fs::remove_file(path);
    }
    let mut text = strip_ansi_text(&raw);
    if text.chars().count() > AGENT_CAPTURE_MAX_CHARS {
        let skip = text.chars().count() - AGENT_CAPTURE_MAX_CHARS;
        text = text.chars().skip(skip).collect();
    }
    if timed_out {
        return Ok((
            -1,
            format!("错误: 命令超时（{timeout_sec} 秒），已在终端中终止。\n{text}"),
        ));
    }
    Ok((exit_code, text))
}

/// Agent 命令用的 shell：与集成终端一致（Windows 用 COMSPEC，POSIX 用 $SHELL）。
///
/// Windows 上把命令写进临时 `.cmd` 再执行：CreateProcess 的参数转义规则（反斜杠转义）
/// 与 cmd.exe 的引号规则不一致，直接传 `git commit -m "..."` 这类命令会被弄坏。
fn agent_shell_command(command: &str) -> (CommandBuilder, Option<std::path::PathBuf>) {
    if cfg!(windows) {
        let shell = std::env::var("COMSPEC").unwrap_or_else(|_| "cmd.exe".to_string());
        let mut cmd = CommandBuilder::new(shell);
        // /D 关闭 AutoRun（避免注入用户初始化命令），/S 简化引号处理，/C 执行后退出。
        cmd.arg("/D");
        cmd.arg("/S");
        cmd.arg("/C");
        let seq = AGENT_CMD_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "pusa-agent-{}-{seq}.cmd",
            std::process::id()
        ));
        let body = format!("@echo off\r\n{command}\r\n");
        if std::fs::write(&path, body).is_ok() {
            cmd.arg(&path);
            return (cmd, Some(path));
        }
        // 落盘失败就退回直接执行（带引号的参数可能不完美，但命令能跑）。
        cmd.arg(command);
        (cmd, None)
    } else {
        let mut cmd = CommandBuilder::new(default_shell());
        cmd.arg("-lc");
        cmd.arg(command);
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        cmd.env("PATH", shared::tools::file::enriched_path());
        (cmd, None)
    }
}

/// 去掉 ANSI 控制序列与 `\r`，得到回灌模型的纯文本（保留 `\n`）。
fn strip_ansi_text(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            match chars.next() {
                // CSI：直到终止字节（@..~）。
                Some('[') => {
                    for c2 in chars.by_ref() {
                        if ('@'..='~').contains(&c2) {
                            break;
                        }
                    }
                }
                // OSC：直到 BEL 或 ESC \。
                Some(']') => {
                    while let Some(c2) = chars.next() {
                        if c2 == '\x07' {
                            break;
                        }
                        if c2 == '\x1b' {
                            let _ = chars.next();
                            break;
                        }
                    }
                }
                _ => {}
            }
            continue;
        }
        if c == '\r' {
            continue;
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{
        append_pty_scrollback, strip_ansi_text, tail_bytes, MAX_SCROLLBACK_BYTES,
    };

    #[test]
    fn strip_ansi_drops_color_and_cr() {
        let raw = b"\x1b[32mok\x1b[0m\r\nplain\r\n";
        assert_eq!(strip_ansi_text(raw), "ok\nplain\n");
    }

    #[test]
    fn tail_bytes_aligns_to_line_start() {
        let buf = b"aaaa\nbbbb\ncccc\n".to_vec();
        assert_eq!(tail_bytes(&buf, 6), "cccc\n");
        assert_eq!(tail_bytes(&buf, 1000), "aaaa\nbbbb\ncccc\n");
        assert_eq!(tail_bytes(&[], 10), "");
    }

    #[test]
    fn clear_sequence_is_kept_for_xterm() {
        let mut buf = b"old output\n".to_vec();
        append_pty_scrollback(&mut buf, b"keep\x1b[2Jfresh");
        // 清屏序列原样保留，由 xterm 自己解释（与 VSCode 一致）。
        assert_eq!(buf, b"old output\nkeep\x1b[2Jfresh".to_vec());
    }

    #[test]
    fn normal_append_keeps_ansi() {
        let mut buf = Vec::new();
        append_pty_scrollback(&mut buf, b"\x1b[31mred\x1b[0m");
        assert_eq!(buf, b"\x1b[31mred\x1b[0m".to_vec());
    }

    #[test]
    fn keeps_multibyte_bytes_intact() {
        let mut buf = Vec::new();
        append_pty_scrollback(&mut buf, "中文输出".as_bytes());
        assert_eq!(String::from_utf8(buf).unwrap(), "中文输出");
    }

    #[test]
    fn trims_at_line_boundary_when_over_limit() {
        let mut buf = Vec::new();
        append_pty_scrollback(&mut buf, &b"x\n".repeat(MAX_SCROLLBACK_BYTES / 2 + 10));
        assert!(buf.len() <= MAX_SCROLLBACK_BYTES);
        assert_eq!(buf.first().copied(), Some(b'x'));
    }
}
