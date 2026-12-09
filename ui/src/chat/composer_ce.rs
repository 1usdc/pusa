//! 单 contenteditable 输入区：打字留在 DOM，Rust 只在插/删 chip 与提交时同步。

use dioxus::document;
use serde::{Deserialize, Serialize};

use super::attachments::ChatPendingAttachment;

pub const COMPOSER_ROOT_MAIN: &str = "main";
pub const COMPOSER_ROOT_EDIT: &str = "edit";

/// 长期挂起的 JS 桥：事件委托 + MutationObserver，经 `dioxus.send` 回传。
pub const INSTALL_BRIDGE_JS: &str = r#"(async () => {
  const esc = (s) => String(s ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');

  const FOLDER_SVG = '<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/></svg>';
  const FILE_SVG = '<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/></svg>';
  const X_SVG = '<svg xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>';

  let suppress = 0;
  const withSuppress = (fn) => {
    suppress++;
    try { return fn(); } finally { suppress--; }
  };

  const rootEl = (id) => document.querySelector('[data-ac-composer="' + id + '"]');

  const isSendable = (el) => {
    if (!el) return false;
    if (el.querySelector('[data-ac-attach-id]')) return true;
    const t = (el.innerText || '').replace(/\u200b/g, '').replace(/\u00a0/g, ' ').trim();
    return t.length > 0;
  };

  const syncEmptyClass = (el) => {
    if (!el) return;
    // 只看可见文案 / chip；勿用 childNodes.length===0（空 Text 节点会误判）。
    const empty =
      !isSendable(el) &&
      !(el.innerText || '').replace(/\u200b/g, '').replace(/\u00a0/g, ' ').trim();
    el.classList.toggle('is-empty', empty);
  };

  const emit = (msg) => {
    try { dioxus.send(msg); } catch (_) {}
  };

  const serialize = (id) => {
    const el = rootEl(id);
    if (!el) return { text: '', attach_ids: [], parts: [] };
    const parts = [];
    let textBuf = '';
    const flushText = () => {
      const t = (textBuf || '').replace(/\u200b/g, '');
      textBuf = '';
      if (t) parts.push({ kind: 'text', text: t, id: 0 });
    };
    const walk = (node, inRoot) => {
      if (node.nodeType === 3) {
        textBuf += node.nodeValue || '';
        return;
      }
      if (node.nodeType !== 1) return;
      const tag = node.tagName;
      if (node.hasAttribute && node.hasAttribute('data-ac-attach-id')) {
        const aid = Number(node.getAttribute('data-ac-attach-id'));
        flushText();
        if (!Number.isNaN(aid)) parts.push({ kind: 'attach', text: '', id: aid });
        return;
      }
      if (tag === 'BR') {
        textBuf += '\n';
        return;
      }
      if ((tag === 'DIV' || tag === 'P') && !inRoot) {
        if (textBuf.length > 0 && !textBuf.endsWith('\n')) textBuf += '\n';
      }
      const kids = node.childNodes;
      for (let i = 0; i < kids.length; i++) walk(kids[i], false);
      if ((tag === 'DIV' || tag === 'P') && !inRoot) {
        if (textBuf.length > 0 && !textBuf.endsWith('\n')) textBuf += '\n';
      }
    };
    walk(el, true);
    flushText();
    const attach_ids = parts.filter((p) => p.kind === 'attach').map((p) => p.id);
    const text = parts.filter((p) => p.kind === 'text').map((p) => p.text).join('');
    return { text, attach_ids, parts };
  };

  const closestChip = (node, root) => {
    if (!node || !root) return null;
    const el = node.nodeType === 1 ? node : node.parentElement;
    if (!el || !el.closest) return null;
    const chip = el.closest('[data-ac-attach-id]');
    return chip && root.contains(chip) ? chip : null;
  };

  const placeCaretInText = (textNode, offset) => {
    const sel = window.getSelection();
    if (!sel || !textNode) return;
    const range = document.createRange();
    const len = (textNode.nodeValue || '').length;
    const o = Math.max(0, Math.min(offset, len));
    range.setStart(textNode, o);
    range.collapse(true);
    sel.removeAllRanges();
    sel.addRange(range);
  };

  const isZwsOnlyText = (n) =>
    !!(n && n.nodeType === 3 && !(n.nodeValue || '').replace(/\u200b/g, '').length);

  /** 若 caret 紧贴某 chip 右侧（中间只有 ZWS），返回该 chip。 */
  const chipLeftOfCaret = (node, offset) => {
    if (!node) return null;
    if (node.nodeType === 3) {
      const visibleBefore = (node.nodeValue || '').slice(0, offset).replace(/\u200b/g, '');
      if (visibleBefore.length > 0) return null;
      let n = node.previousSibling;
      while (isZwsOnlyText(n)) n = n.previousSibling;
      if (n && n.nodeType === 1 && n.hasAttribute && n.hasAttribute('data-ac-attach-id')) return n;
      return null;
    }
    if (node.nodeType === 1) {
      let i = offset - 1;
      while (i >= 0 && isZwsOnlyText(node.childNodes[i])) i--;
      const n = i >= 0 ? node.childNodes[i] : null;
      if (n && n.nodeType === 1 && n.hasAttribute && n.hasAttribute('data-ac-attach-id')) return n;
    }
    return null;
  };

  /** 若 caret 紧贴某 chip 左侧（中间只有 ZWS），返回该 chip。 */
  const chipRightOfCaret = (node, offset) => {
    if (!node) return null;
    if (node.nodeType === 3) {
      const visibleAfter = (node.nodeValue || '').slice(offset).replace(/\u200b/g, '');
      if (visibleAfter.length > 0) return null;
      let n = node.nextSibling;
      while (isZwsOnlyText(n)) n = n.nextSibling;
      if (n && n.nodeType === 1 && n.hasAttribute && n.hasAttribute('data-ac-attach-id')) return n;
      return null;
    }
    if (node.nodeType === 1) {
      let i = offset;
      while (i < node.childNodes.length && isZwsOnlyText(node.childNodes[i])) i++;
      const n = node.childNodes[i];
      if (n && n.nodeType === 1 && n.hasAttribute && n.hasAttribute('data-ac-attach-id')) return n;
    }
    return null;
  };

  const placeCaretAfter = (node) => {
    if (!node) return;
    let next = node.nextSibling;
    if (!next || next.nodeType !== 3) {
      next = document.createTextNode('\u200b');
      if (node.parentNode) node.parentNode.insertBefore(next, node.nextSibling);
    }
    // 落到锚点文本末尾，避免停在 ZWS 中间造成「多按一次」
    placeCaretInText(next, (next.nodeValue || '').length);
  };

  const placeCaretBefore = (node) => {
    if (!node) return;
    let prev = node.previousSibling;
    if (!prev || prev.nodeType !== 3) {
      prev = document.createTextNode('\u200b');
      if (node.parentNode) node.parentNode.insertBefore(prev, node);
    }
    // 落到锚点末尾（紧贴 chip 左侧）；再按 ← 由方向键逻辑跳入正文
    placeCaretInText(prev, (prev.nodeValue || '').length);
  };

  /** 去掉 chip 前多余换行 / 空块，避免删光左侧文字后标签掉到下一行。 */
  const normalizeAroundChips = (el) => {
    if (!el) return;
    withSuppress(() => {
      const chips = [];
      for (let i = 0; i < el.childNodes.length; i++) {
        const n = el.childNodes[i];
        if (n.nodeType === 1 && n.hasAttribute && n.hasAttribute('data-ac-attach-id')) chips.push(n);
      }
      for (let c = 0; c < chips.length; c++) {
        const chip = chips[c];
        let prev = chip.previousSibling;
        while (prev && prev.nodeType === 1 && prev.tagName === 'BR') {
          const p = prev.previousSibling;
          prev.remove();
          prev = p;
        }
        while (
          prev &&
          prev.nodeType === 1 &&
          (prev.tagName === 'DIV' || prev.tagName === 'P')
        ) {
          const onlyEmpty =
            prev.childNodes.length === 0 ||
            (prev.childNodes.length === 1 &&
              (prev.firstChild.tagName === 'BR' || isZwsOnlyText(prev.firstChild)));
          if (!onlyEmpty) break;
          const p = prev.previousSibling;
          prev.remove();
          prev = p;
        }
        if (prev && prev.nodeType === 3) {
          const raw = prev.nodeValue || '';
          const visible = raw.replace(/\u200b/g, '').replace(/\u00a0/g, ' ');
          // 仅空白/换行：收成单个 ZWS，防止 pre-wrap 把 chip 顶到下一行
          if (!visible.replace(/[\n\r\t ]/g, '')) {
            if (raw !== '\u200b') prev.nodeValue = '\u200b';
          } else if (/[\n\r]$/.test(visible) && !visible.replace(/[\n\r\t ]/g, '')) {
            prev.nodeValue = '\u200b';
          }
        }
      }
      // 根下直接挂着的空 DIV/P（浏览器删字时常见）拆掉
      for (let i = el.childNodes.length - 1; i >= 0; i--) {
        const n = el.childNodes[i];
        if (n.nodeType !== 1 || (n.tagName !== 'DIV' && n.tagName !== 'P')) continue;
        if (n.querySelector && n.querySelector('[data-ac-attach-id]')) continue;
        const empty =
          n.childNodes.length === 0 ||
          (n.childNodes.length === 1 &&
            (n.firstChild.tagName === 'BR' || isZwsOnlyText(n.firstChild)));
        if (empty) n.remove();
      }
    });
  };

  /** 保证 chip 两侧与相邻 chip 之间都有可落点的零宽文本节点。 */
  const ensureChipAnchors = (el) => {
    if (!el) return;
    normalizeAroundChips(el);
    const direct = [];
    for (let i = 0; i < el.childNodes.length; i++) {
      const n = el.childNodes[i];
      if (n.nodeType === 1 && n.hasAttribute && n.hasAttribute('data-ac-attach-id')) direct.push(n);
    }
    if (direct.length === 0) {
      if (!el.firstChild) el.appendChild(document.createTextNode(''));
      return;
    }
    if (!direct[0].previousSibling || direct[0].previousSibling.nodeType !== 3) {
      el.insertBefore(document.createTextNode('\u200b'), direct[0]);
    } else if (isZwsOnlyText(direct[0].previousSibling)) {
      // 合并前导纯 ZWS/空白为单个锚点
      const prev = direct[0].previousSibling;
      if ((prev.nodeValue || '') !== '\u200b') prev.nodeValue = '\u200b';
    }
    for (let i = 0; i < direct.length; i++) {
      const chip = direct[i];
      const next = chip.nextSibling;
      if (!next) {
        el.appendChild(document.createTextNode('\u200b'));
      } else if (next.nodeType === 1 && next.hasAttribute && next.hasAttribute('data-ac-attach-id')) {
        el.insertBefore(document.createTextNode('\u200b'), next);
      } else if (next.nodeType !== 3) {
        el.insertBefore(document.createTextNode('\u200b'), next);
      }
    }
  };

  /** 把误嵌套进其它 chip 的 chip 提升为兄弟节点。 */
  const flattenNestedChips = (el) => {
    if (!el) return;
    let guard = 0;
    while (guard++ < 32) {
      const nested = el.querySelector('[data-ac-attach-id] [data-ac-attach-id]');
      if (!nested) break;
      let outer = nested.parentElement;
      while (outer && outer !== el && !(outer.hasAttribute && outer.hasAttribute('data-ac-attach-id'))) {
        outer = outer.parentElement;
      }
      if (!outer || outer === el) break;
      const zws = document.createTextNode('\u200b');
      if (outer.nextSibling) {
        outer.parentNode.insertBefore(nested, outer.nextSibling);
        outer.parentNode.insertBefore(zws, nested.nextSibling);
      } else {
        outer.parentNode.appendChild(nested);
        outer.parentNode.appendChild(zws);
      }
    }
  };

  const sanitizeCaret = (el) => {
    if (!el) return;
    const sel = window.getSelection();
    if (!sel || sel.rangeCount === 0 || !sel.isCollapsed) return;
    if (!el.contains(sel.anchorNode)) return;
    const chip = closestChip(sel.anchorNode, el);
    if (!chip) return;
    // 选区落在 chip 内：挪到 chip 后的锚点文本
    placeCaretAfter(chip);
  };

  /** 各 composer 上次落在内部的选区；失焦后「添加到聊天」仍插到原 caret。挂 window 以免桥重装丢记录。 */
  if (!window.__acComposerLastCaret) window.__acComposerLastCaret = Object.create(null);
  const lastCaret = window.__acComposerLastCaret;

  const saveCaret = (el) => {
    if (!el) return;
    const id = el.getAttribute('data-ac-composer');
    if (!id) return;
    const sel = window.getSelection();
    if (!sel || sel.rangeCount === 0 || !sel.anchorNode) return;
    if (sel.anchorNode !== el && !el.contains(sel.anchorNode)) return;
    try {
      lastCaret[id] = sel.getRangeAt(0).cloneRange();
    } catch (_) {}
  };

  const rangeForInsert = (el) => {
    if (!el) return null;
    const sel = window.getSelection();
    if (sel && sel.rangeCount > 0 && sel.anchorNode &&
        (sel.anchorNode === el || el.contains(sel.anchorNode))) {
      try { return sel.getRangeAt(0).cloneRange(); } catch (_) {}
    }
    const id = el.getAttribute('data-ac-composer');
    const saved = id ? lastCaret[id] : null;
    if (!saved) return null;
    try {
      const ca = saved.commonAncestorContainer;
      if (ca && (ca === el || el.contains(ca))) return saved.cloneRange();
    } catch (_) {}
    return null;
  };

  const insertChip = (id, html) => {
    const el = rootEl(id);
    if (!el) return false;
    // 先记下 caret：focus() 可能把选区挪走；失焦时用 lastCaret。
    const range = rangeForInsert(el);
    return withSuppress(() => {
      el.focus();
      const wrap = document.createElement('div');
      wrap.innerHTML = html;
      const chip = wrap.firstElementChild;
      if (!chip) return false;
      chip.setAttribute('contenteditable', 'false');
      chip.setAttribute('draggable', 'false');

      flattenNestedChips(el);
      ensureChipAnchors(el);

      let placed = false;
      if (range) {
        try {
          const sel = window.getSelection();
          if (sel) {
            sel.removeAllRanges();
            sel.addRange(range);
          }
          const live = (sel && sel.rangeCount > 0) ? sel.getRangeAt(0) : range;
          const inside = closestChip(live.startContainer, el);
          if (inside) {
            if (inside.nextSibling) inside.parentNode.insertBefore(chip, inside.nextSibling);
            else inside.parentNode.appendChild(chip);
          } else {
            live.collapse(true);
            live.insertNode(chip);
          }
          placed = !!chip.parentNode;
        } catch (_) {
          placed = false;
        }
      }
      if (!placed) {
        el.appendChild(chip);
      }

      flattenNestedChips(el);
      ensureChipAnchors(el);
      // 紧挨 chip 后插入 ZWS 锚点再落 caret，避免落到后续正文末尾。
      const zws = document.createTextNode('\u200b');
      if (chip.parentNode) chip.parentNode.insertBefore(zws, chip.nextSibling);
      placeCaretInText(zws, (zws.nodeValue || '').length);
      saveCaret(el);
      syncEmptyClass(el);
      return isSendable(el);
    });
  };

  const insertText = (id, text) => {
    const el = rootEl(id);
    if (!el || !text) return false;
    el.focus();
    return withSuppress(() => {
      let ok = false;
      try { ok = document.execCommand('insertText', false, text); } catch (_) {}
      if (!ok) {
        const sel = window.getSelection();
        if (sel && sel.rangeCount > 0 && el.contains(sel.anchorNode)) {
          const range = sel.getRangeAt(0);
          range.deleteContents();
          range.insertNode(document.createTextNode(text));
          range.collapse(false);
          sel.removeAllRanges();
          sel.addRange(range);
        } else {
          el.appendChild(document.createTextNode(text));
        }
      }
      syncEmptyClass(el);
      return isSendable(el);
    });
  };

  /**
   * 软换行（Shift+Enter）：在 caret 处插 `<br>` + ZWS。
   * 末尾只插 `<br>` 时浏览器不产生新行高，必须跟一个零宽文本节点撑开空行。
   */
  const insertLineBreak = (id) => {
    const el = rootEl(id);
    if (!el) return false;
    el.focus();
    return withSuppress(() => {
      const sel = window.getSelection();
      if (!sel) return false;
      let range;
      if (sel.rangeCount > 0 && el.contains(sel.getRangeAt(0).commonAncestorContainer)) {
        range = sel.getRangeAt(0).cloneRange();
      } else {
        range = document.createRange();
        range.selectNodeContents(el);
        range.collapse(false);
      }
      range.deleteContents();
      const zws = document.createTextNode('\u200b');
      const frag = document.createDocumentFragment();
      frag.appendChild(document.createElement('br'));
      frag.appendChild(zws);
      range.insertNode(frag);
      placeCaretInText(zws, (zws.nodeValue || '').length);
      saveCaret(el);
      syncEmptyClass(el);
      return isSendable(el);
    });
  };

  const clear = (id) => {
    const el = rootEl(id);
    if (!el) return false;
    delete lastCaret[id];
    if (window.__acComposerLastTake) delete window.__acComposerLastTake[id];
    return withSuppress(() => {
      // 逐个移除，避免部分 WebView 上 innerHTML='' 后仍绘出旧层。
      while (el.firstChild) el.removeChild(el.firstChild);
      el.textContent = '';
      el.classList.add('is-empty');
      return true;
    });
  };

  if (!window.__acComposerLastTake) window.__acComposerLastTake = Object.create(null);

  /**
   * 原子「取走」：同一个 JS tick 里读快照 + 清空 DOM。
   * 发送走这里，避免「序列化」「清空」两次异步 eval 之间的时序丢失导致输入框残留旧内容。
   */
  const take = (id) => {
    const el = rootEl(id);
    if (!el) return { text: '', attach_ids: [], parts: [] };
    const snap = serialize(id);
    if (isSendable(el)) window.__acComposerLastTake[id] = el.innerHTML;
    delete lastCaret[id];
    withSuppress(() => {
      while (el.firstChild) el.removeChild(el.firstChild);
      el.textContent = '';
      el.classList.add('is-empty');
    });
    return snap;
  };

  /** 前置校验拦下发送时，把刚取走的内容放回（仅当输入区仍为空，避免覆盖用户新输入）。 */
  const restoreTake = (id) => {
    const el = rootEl(id);
    const html = window.__acComposerLastTake[id];
    if (!el || html == null) return false;
    delete window.__acComposerLastTake[id];
    if (isSendable(el)) return false;
    return withSuppress(() => {
      el.innerHTML = html;
      flattenNestedChips(el);
      ensureChipAnchors(el);
      syncEmptyClass(el);
      focusEnd(id);
      return true;
    });
  };

  const setHtml = (id, html) => {
    const el = rootEl(id);
    if (!el) return false;
    delete lastCaret[id];
    return withSuppress(() => {
      el.innerHTML = html || '';
      flattenNestedChips(el);
      ensureChipAnchors(el);
      syncEmptyClass(el);
      return isSendable(el);
    });
  };

  const focusEnd = (id) => {
    const el = rootEl(id);
    if (!el) return;
    el.focus();
    ensureChipAnchors(el);
    const last = el.lastChild;
    if (last && last.nodeType === 3) {
      placeCaretInText(last, (last.nodeValue || '').length);
      return;
    }
    if (last && last.nodeType === 1 && last.hasAttribute && last.hasAttribute('data-ac-attach-id')) {
      placeCaretAfter(last);
      return;
    }
    const range = document.createRange();
    range.selectNodeContents(el);
    range.collapse(false);
    const sel = window.getSelection();
    if (!sel) return;
    sel.removeAllRanges();
    sel.addRange(range);
  };

  const focusStart = (id) => {
    const el = rootEl(id);
    if (!el) return;
    el.focus();
    ensureChipAnchors(el);
    const first = el.firstChild;
    if (first && first.nodeType === 3) {
      placeCaretInText(first, 0);
      return;
    }
    if (first && first.nodeType === 1 && first.hasAttribute && first.hasAttribute('data-ac-attach-id')) {
      placeCaretBefore(first);
    }
  };

  /** 事件目标（可能是文本节点）所属的 composer 根；已禁用（contenteditable=false）视为无。 */
  const composerOf = (target) => {
    if (!target) return null;
    const base = target.nodeType === 3 ? target.parentElement : target;
    const el = base && base.closest ? base.closest('[data-ac-composer]') : null;
    if (!el || el.getAttribute('contenteditable') === 'false') return null;
    return el;
  };

  /** DataTransfer 是否携带文件（截图/图片/文件）：这类粘贴交给 attachments.rs 的钩子处理。 */
  const dtHasFiles = (dt) => {
    if (!dt) return false;
    try {
      if (dt.files && dt.files.length > 0) return true;
      if (dt.items) {
        for (let i = 0; i < dt.items.length; i++) {
          if (dt.items[i] && dt.items[i].kind === 'file') return true;
        }
      }
    } catch (_) {}
    return false;
  };

  const PLAIN_BLOCK_TAGS = new Set([
    'P', 'DIV', 'LI', 'TR', 'H1', 'H2', 'H3', 'H4', 'H5', 'H6', 'PRE', 'BLOCKQUOTE',
    'TABLE', 'THEAD', 'TBODY', 'TFOOT', 'UL', 'OL', 'DL', 'DT', 'DD', 'SECTION', 'ARTICLE',
    'HEADER', 'FOOTER', 'NAV', 'ASIDE', 'MAIN', 'FIGURE', 'FIGCAPTION', 'ADDRESS', 'HR', 'FORM', 'FIELDSET',
  ]);
  const PLAIN_SKIP_TAGS = new Set(['SCRIPT', 'STYLE', 'TEMPLATE', 'HEAD', 'NOSCRIPT', 'TITLE', 'META', 'LINK']);

  /**
   * 富文本 HTML → 纯文本：只保留文字，<br>/块级元素转成换行，表格单元格用 Tab 分隔。
   * 非 <pre> 内的空白按 HTML 渲染规则折叠，避免源码缩进变成多余空行/空格。
   */
  const htmlToPlainText = (html) => {
    let doc = null;
    try { doc = new DOMParser().parseFromString(String(html || ''), 'text/html'); } catch (_) {}
    if (!doc || !doc.body) return '';
    let out = '';
    let preDepth = 0;
    const walk = (node) => {
      if (node.nodeType === 3) {
        let t = (node.nodeValue || '').replace(/\u00a0/g, ' ');
        if (preDepth === 0) {
          t = t.replace(/[ \t\r\n\f]+/g, ' ');
          // 块起点/换行后的前导空白是源码缩进，丢掉
          if (out.length === 0 || out.endsWith('\n')) t = t.replace(/^ +/, '');
        }
        out += t;
        return;
      }
      if (node.nodeType !== 1) return;
      const tag = node.tagName;
      if (PLAIN_SKIP_TAGS.has(tag)) return;
      if (tag === 'BR') { out += '\n'; return; }
      const block = PLAIN_BLOCK_TAGS.has(tag);
      const breakLine = () => {
        out = out.replace(/[ \t]+$/, '');
        if (out.length > 0 && !out.endsWith('\n')) out += '\n';
      };
      if (block) breakLine();
      if (tag === 'PRE') preDepth++;
      const kids = node.childNodes;
      for (let i = 0; i < kids.length; i++) walk(kids[i]);
      if (tag === 'PRE') preDepth--;
      if (tag === 'TD' || tag === 'TH') out += '\t';
      if (block) breakLine();
    };
    walk(doc.body);
    return out;
  };

  /**
   * 从 DataTransfer 取纯文本：优先 text/plain（原样保留首尾空格，只统一换行），
   * 仅当没有 text/plain 时才从 text/html 提取文字，并把多余空行压到最多两个。
   */
  const dtPlainText = (dt) => {
    if (!dt) return '';
    let text = '';
    try { text = dt.getData('text/plain') || ''; } catch (_) {}
    if (text) return text.replace(/\r\n?/g, '\n');
    let html = '';
    try { html = dt.getData('text/html') || ''; } catch (_) {}
    if (!html) return '';
    return htmlToPlainText(html)
      .replace(/\r\n?/g, '\n')
      .replace(/\n{3,}/g, '\n\n')
      .replace(/^\n+|\n+$/g, '');
  };

  /**
   * 在当前 caret 处插入纯文本。caret 若落在 chip 内先挪到 chip 之后（与 sanitizeCaret 一致）。
   * 优先 execCommand('insertText')：进 undo 栈且浏览器自带 input 事件，文档级 input 监听即可回传 sendable；
   * 不可用时回退为 Range 插 TextNode（根节点是 white-space: pre-wrap，\n 可直接显示）并手动派发 input。
   */
  const insertPlainAtCaret = (el, text) => {
    if (!el || !text) return;
    ensureChipAnchors(el);
    const sel = window.getSelection();
    if (!sel || sel.rangeCount === 0 || !sel.anchorNode ||
        !(sel.anchorNode === el || el.contains(sel.anchorNode))) {
      focusEnd(el.getAttribute('data-ac-composer'));
    } else {
      const chip = closestChip(sel.anchorNode, el);
      if (chip) placeCaretAfter(chip);
    }
    let ok = false;
    try { ok = document.execCommand('insertText', false, text); } catch (_) { ok = false; }
    if (ok) {
      syncEmptyClass(el);
      return;
    }
    const s = window.getSelection();
    if (!s || s.rangeCount === 0) return;
    const range = s.getRangeAt(0);
    range.deleteContents();
    const tn = document.createTextNode(text);
    range.insertNode(tn);
    placeCaretInText(tn, (tn.nodeValue || '').length);
    saveCaret(el);
    syncEmptyClass(el);
    let ev = null;
    try { ev = new InputEvent('input', { bubbles: true, inputType: 'insertFromPaste', data: text }); }
    catch (_) { ev = new Event('input', { bubbles: true }); }
    el.dispatchEvent(ev);
  };

  /** 拖放落点 → Range（Chromium 用 caretRangeFromPoint，标准 API 为 caretPositionFromPoint）。 */
  const caretRangeAtPoint = (x, y) => {
    try {
      if (document.caretRangeFromPoint) return document.caretRangeFromPoint(x, y);
      if (document.caretPositionFromPoint) {
        const pos = document.caretPositionFromPoint(x, y);
        if (!pos || !pos.offsetNode) return null;
        const r = document.createRange();
        r.setStart(pos.offsetNode, pos.offset);
        r.collapse(true);
        return r;
      }
    } catch (_) {}
    return null;
  };

  const collectRemovedIds = (node, out) => {
    if (!node) return;
    if (node.nodeType === 1) {
      if (node.hasAttribute && node.hasAttribute('data-ac-attach-id')) {
        const aid = Number(node.getAttribute('data-ac-attach-id'));
        if (!Number.isNaN(aid)) out.push(aid);
      }
      const kids = node.querySelectorAll ? node.querySelectorAll('[data-ac-attach-id]') : [];
      for (let i = 0; i < kids.length; i++) {
        const aid = Number(kids[i].getAttribute('data-ac-attach-id'));
        if (!Number.isNaN(aid)) out.push(aid);
      }
    }
  };

  const observeRoot = (el) => {
    if (!el || el.__acCeObserved) return;
    el.__acCeObserved = true;
    const obs = new MutationObserver((mutations) => {
      if (suppress > 0) return;
      const removed = [];
      for (const m of mutations) {
        for (const n of m.removedNodes) collectRemovedIds(n, removed);
      }
      if (removed.length === 0) {
        syncEmptyClass(el);
        return;
      }
      const root = el.getAttribute('data-ac-composer');
      emit({
        kind: 'remove',
        root,
        ids: removed,
        sendable: isSendable(el),
      });
      syncEmptyClass(el);
    });
    obs.observe(el, { childList: true, subtree: true });
    el.__acCeObserver = obs;
  };

  const ensureObserved = () => {
    document.querySelectorAll('[data-ac-composer]').forEach(observeRoot);
  };

  if (window.__acComposerDocBound !== 10) {
    window.__acComposerDocBound = 10;

    // 粘贴统一转纯文本：网页/Word/IDE 复制来的 HTML、颜色、字体、链接、<div>/<br> 结构
    // 一律只保留文字。含文件（截图/图片）的粘贴不拦截，交给 attachments.rs 的 capture 钩子。
    // 这里 preventDefault 后浏览器不再触发 beforeinput(insertFromPaste)，不会与下面的兜底重复插入。
    document.addEventListener('paste', (e) => {
      const el = composerOf(e.target);
      if (!el) return;
      const dt = e.clipboardData;
      if (!dt || dtHasFiles(dt)) return;
      const text = dtPlainText(dt);
      // 即便取不到文字也阻止默认，避免 RTF 等其它格式以富文本形式落进编辑器
      e.preventDefault();
      if (!text) return;
      insertPlainAtCaret(el, text);
    }, true);

    // 拖放文本：contenteditable 默认会把外部拖入的 HTML 原样落进来，同样转纯文本。
    // 编辑器内部自己拖动选区（源已是纯文本）走默认行为，否则源文本不会被移走而重复。
    document.addEventListener('dragstart', (e) => {
      const el = composerOf(e.target);
      if (el) el.__acInternalDrag = true;
    }, true);
    document.addEventListener('dragend', () => {
      document.querySelectorAll('[data-ac-composer]').forEach((el) => { el.__acInternalDrag = false; });
    }, true);
    document.addEventListener('drop', (e) => {
      const el = composerOf(e.target);
      if (!el) return;
      if (el.__acInternalDrag) { el.__acInternalDrag = false; return; }
      const dt = e.dataTransfer;
      if (!dt || dtHasFiles(dt)) return;
      const text = dtPlainText(dt);
      e.preventDefault();
      if (!text) return;
      el.focus();
      const r = caretRangeAtPoint(e.clientX, e.clientY);
      const sel = window.getSelection();
      if (r && sel && el.contains(r.startContainer)) {
        sel.removeAllRanges();
        sel.addRange(r);
      } else {
        focusEnd(el.getAttribute('data-ac-composer'));
      }
      insertPlainAtCaret(el, text);
    }, true);

    // 兜底：若 paste/drop 事件被其它监听 stopPropagation 抢先，浏览器仍会在真正插入前
    // 触发 beforeinput；带 text/html 的富文本在这里改为纯文本。取消默认后再插入，
    // 用 setTimeout 跳出当前编辑动作，避免在 beforeinput 内调用 execCommand 被忽略。
    document.addEventListener('beforeinput', (e) => {
      if (e.inputType !== 'insertFromPaste' && e.inputType !== 'insertFromDrop') return;
      const el = composerOf(e.target);
      if (!el) return;
      const dt = e.dataTransfer;
      if (!dt || dtHasFiles(dt)) return;
      let types = [];
      try { types = Array.from(dt.types || []); } catch (_) {}
      // 只有纯文本时默认行为本来就是纯文本，不必干预
      if (types.indexOf('text/html') < 0) return;
      const text = dtPlainText(dt);
      e.preventDefault();
      if (!text) return;
      setTimeout(() => insertPlainAtCaret(el, text), 0);
    }, true);

    document.addEventListener('input', (e) => {
      const t = e.target;
      const el = t && t.closest ? t.closest('[data-ac-composer]') : null;
      if (!el) return;
      // 删光 chip 左侧字符后浏览器常留下 \n/<br>，把标签顶到下一行
      normalizeAroundChips(el);
      ensureChipAnchors(el);
      syncEmptyClass(el);
      emit({
        kind: 'input',
        root: el.getAttribute('data-ac-composer'),
        sendable: isSendable(el),
      });
    }, true);

    document.addEventListener('click', (e) => {
      const t = e.target;
      if (!t || !t.closest) return;
      const removeBtn = t.closest('[data-ac-chip-remove]');
      if (removeBtn) {
        const el = removeBtn.closest('[data-ac-composer]');
        if (!el) return;
        e.preventDefault();
        e.stopPropagation();
        const id = Number(removeBtn.getAttribute('data-ac-chip-remove'));
        const chip = el.querySelector('[data-ac-attach-id="' + id + '"]');
        withSuppress(() => { if (chip) chip.remove(); });
        ensureChipAnchors(el);
        emit({
          kind: 'remove',
          root: el.getAttribute('data-ac-composer'),
          ids: Number.isNaN(id) ? [] : [id],
          sendable: isSendable(el),
        });
        syncEmptyClass(el);
        return;
      }
      const chip = t.closest('[data-ac-attach-id]');
      if (chip) {
        const el = chip.closest('[data-ac-composer]');
        if (!el) return;
        // 点击 chip：激活或把光标放到 chip 后，绝不让 caret 进内部
        e.preventDefault();
        e.stopPropagation();
        if (chip.getAttribute('data-ac-activate') === '1') {
          emit({
            kind: 'activate',
            root: el.getAttribute('data-ac-composer'),
            id: Number(chip.getAttribute('data-ac-attach-id')),
          });
        }
        placeCaretAfter(chip);
        return;
      }
      const el = t.closest('[data-ac-composer]');
      if (el) {
        ensureChipAnchors(el);
        // 点在编辑器空白：若点在首 chip 左侧区域，落到前导锚点
        requestAnimationFrame(() => sanitizeCaret(el));
      }
    }, true);

    document.addEventListener('selectionchange', () => {
      if (suppress > 0) return;
      const sel = window.getSelection();
      if (!sel || !sel.anchorNode) return;
      const el = (sel.anchorNode.nodeType === 1 ? sel.anchorNode : sel.anchorNode.parentElement)?.closest?.('[data-ac-composer]');
      if (!el) return;
      sanitizeCaret(el);
      saveCaret(el);
    });

    document.addEventListener('focusout', (e) => {
      const t = e.target;
      const el = t && t.closest ? t.closest('[data-ac-composer]') : null;
      if (!el) return;
      saveCaret(el);
    }, true);

    document.addEventListener('mousedown', (e) => {
      const t = e.target;
      if (!t || !t.closest) return;
      if (t.closest('[data-ac-attach-id]') || t.closest('[data-ac-chip-remove]')) return;
      const el = t.closest('[data-ac-composer]');
      if (!el) return;
      ensureChipAnchors(el);
      const firstChip = Array.from(el.childNodes).find(
        (n) => n.nodeType === 1 && n.hasAttribute && n.hasAttribute('data-ac-attach-id')
      );
      if (!firstChip) return;
      const rect = firstChip.getBoundingClientRect();
      // 点在第一个 chip 左侧 → 落到前导锚点，允许在芯片前输入
      if (e.clientX < rect.left - 1) {
        e.preventDefault();
        el.focus();
        placeCaretBefore(firstChip);
      }
    }, true);

    document.addEventListener('keydown', (e) => {
      const el = e.target && e.target.closest ? e.target.closest('[data-ac-composer]') : null;
      if (!el) return;
      // Shift+Enter：在 JS 侧同步插软换行，不依赖 Rust 事件里的修饰键与异步 eval。
      // stopPropagation 后 Rust 的 Enter=发送 不会再收到该事件。
      if (e.key === 'Enter') {
        if (!e.shiftKey || e.isComposing || e.keyCode === 229) return;
        if (el.getAttribute('contenteditable') === 'false') return;
        e.preventDefault();
        e.stopPropagation();
        insertLineBreak(el.getAttribute('data-ac-composer'));
        return;
      }
      if (e.key === 'Home') {
        e.preventDefault();
        ensureChipAnchors(el);
        const first = el.firstChild;
        if (first && first.nodeType === 3) placeCaretInText(first, 0);
        else if (first) placeCaretBefore(first);
        return;
      }

      // 左右方向键：紧贴 chip 时一次跳过（不在中间 ZWS 上多停一拍）
      if ((e.key === 'ArrowLeft' || e.key === 'ArrowRight') && !e.shiftKey && !e.metaKey && !e.ctrlKey && !e.altKey) {
        ensureChipAnchors(el);
        const sel = window.getSelection();
        if (!sel || !sel.isCollapsed || !el.contains(sel.anchorNode)) return;

        const inside = closestChip(sel.anchorNode, el);
        if (inside) {
          e.preventDefault();
          if (e.key === 'ArrowLeft') placeCaretBefore(inside);
          else placeCaretAfter(inside);
          return;
        }

        if (e.key === 'ArrowLeft') {
          const chip = chipLeftOfCaret(sel.anchorNode, sel.anchorOffset);
          if (chip) {
            e.preventDefault();
            placeCaretBefore(chip);
            return;
          }
        }

        if (e.key === 'ArrowRight') {
          const chip = chipRightOfCaret(sel.anchorNode, sel.anchorOffset);
          if (chip) {
            e.preventDefault();
            placeCaretAfter(chip);
            return;
          }
        }
        return;
      }

      // Backspace / Delete：仅当光标紧贴 chip 右侧时删除该 chip
      if ((e.key === 'Backspace' || e.key === 'Delete') && !e.metaKey && !e.ctrlKey && !e.altKey) {
        ensureChipAnchors(el);
        const sel = window.getSelection();
        if (!sel || !sel.isCollapsed || !el.contains(sel.anchorNode)) return;
        if (closestChip(sel.anchorNode, el)) {
          sanitizeCaret(el);
          return;
        }

        const chip = chipLeftOfCaret(sel.anchorNode, sel.anchorOffset);
        if (!chip) return;

        e.preventDefault();
        const id = Number(chip.getAttribute('data-ac-attach-id'));
        const after = chip.nextSibling;
        withSuppress(() => chip.remove());
        ensureChipAnchors(el);
        if (after && el.contains(after)) {
          if (after.nodeType === 3) placeCaretInText(after, 0);
          else placeCaretBefore(after);
        } else {
          focusEnd(el.getAttribute('data-ac-composer'));
        }
        emit({
          kind: 'remove',
          root: el.getAttribute('data-ac-composer'),
          ids: [id],
          sendable: isSendable(el),
        });
        syncEmptyClass(el);
        return;
      }

      if (e.key === 'End') {
        requestAnimationFrame(() => sanitizeCaret(el));
      }
    }, true);

    const mo = new MutationObserver(() => ensureObserved());
    mo.observe(document.documentElement, { childList: true, subtree: true });
    ensureObserved();
  }

  if (!window.__acImageLightboxBound) {
    window.__acImageLightboxBound = 1;
    const LB = 'ac-chat-image-lightbox';
    const closeImageLightbox = () => {
      const el = document.querySelector('.' + LB);
      if (el) el.remove();
    };
    const openImageLightbox = (src) => {
      if (!src) return;
      closeImageLightbox();
      const overlay = document.createElement('div');
      overlay.className = LB;
      overlay.setAttribute('role', 'dialog');
      overlay.setAttribute('aria-modal', 'true');
      overlay.setAttribute('aria-label', '图片预览');
      const img = document.createElement('img');
      img.src = src;
      img.alt = '';
      overlay.appendChild(img);
      overlay.addEventListener('click', (ev) => {
        ev.preventDefault();
        ev.stopPropagation();
        closeImageLightbox();
      });
      document.body.appendChild(overlay);
    };
    window.__acOpenImageLightbox = openImageLightbox;
    document.addEventListener('dblclick', (e) => {
      const t = e.target;
      if (!t || !t.closest) return;
      if (t.closest('[data-ac-chip-remove]')) return;
      const thumb = t.closest('.ac-chat-attach-thumb');
      if (!thumb) return;
      const img = thumb.querySelector('.ac-chat-attach-thumb-img');
      if (!img) return;
      e.preventDefault();
      e.stopPropagation();
      openImageLightbox(img.getAttribute('src') || img.src);
    }, true);
    document.addEventListener('keydown', (e) => {
      if (e.key !== 'Escape') return;
      if (!document.querySelector('.' + LB)) return;
      e.preventDefault();
      e.stopPropagation();
      closeImageLightbox();
    }, true);
  }

  window.__acComposer = {
    serialize,
    take,
    restoreTake,
    insertChip,
    insertText,
    insertLineBreak,
    clear,
    setHtml,
    focusEnd,
    focusStart,
    isSendable: (id) => isSendable(rootEl(id)),
    ensureObserved,
    ensureChipAnchors: (id) => ensureChipAnchors(rootEl(id)),
    esc,
    FOLDER_SVG,
    FILE_SVG,
    X_SVG,
  };

  await new Promise(() => {});
})()"#;

