//! xterm.js 桥：桌面端（本机 PTY）与 Web 端（服务端 PTY over WebSocket）共用。
//!
//! 桥只负责「浏览器里的 xterm 实例 ↔ Rust 通道」：键盘输入、resize、选区都通过
//! `dioxus.send` 回传，Rust 侧再把输入投递给真正的 PTY（本机或远端）。

use dioxus::prelude::*;
use serde::Deserialize;

///  bump 后强制重装 xterm 桥（选区 / Add to Pusa / 主题等）。
pub const XTERM_BRIDGE_VERSION: u32 = 13;

pub const XTERM_CSS: Asset = asset!("/assets/terminal/xterm.css");
pub const XTERM_JS: Asset = asset!("/assets/terminal/xterm.js");
pub const XTERM_FIT_JS: Asset = asset!("/assets/terminal/addon-fit.js");
pub const XTERM_WEBGL_JS: Asset = asset!("/assets/terminal/addon-webgl.js");
pub const XTERM_UNICODE11_JS: Asset = asset!("/assets/terminal/addon-unicode11.js");

/// 桥回传事件（`kind` 区分 data / resize / ready / error）。
#[derive(Debug, Deserialize)]
pub struct TermBridgeEvent {
    pub kind: String,
    #[serde(default)]
    pub data: String,
    #[serde(default)]
    pub cols: u16,
    #[serde(default)]
    pub rows: u16,
}

pub fn xterm_js_call(expr: &str) {
    let _ = document::eval(&format!(
        r#"(() => {{ try {{ {expr} }} catch (_) {{}} }})()"#
    ));
}

/// 原始字节直送 xterm：由 JS 侧转成 Uint8Array，xterm 内部按 UTF-8 解码，
/// 避免跨 chunk 切断多字节字符产生 U+FFFD。
pub fn xterm_write_bytes(data: &[u8]) {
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
pub fn xterm_reset(scrollback: &[u8]) {
    let text = String::from_utf8_lossy(scrollback);
    let payload = serde_json::to_string(text.as_ref()).unwrap_or_else(|_| "\"\"".into());
    xterm_js_call(&format!(
        "window.__acXterm && window.__acXterm.reset({payload})"
    ));
}

pub fn xterm_focus() {
    xterm_js_call("window.__acXterm && window.__acXterm.focus()");
}

pub fn xterm_fit() {
    xterm_js_call("window.__acXterm && window.__acXterm.fit()");
}

pub fn xterm_ensure() {
    xterm_js_call("window.__acXtermEnsure && window.__acXtermEnsure()");
}

/// 生成安装脚本：加载 xterm 资产、创建实例、绑定输入/resize/选区回调。
pub fn install_xterm_bridge_js(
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
