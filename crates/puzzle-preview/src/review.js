// The panel of `puzzle review`: comments on the text of the page.
//
// Offsets count UTF-16 units of the text of `main.doc-body` without the table of contents, the
// same way as `puzzle-html`'s `page_text`. Nothing here changes the DOM of the document, and
// all text goes in through `textContent`.
(() => {
  'use strict';

  const config = JSON.parse(document.getElementById('puzzle-review-config').textContent);
  const main = document.querySelector('main.doc-body');
  if (!main) return;

  // ---- The text of the page and its offsets ----

  const nodes = [];
  const starts = [];
  const order = new Map();
  let length = 0;
  const walker = document.createTreeWalker(main, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT, {
    acceptNode: (n) =>
      n.id === 'toc'
        ? NodeFilter.FILTER_REJECT
        : n.nodeType === Node.TEXT_NODE
          ? NodeFilter.FILTER_ACCEPT
          : NodeFilter.FILTER_SKIP,
  });
  while (walker.nextNode()) {
    const node = walker.currentNode;
    order.set(node, nodes.length);
    nodes.push(node);
    starts.push(length);
    length += node.data.length;
  }
  const text = nodes.map((node) => node.data).join('');

  /** The offset of a DOM boundary. */
  function offsetOf(node, offset) {
    if (order.has(node)) return starts[order.get(node)] + offset;
    const point = document.createRange();
    point.setStart(node, offset);
    point.collapse(true);
    const next = nodes.findIndex((t) => point.comparePoint(t, 0) >= 0);
    return next < 0 ? length : starts[next];
  }

  /** The DOM boundary of an offset: in the node it starts, or (`end`) in the one it ends. */
  function boundary(offset, end) {
    let low = 0;
    let high = nodes.length - 1;
    while (low < high) {
      const middle = (low + high + 1) >> 1;
      if (end ? starts[middle] < offset : starts[middle] <= offset) low = middle;
      else high = middle - 1;
    }
    return [nodes[low], offset - starts[low]];
  }

  function rangeOf(start, end) {
    const range = document.createRange();
    range.setStart(...boundary(start, false));
    range.setEnd(...boundary(end, end > start));
    return range;
  }

  function scrollTo(range) {
    const node = range.startContainer;
    (node.nodeType === Node.TEXT_NODE ? node.parentElement : node).scrollIntoView({
      block: 'center',
    });
  }

  // ---- The server ----

  async function call(method, path, body, keepalive = false) {
    const response = await fetch(path, {
      method,
      headers:
        method === 'GET'
          ? {}
          : { 'content-type': 'application/json', 'x-puzzle-token': config.token },
      body: method === 'GET' ? undefined : JSON.stringify(body ?? {}),
      keepalive,
    });
    if (!response.ok) {
      const error = new Error((await response.text()) || `HTTP ${response.status}`);
      error.status = response.status;
      throw error;
    }
    return response.status === 204 ? null : response.json();
  }

  // ---- The panel ----

  function el(tag, className, ...children) {
    const element = document.createElement(tag);
    if (className) element.className = className;
    element.append(...children);
    return element;
  }

  function button(label, className, onClick) {
    const element = el('button', className, label);
    element.type = 'button';
    element.addEventListener('click', onClick);
    return element;
  }

  const host = el('aside');
  host.id = 'puzzle-review';
  host.setAttribute('aria-label', 'レビュー');
  const root = host.attachShadow({ mode: 'open' });
  root.append(document.getElementById('puzzle-review-panel').content.cloneNode(true));

  const count = el('span', 'muted');
  const whole = button('全体へのコメント', '', () => create(null));
  const submit = button('送信', 'primary', send);
  const close = button('閉じる', '', () => show(false));
  const notices = el('div');
  notices.setAttribute('role', 'status');
  const list = el('div');
  const empty = el('div', 'empty muted', '本文の文字を選ぶと、コメントを付けられます。');
  const resolvedList = el('div');
  const resolvedTitle = el('summary');
  const resolved = el('details', '', resolvedTitle, resolvedList);
  const findingList = el('div');
  const findingTitle = el('summary');
  const findings = el('details', '', findingTitle, findingList);
  root.append(
    el(
      'header',
      '',
      el('div', 'title', el('h2', '', 'レビュー'), count),
      el('div', 'bar', whole, submit, close),
      notices,
    ),
    el('div', 'scroll', list, empty, resolved, findings),
  );
  const opener = button('レビュー', 'puzzle-review-button', () => show(true));
  opener.id = 'puzzle-review-open';
  document.body.append(host, opener);

  const CLOSED = 'puzzle-review-closed';

  function show(visible) {
    host.hidden = !visible;
    opener.hidden = visible;
    document.documentElement.toggleAttribute('data-puzzle-panel', visible);
    try {
      if (visible) localStorage.removeItem(CLOSED);
      else localStorage.setItem(CLOSED, '1');
    } catch {
      // Without storage the panel is open after a reload.
    }
  }

  function isClosed() {
    try {
      return localStorage.getItem(CLOSED) !== null;
    } catch {
      return false;
    }
  }

  /** Shows a line at the top, or takes it away when there is no `message`. */
  const shownNotices = new Map();
  function notice(key, message, action) {
    shownNotices.get(key)?.remove();
    shownNotices.delete(key);
    if (!message) return;
    const line = el('div', 'notice', el('span', '', message));
    if (action) line.append(button(action.label, '', action.run));
    shownNotices.set(key, line);
    notices.append(line);
  }

  // ---- Comments ----

  let state = { comments: [], findings: [], generation: null, length: null };
  /** The comments whose text field is open: id -> editor. */
  const editors = new Map();
  /** id -> its card, and what the card shows. */
  const cards = new Map();
  let active = null;
  let usable = false;

  const STATES = {
    draft: '下書き',
    agent: 'agent の対応待ち',
    reviewer: '返信あり',
    done: '解決済み',
  };

  const draftOf = (comment) => comment.messages.find((m) => m.draft);
  const commentOf = (id) => state.comments.find((c) => c.id === id);
  const hasRange = (comment) => usable && comment.start !== null;

  async function refresh() {
    try {
      state = await call('GET', '/review');
      notice('server');
    } catch (error) {
      notice('server', `コメントを読めません: ${error.message}`);
      return;
    }
    // Offsets of another build do not fit this page; it is about to be loaded again.
    const current = state.generation === config.text;
    usable = current && state.length === length;
    notice(
      'text',
      current && !usable ? '本文の位置を計算できません（Puzzle の不具合）' : null,
    );
    render();
  }

  function render() {
    const waiting = state.comments.filter((c) => !c.resolved);
    // On the whole document, then in text order, then the ones without a place.
    const rank = (c) => (c.anchor === null ? -1 : (c.start ?? Infinity));
    waiting.sort((a, b) => (rank(a) === rank(b) ? a.id - b.id : rank(a) - rank(b)));
    const done = state.comments.filter((c) => c.resolved);
    for (const [id, card] of cards) {
      if (!commentOf(id)) {
        card.element.remove();
        cards.delete(id);
        editors.delete(id);
      }
    }
    place(list, waiting);
    place(resolvedList, done);
    empty.hidden = waiting.length > 0;
    count.textContent = `未解決 ${waiting.length}`;
    resolvedTitle.textContent = `解決済み（${done.length}）`;
    resolved.hidden = done.length === 0;
    renderSubmit();
    renderFindings();
    mark();
  }

  /** Puts the cards of `comments` into `parent` in order. The card with the focus stays where
   * it is and the others move around it: a moved text field loses the caret. */
  function place(parent, comments) {
    let next = parent.firstChild;
    for (const comment of comments) {
      const card = cardOf(comment);
      if (card !== next && card.parentNode === parent && card.contains(root.activeElement)) {
        while (next !== card) {
          const other = next;
          next = next.nextSibling;
          parent.append(other);
        }
      }
      if (card === next) next = next.nextSibling;
      else parent.insertBefore(card, next);
    }
  }

  function cardOf(comment) {
    let card = cards.get(comment.id);
    if (!card) {
      card = { element: el('article', 'card'), info: el('div'), edit: el('div'), key: null };
      card.element.append(card.info, card.edit);
      cards.set(comment.id, card);
    }
    const editor = editors.get(comment.id);
    const key = JSON.stringify([comment, Boolean(editor), usable]);
    if (card.key !== key) {
      card.key = key;
      card.info.replaceChildren(...describe(comment, Boolean(editor)));
      if (editor) {
        if (editor.element.parentNode !== card.edit) card.edit.replaceChildren(editor.element);
      } else {
        card.edit.replaceChildren(actions(comment));
      }
    }
    card.element.classList.toggle('active', comment.id === active);
    return card.element;
  }

  function describe(comment, editing) {
    const { anchor } = comment;
    const parts = [el('div', 'state', el('span', `dot ${comment.turn}`), STATES[comment.turn])];
    if (anchor) {
      const quote = button(anchor.quote, 'plain quote', () => {
        activate(comment.id);
        if (hasRange(comment)) scrollTo(rangeOf(comment.start, comment.end));
      });
      quote.title = anchor.quote;
      parts.push(quote);
      if (anchor.position === 'changed') {
        const now = anchor.current.trim();
        parts.push(
          el('div', 'now', '文が変わりました。', now ? `今の文: ${now}` : '削除されました'),
        );
      } else if (anchor.position === 'lost') {
        parts.push(el('div', 'now', '位置不明'));
      }
      const where = [
        anchor.heading,
        ...anchor.sources.map(({ file, first, last }) =>
          first === last ? `${file}:${first}` : `${file}:${first}-${last}`,
        ),
        anchor.element?.id,
      ];
      parts.push(el('div', 'where', where.filter(Boolean).join(' · ')));
    } else {
      parts.push(el('div', 'where', '文書全体'));
    }
    for (const message of comment.messages) {
      if (message.draft && (editing || !message.body)) continue;
      const who = message.author === 'agent' ? 'agent' : 'レビュー';
      parts.push(
        el(
          'div',
          'message',
          el('span', 'who', message.draft ? '下書き' : who),
          el('span', 'time', message.draft ? '' : time(message.at)),
          el('div', 'body', message.body),
        ),
      );
    }
    return parts;
  }

  function time(seconds) {
    const at = new Date(seconds * 1000);
    const clock = { hour: '2-digit', minute: '2-digit' };
    return at.toDateString() === new Date().toDateString()
      ? at.toLocaleTimeString('ja-JP', clock)
      : at.toLocaleString('ja-JP', { month: 'numeric', day: 'numeric', ...clock });
  }

  function actions(comment) {
    const row = el('div', 'actions');
    const { id } = comment;
    if (comment.resolved) {
      row.append(button('再開', 'link', () => resolve(id, false)));
    } else if (draftOf(comment)) {
      row.append(
        button('編集', 'link', () => edit(id)),
        button('取消', 'link', () => discard(id)),
      );
    } else {
      row.append(
        button('返信', 'link', () => edit(id)),
        button('解決', 'link', () => resolve(id, true)),
      );
    }
    return row;
  }

  function renderSubmit() {
    const drafts = new Set(
      state.comments.filter((c) => draftOf(c)?.body.trim()).map((c) => c.id),
    );
    for (const [id, editor] of editors) {
      if (editor.area.value.trim()) drafts.add(id);
      else drafts.delete(id);
    }
    submit.textContent = `送信（${drafts.size}）`;
    submit.disabled = drafts.size === 0;
  }

  /** Starts a thread and opens its text field. */
  async function create(selection) {
    show(true);
    let comment;
    try {
      comment = await call('POST', '/review/comments', { selection });
    } catch (error) {
      if (error.status === 409) reload();
      else if (error.status === 422) notice('action', '選んだ文字にはコメントを付けられません（長さは2000字まで）');
      else notice('action', `コメントを作れません: ${error.message}`);
      return;
    }
    notice('action');
    if (!commentOf(comment.id)) state.comments.push(comment);
    edit(comment.id);
  }

  async function resolve(id, value) {
    await act(() => call('POST', `/review/comments/${id}/resolved`, { resolved: value }));
  }

  /** Runs a change that a button asked for, and shows its result. */
  async function act(change) {
    try {
      await change();
      notice('action');
    } catch (error) {
      notice('action', `できませんでした: ${error.message}`);
    }
    await refresh();
  }

  // ---- Drafts ----

  /** Opens the text field of a comment. */
  function edit(id) {
    if (!editors.has(id)) editors.set(id, editorOf(id, draftOf(commentOf(id))?.body ?? ''));
    activate(id);
    const { area } = editors.get(id);
    area.focus();
    area.scrollIntoView({ block: 'nearest' });
  }

  function editorOf(id, body) {
    const area = el('textarea');
    area.rows = 3;
    area.value = body;
    area.setAttribute('aria-label', 'コメント');
    const failed = el('div', 'failed', '保存できませんでした');
    failed.hidden = true;
    const editor = {
      area,
      element: el(
        'div',
        '',
        area,
        failed,
        el(
          'div',
          'actions',
          button('入力を終える', 'link', () => finish(id)),
          button('取消', 'link', () => discard(id)),
        ),
      ),
      saved: body,
      timer: 0,
      queue: Promise.resolve(true),
      /** Sends what is written and not saved yet. One request at a time, so that the last
       * one is the last one. Gives whether all of it is saved. */
      save() {
        clearTimeout(editor.timer);
        editor.queue = editor.queue.then(async () => {
          const value = area.value;
          if (value === editor.saved) return true;
          try {
            await call('PUT', `/review/comments/${id}/draft`, { body: value });
            editor.saved = value;
            failed.hidden = true;
            return true;
          } catch {
            failed.hidden = false;
            return false;
          }
        });
        return editor.queue;
      },
    };
    area.addEventListener('input', () => {
      clearTimeout(editor.timer);
      editor.timer = setTimeout(() => editor.save(), 400);
      renderSubmit();
    });
    area.addEventListener('blur', () => editor.save());
    area.addEventListener('keydown', (event) => {
      // Enter also ends the conversion of Japanese input.
      if (event.isComposing || event.keyCode === 229) return;
      if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) {
        event.preventDefault();
        finish(id);
      }
    });
    return editor;
  }

  /** Closes a text field and keeps the draft, unless there is nothing in it. */
  async function finish(id) {
    const editor = editors.get(id);
    if (!editor) return;
    if (!editor.area.value.trim()) return discard(id);
    if (!(await editor.save())) return;
    editors.delete(id);
    await refresh();
    closed();
  }

  async function discard(id) {
    const editor = editors.get(id);
    if (editor) {
      clearTimeout(editor.timer);
      editor.saved = editor.area.value;
      await editor.queue;
    }
    await act(async () => {
      await call('DELETE', `/review/comments/${id}/draft`);
      editors.delete(id);
    });
    closed();
  }

  async function send() {
    submit.disabled = true;
    if (!(await saveAll())) {
      renderSubmit();
      return;
    }
    await act(async () => {
      await call('POST', '/review/submit');
      editors.clear();
    });
    closed();
  }

  async function saveAll() {
    const saved = await Promise.all([...editors.values()].map((editor) => editor.save()));
    return saved.every(Boolean);
  }

  // The page goes away before a request that is still running ends, and takes the queue with
  // it, so what is not saved is sent at once.
  addEventListener('pagehide', () => {
    for (const [id, { area, saved }] of editors) {
      if (area.value === saved) continue;
      call('PUT', `/review/comments/${id}/draft`, { body: area.value }, true).catch(() => {});
    }
  });

  // ---- New versions of the document ----

  let outdated = false;

  /** Loads the page again, after what is being written. */
  function reload() {
    outdated = true;
    if (editors.size === 0) {
      location.reload();
      return;
    }
    notice('reload', '本文が更新されました', {
      label: '読み込み直す',
      run: async () => {
        if (await saveAll()) location.reload();
      },
    });
  }

  function closed() {
    if (outdated && editors.size === 0) location.reload();
  }

  const stream = new EventSource('/events');
  stream.addEventListener('hello', (event) => {
    if (Number(event.data) !== config.generation) reload();
  });
  stream.addEventListener('reload', reload);
  stream.addEventListener('review', refresh);
  stream.addEventListener('failed', (event) => {
    const banner = document.getElementById('puzzle-banner');
    if (banner) banner.outerHTML = event.data;
  });

  // ---- Marks in the text ----

  const highlights = 'highlights' in CSS ? CSS.highlights : null;

  function mark() {
    if (!highlights) return;
    const groups = { draft: [], agent: [], reviewer: [], active: [] };
    for (const comment of state.comments) {
      if (comment.resolved || !hasRange(comment) || comment.start === comment.end) continue;
      const range = rangeOf(comment.start, comment.end);
      groups[comment.id === active ? 'active' : comment.turn].push(range);
    }
    for (const [name, ranges] of Object.entries(groups)) {
      const highlight = new Highlight(...ranges);
      highlight.priority = name === 'active' ? 1 : 0;
      highlights.set(`puzzle-${name}`, highlight);
    }
  }

  function activate(id) {
    active = id;
    render();
  }

  main.addEventListener('click', (event) => {
    if (!usable || event.target.closest('a') || !getSelection().isCollapsed) return;
    const offset = offsetAt(event.clientX, event.clientY);
    if (offset === null) return;
    const [hit] = state.comments
      .filter((c) => !c.resolved && hasRange(c) && c.start <= offset && offset < c.end)
      .sort((a, b) => a.end - a.start - (b.end - b.start));
    if (!hit) return;
    show(true);
    activate(hit.id);
    cards.get(hit.id).element.scrollIntoView({ block: 'nearest' });
  });

  /** The offset of the text under a point of the window. */
  function offsetAt(x, y) {
    if (document.caretPositionFromPoint) {
      const caret = document.caretPositionFromPoint(x, y);
      return caret && order.has(caret.offsetNode) ? offsetOf(caret.offsetNode, caret.offset) : null;
    }
    const range = document.caretRangeFromPoint?.(x, y);
    return range && order.has(range.startContainer)
      ? offsetOf(range.startContainer, range.startOffset)
      : null;
  }

  // ---- Selecting text ----

  let selected = null;
  const comment = commentButton(() => selected);
  let figure = null;
  const onFigure = commentButton(() => figure);

  /** A button over the page that starts a comment on the range `target` gives. */
  function commentButton(target) {
    const element = button('コメント', 'puzzle-review-button', () => {
      const range = target();
      element.hidden = true;
      if (!range) return;
      getSelection().removeAllRanges();
      const [start, end] = range;
      create({ generation: config.text, start, end, quote: text.slice(start, end) });
    });
    element.hidden = true;
    // The press would take the selection away before the click.
    element.addEventListener('mousedown', (event) => event.preventDefault());
    document.body.append(element);
    return element;
  }

  function put(element, left, top) {
    element.hidden = false;
    const edge = document.documentElement.clientWidth - (host.hidden ? 0 : host.offsetWidth);
    const right = Math.max(8, edge - element.offsetWidth - 8);
    element.style.left = `${Math.min(Math.max(8, left), right) + scrollX}px`;
    element.style.top = `${top + scrollY}px`;
  }

  /** The offsets of the selected text; null when it is not in the document. */
  function selection() {
    const current = getSelection();
    if (!usable || current.rangeCount === 0 || current.isCollapsed) return null;
    const range = current.getRangeAt(0);
    if (!range.intersectsNode(main)) return null;
    // A triple click on the last paragraph ends after `main`.
    const start = main.contains(range.startContainer)
      ? offsetOf(range.startContainer, range.startOffset)
      : 0;
    const end = main.contains(range.endContainer)
      ? offsetOf(range.endContainer, range.endOffset)
      : length;
    return text.slice(start, end).trim() ? [start, end] : null;
  }

  document.addEventListener('selectionchange', () => {
    selected = selection();
    if (!selected) comment.hidden = true;
  });
  for (const type of ['mouseup', 'keyup']) {
    document.addEventListener(type, (event) => {
      if (event.target === comment || host.contains(event.target)) return;
      // The selection of a click inside it is gone after this event.
      setTimeout(() => {
        selected = selection();
        if (!selected) return;
        const box = [...rangeOf(...selected).getClientRects()].pop();
        if (box) put(comment, box.right - 40, box.bottom + 6);
      });
    });
  }

  document.addEventListener('mouseover', (event) => {
    if (event.target === onFigure) return;
    const over = usable && event.target instanceof Element && event.target.closest('figure');
    const caption = over && main.contains(over) && over.querySelector('figcaption');
    if (!caption) {
      onFigure.hidden = true;
      return;
    }
    figure = [offsetOf(caption, 0), offsetOf(caption, caption.childNodes.length)];
    const box = over.getBoundingClientRect();
    put(onFigure, box.right - 88, box.top + 8);
  });

  // ---- Lint findings ----

  function renderFindings() {
    findingTitle.textContent = `lint の指摘（${state.findings.length}）`;
    findings.hidden = state.findings.length === 0;
    findingList.replaceChildren(
      ...state.findings.map((finding) => {
        const level = finding.severity === 'error' ? 'エラー' : '警告';
        const at = finding.file ? ` · ${finding.file}:${finding.line}` : '';
        const item = button('', 'plain finding', () => showFinding(finding));
        item.append(
          el('span', 'body', finding.message),
          el('br'),
          el('span', 'where', `${level} ${finding.rule}${at}`),
        );
        return item;
      }),
    );
  }

  /** Goes to the smallest block that holds the line of a finding. */
  function showFinding({ file, line }) {
    let best = null;
    for (const block of main.querySelectorAll('[data-src]')) {
      const [, name, first, last] = /^(.*):(\d+)-(\d+)$/.exec(block.dataset.src) ?? [];
      if (name !== file || line < Number(first) || line > Number(last)) continue;
      const lines = last - first;
      if (!best || lines <= best.lines) best = { block, lines };
    }
    if (!best) return;
    best.block.scrollIntoView({ block: 'center' });
    active = null;
    render();
    if (highlights) {
      const range = document.createRange();
      range.selectNodeContents(best.block);
      highlights.get('puzzle-active').add(range);
    }
  }

  show(!isClosed());
  refresh();
})();