/// 插件预览页 → 宿主输入框：只接收纯文本，由 Rust 侧调用 `ce_insert_text`，
/// 不提供任何自动发送能力。
pub const INSTALL_PLUGIN_COMPOSER_BRIDGE_JS: &str = r#"(async () => {
  const emit = (msg) => {
    try { dioxus.send(msg); } catch (_) {}
  };
  window.addEventListener("message", (event) => {
    const d = event.data;
    if (!d || d.channel !== "pusa-plugin-host" || d.type !== "composer.insert") return;
    if (typeof d.pluginId !== "string" || typeof d.text !== "string") return;
    const text = d.text.slice(0, 20000);
    if (!text.trim()) return;
    const frames = Array.from(document.querySelectorAll('iframe[data-pusa-plugin-id]'));
    const allowed = frames.some((f) =>
      f.contentWindow === event.source &&
      f.getAttribute('data-pusa-plugin-id') === d.pluginId
    );
    if (!allowed) return;
    emit({ kind: "plugin_insert", plugin_id: d.pluginId, text });
  });
  await new Promise(() => {});
})()"#;

#[derive(Debug, Clone, Deserialize)]
pub struct PluginComposerInsertEvent {
    pub kind: String,
    pub plugin_id: String,
    pub text: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ComposerBridgeEvent {
    pub kind: String,
    pub root: Option<String>,
    #[serde(default)]
    pub sendable: Option<bool>,
    #[serde(default)]
    pub id: Option<u64>,
    #[serde(default)]
    pub ids: Vec<u64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ComposerDomSnapshot {
    pub text: String,
    #[serde(default)]
    pub attach_ids: Vec<u64>,
    #[serde(default)]
    pub parts: Vec<ComposerDomPart>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ComposerDomPart {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub id: u64,
}

/// 按输入区 DOM 顺序生成发给模型的正文、附件列表与气泡片段。
pub fn compose_user_payload(
    snap: &ComposerDomSnapshot,
    registry: &[ChatPendingAttachment],
) -> (
    String,
    Vec<ChatPendingAttachment>,
    Vec<super::attachments::ChatUserSeg>,
) {
    use super::attachments::ChatUserSeg;

    if snap.parts.is_empty() {
        let pending = pending_resolve(registry, &snap.attach_ids);
        let mut send_text = snap.text.trim().to_string();
        let mut path_labels = Vec::new();
        for att in &pending {
            if let Some(fence) = att.snippet_fence() {
                if !send_text.is_empty() && !send_text.ends_with('\n') {
                    send_text.push('\n');
                }
                if !send_text.is_empty() {
                    send_text.push('\n');
                }
                send_text.push_str(&fence);
                continue;
            }
            if att.image_data_url.is_some() {
                continue;
            }
            path_labels.push(att.send_label().to_string());
        }
        if !path_labels.is_empty() {
            let names = path_labels.join(", ");
            if send_text.is_empty() {
                send_text = format!("[附件: {names}]");
            } else {
                send_text.push_str(&format!("\n\n[附件: {names}]"));
            }
        }
        let segs = super::attachments::parse_user_message_segments(&send_text, &pending);
        // 选区引用：气泡用 chip 展示，覆盖纯文本 fence 解析结果。
        let segs = prefer_snippet_chip_segs(segs, &pending);
        return (send_text, pending, segs);
    }

    let mut send_text = String::new();
    let mut pending = Vec::new();
    let mut segs = Vec::new();
    for part in &snap.parts {
        if part.kind == "attach" {
            let Some(att) = registry.iter().find(|a| a.id == part.id).cloned() else {
                continue;
            };
            pending.push(att.clone());
            segs.push(ChatUserSeg::Attachment(att.clone()));
            if let Some(fence) = att.snippet_fence() {
                if !send_text.is_empty() && !send_text.ends_with('\n') {
                    send_text.push('\n');
                }
                send_text.push_str(&fence);
            } else if att.image_data_url.is_none() {
                send_text.push_str("[附件: ");
                send_text.push_str(att.send_label());
                send_text.push(']');
            }
        } else {
            let t = part.text.replace('\u{200b}', "");
            if t.is_empty() {
                continue;
            }
            send_text.push_str(&t);
            segs.push(ChatUserSeg::Text(t));
        }
    }
    (send_text.trim().to_string(), pending, segs)
}

/// 无 DOM parts 回退路径下，把已展开的 snippet fence 正文换成 chip 段，避免气泡刷全文。
fn prefer_snippet_chip_segs(
    segs: Vec<super::attachments::ChatUserSeg>,
    pending: &[ChatPendingAttachment],
) -> Vec<super::attachments::ChatUserSeg> {
    use super::attachments::ChatUserSeg;
    let snippets: Vec<_> = pending.iter().filter(|a| a.is_snippet()).cloned().collect();
    if snippets.is_empty() {
        return segs;
    }
    // 简化：有 snippet 时，气泡只保留非 fence 文本 + 全部附件 chip（含 snippet）。
    let mut out = Vec::new();
    for seg in segs {
        match seg {
            ChatUserSeg::Text(t) => {
                let trimmed = t.trim();
                if trimmed.starts_with("```") {
                    continue;
                }
                if !t.is_empty() {
                    out.push(ChatUserSeg::Text(t));
                }
            }
            ChatUserSeg::Attachment(att) => out.push(ChatUserSeg::Attachment(att)),
        }
    }
    for snip in snippets {
        if !out
            .iter()
            .any(|s| matches!(s, ChatUserSeg::Attachment(a) if a.id == snip.id))
        {
            out.push(ChatUserSeg::Attachment(snip));
        }
    }
    out
}

fn js_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

/// 生成 chip HTML（插入 contenteditable）。
pub fn chip_html(att: &ChatPendingAttachment) -> String {
    let id = att.id;
    let name = html_escape(&att.name);
    let title = if let Some(head) = att.selection_header() {
        // 文件选区：悬浮直接给出「路径(行号)」，比正文前几行更有定位价值。
        html_escape(&head)
    } else if att.is_snippet() {
        let preview = att
            .snippet_body
            .as_deref()
            .unwrap_or("")
            .lines()
            .take(6)
            .collect::<Vec<_>>()
            .join("\n");
        html_escape(&preview)
    } else {
        html_escape(
            att.source_path
                .as_deref()
                .filter(|p| !p.trim().is_empty())
                .unwrap_or(att.name.as_str()),
        )
    };
    if let Some(url) = att.preview_url.as_deref() {
        let url = html_escape(url);
        return format!(
            concat!(
                r#"<span class="ac-chat-attach-thumb" contenteditable="false" "#,
                r#"data-ac-attach-id="{id}" title="{title}">"#,
                r#"<img class="ac-chat-attach-thumb-img" src="{url}" alt="{name}" draggable="false" />"#,
                r#"<button type="button" tabindex="-1" class="ac-chat-attach-thumb-remove" "#,
                r#"data-ac-chip-remove="{id}" title="移除附件" aria-label="移除附件">"#,
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>"#,
                r#"</button></span>"#
            ),
            id = id,
            title = title,
            url = url,
            name = name,
        );
    }
    let is_snippet = att.is_snippet();
    let is_dir = att.chip_is_dir();
    let activatable = att.source_path.is_some();
    let kind = if is_snippet {
        "snippet"
    } else if is_dir {
        "dir"
    } else {
        "file"
    };
    let mut class = format!("ac-chat-attach-chip is-{kind}");
    if activatable {
        class.push_str(" is-activatable");
    }
    let activate = if activatable { "1" } else { "0" };
    let icon = if is_snippet {
        // terminal square
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m7 11 2-2-2-2"/><path d="M11 13h4"/><rect width="18" height="18" x="3" y="3" rx="2" ry="2"/></svg>"#
        )
    } else if is_dir {
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/></svg>"#
        )
    } else {
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/></svg>"#
        )
    };
    format!(
        concat!(
            r#"<span class="{class}" contenteditable="false" data-ac-attach-id="{id}" "#,
            r#"data-ac-attach-kind="{kind}" data-ac-activate="{activate}" title="{title}">"#,
            r#"<span class="ac-chat-attach-chip-icon">"#,
            r#"<span class="ac-chat-attach-chip-type-icon">{icon}</span>"#,
            r#"<button type="button" tabindex="-1" class="ac-chat-attach-chip-remove" "#,
            r#"data-ac-chip-remove="{id}" title="移除附件" aria-label="移除附件">{x}</button>"#,
            r#"</span>"#,
            r#"<span class="ac-chat-attach-chip-name">{name}</span>"#,
            r#"</span>"#
        ),
        class = class,
        kind = kind,
        id = id,
        activate = activate,
        title = title,
        icon = icon,
        name = name,
        x = concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>"#
        ),
    )
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// 编辑恢复：按片段顺序插入 chip 与正文。
pub fn composer_seed_html_from_segs(segs: &[super::attachments::ChatUserSeg]) -> String {
    use super::attachments::ChatUserSeg;
    let mut out = String::new();
    for seg in segs {
        match seg {
            ChatUserSeg::Attachment(att) => {
                out.push_str(&chip_html(att));
                out.push('\u{200b}');
            }
            ChatUserSeg::Text(text) => {
                let visible = super::attachments::strip_attachment_suffix(text);
                if !visible.is_empty() {
                    out.push_str(&html_escape(&visible).replace('\n', "<br>"));
                }
            }
        }
    }
    out
}

/// 编辑恢复：芯片与正文按 `[附件: …]` 在原文中的位置交错。
pub fn composer_seed_html(text: &str, attachments: &[ChatPendingAttachment]) -> String {
    let segs = super::attachments::parse_user_message_segments(text, attachments);
    if segs.is_empty() {
        let visible = super::attachments::strip_attachment_suffix(text);
        if visible.is_empty() {
            String::new()
        } else {
            html_escape(&visible).replace('\n', "<br>")
        }
    } else {
        composer_seed_html_from_segs(&segs)
    }
}

pub fn pending_has_path(pending: &[ChatPendingAttachment], path: &str) -> bool {
    pending
        .iter()
        .any(|att| att.source_path.as_deref() == Some(path))
}

pub fn pending_resolve(
    pending: &[ChatPendingAttachment],
    ids: &[u64],
) -> Vec<ChatPendingAttachment> {
    ids.iter()
        .filter_map(|id| pending.iter().find(|a| a.id == *id).cloned())
        .collect()
}

pub fn pending_remove_ids(pending: &mut Vec<ChatPendingAttachment>, ids: &[u64]) {
    if ids.is_empty() {
        return;
    }
    pending.retain(|a| !ids.contains(&a.id));
}

pub fn ce_insert_chip(root: &str, html: &str) {
    let script = format!(
        "window.__acComposer && window.__acComposer.insertChip({}, {});",
        js_str(root),
        js_str(html)
    );
    let _ = document::eval(&script);
}

pub fn ce_insert_text(root: &str, text: &str) {
    let script = format!(
        "window.__acComposer && window.__acComposer.insertText({}, {});",
        js_str(root),
        js_str(text)
    );
    let _ = document::eval(&script);
}

/// 清空 composer 并等待 JS 执行完成（挂载/切会话等需要确认已清空的路径）。
pub async fn ce_clear(root: &str) {
    let script = format!(
        r#"return !!(window.__acComposer && window.__acComposer.clear({}));"#,
        js_str(root)
    );
    let eval = document::eval(&script);
    let _ = eval.join::<bool>().await;
}

/// 火即忘清空（挂载 / 切会话等不需严格时序的路径）。
pub fn ce_clear_now(root: &str) {
    let script = format!(
        "window.__acComposer && window.__acComposer.clear({});",
        js_str(root)
    );
    let _ = document::eval(&script);
}

pub fn ce_set_html(root: &str, html: &str) {
    let script = format!(
        "window.__acComposer && window.__acComposer.setHtml({}, {});",
        js_str(root),
        js_str(html)
    );
    let _ = document::eval(&script);
}

/// 与 `ce_set_html` 相同，但等待 JS 执行完成（重试等需要严格「先写入再发送」时序的路径）。
pub async fn ce_set_html_wait(root: &str, html: &str) {
    let script = format!(
        "return !!(window.__acComposer && window.__acComposer.setHtml({}, {}));",
        js_str(root),
        js_str(html)
    );
    let _ = document::eval(&script).join::<bool>().await;
}

pub fn ce_restore_take(root: &str) {
    let script = format!(
        "window.__acComposer && window.__acComposer.restoreTake({});",
        js_str(root)
    );
    let _ = document::eval(&script);
}

pub fn ce_focus_end(root: &str) {
    let script = format!(
        "window.__acComposer && window.__acComposer.focusEnd({});",
        js_str(root)
    );
    let _ = document::eval(&script);
}

/// 原子取快照并清空 DOM；返回 `None` 表示 JS 侧未执行成功（此时不动输入框）。
pub async fn ce_take(root: &str) -> Option<ComposerDomSnapshot> {
    let script = format!(
        "return (window.__acComposer && window.__acComposer.take({})) || null;",
        js_str(root)
    );
    document::eval(&script)
        .join::<Option<ComposerDomSnapshot>>()
        .await
        .ok()
        .flatten()
}

#[allow(dead_code)]
pub async fn ce_is_sendable(root: &str) -> bool {
    let script = format!(
        "return !!(window.__acComposer && window.__acComposer.isSendable({}));",
        js_str(root)
    );
    document::eval(&script)
        .join::<bool>()
        .await
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::{compose_user_payload, ComposerDomPart, ComposerDomSnapshot};
    use crate::chat::attachments::{attachment_from_path, ChatUserSeg};

    #[test]
    fn payload_keeps_dom_chip_order_even_if_registry_differs() {
        let registry = vec![
            attachment_from_path(1, "/x/app"),
            attachment_from_path(2, "/x/desktop"),
        ];
        let snap = ComposerDomSnapshot {
            text: "需要参考".into(),
            attach_ids: vec![1, 2],
            parts: vec![
                ComposerDomPart {
                    kind: "attach".into(),
                    text: String::new(),
                    id: 2,
                },
                ComposerDomPart {
                    kind: "attach".into(),
                    text: String::new(),
                    id: 1,
                },
                ComposerDomPart {
                    kind: "text".into(),
                    text: "需要参考".into(),
                    id: 0,
                },
            ],
        };
        let (send, pending, segs) = compose_user_payload(&snap, &registry);
        assert_eq!(
            pending.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(),
            vec!["desktop", "app"]
        );
        assert_eq!(send, "[附件: /x/desktop][附件: /x/app]需要参考");
        match &segs[..] {
            [ChatUserSeg::Attachment(a), ChatUserSeg::Attachment(b), ChatUserSeg::Text(t)] => {
                assert_eq!(a.name, "desktop");
                assert_eq!(b.name, "app");
                assert_eq!(t, "需要参考");
            }
            other => panic!("unexpected segs: {other:?}"),
        }
    }

    #[test]
    fn payload_keeps_text_between_chips() {
        let registry = vec![
            attachment_from_path(1, "/x/app"),
            attachment_from_path(2, "/x/desktop"),
        ];
        let snap = ComposerDomSnapshot {
            text: String::new(),
            attach_ids: vec![1, 2],
            parts: vec![
                ComposerDomPart {
                    kind: "attach".into(),
                    text: String::new(),
                    id: 1,
                },
                ComposerDomPart {
                    kind: "text".into(),
                    text: "参考".into(),
                    id: 0,
                },
                ComposerDomPart {
                    kind: "attach".into(),
                    text: String::new(),
                    id: 2,
                },
            ],
        };
        let (send, _, segs) = compose_user_payload(&snap, &registry);
        assert_eq!(send, "[附件: /x/app]参考[附件: /x/desktop]");
        match &segs[..] {
            [ChatUserSeg::Attachment(a), ChatUserSeg::Text(t), ChatUserSeg::Attachment(b)] => {
                assert_eq!(a.name, "app");
                assert_eq!(t, "参考");
                assert_eq!(b.name, "desktop");
            }
            other => panic!("unexpected segs: {other:?}"),
        }
    }
}
