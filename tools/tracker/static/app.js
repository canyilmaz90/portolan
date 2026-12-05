"use strict";
// Portolan tracker UI. Everything is built with DOM nodes and textContent: no innerHTML anywhere,
// so user text can never become markup.
const STATUSES = ["backlog", "todo", "in_progress", "review", "done", "closed"];
const STATUS_LABEL = { backlog: "Backlog", todo: "To do", in_progress: "In progress", review: "Review", done: "Done", closed: "Closed" };
const RESOLVED = ["done", "closed"];
const PRIORITIES = ["low", "normal", "high", "urgent"];
const KINDS = ["feature", "bug", "research", "chore"];
const MODELS = ["", "opus-5.5", "sonnet-5.5", "haiku-5.5"];

const state = { board: null, view: "dashboard", gtop: null, gsub: null, q: "", open: null, cursor: 0 };
let sheetCtl = null;

// ---------- small helpers ----------
function h(tag, props, ...kids) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(props || {})) {
    if (v === undefined || v === null || v === false) continue;
    if (k === "class") el.className = v;
    else if (k === "text") el.textContent = v;
    else if (k.startsWith("on")) el.addEventListener(k.slice(2), v);
    else if (k === "value") el.value = v;
    else el.setAttribute(k, v === true ? "" : v);
  }
  for (const c of kids.flat()) if (c !== null && c !== undefined && c !== false) el.append(c.nodeType ? c : String(c));
  return el;
}
const $ = (s) => document.querySelector(s);
// ---------- image viewer ----------
// A click on any thumbnail opens every image of the task full screen, in the order the task shows them.
// - Moving: the arrows, the keys or a sideways swipe.
// - Closing: a swipe down, Esc, the cross or a tap beside the image. A tap on the image hides or shows
//   the controls.
// - Zoom: a double tap (or double click) on the image zooms in on that spot, and another zooms back out.
//   While zoomed in, a drag pans the image instead of moving to the next one or closing.
// - Browsers that can't put a page element full screen (Safari on the iPhone) get the viewer over the
//   whole window instead.
// A ctrl-, shift- or middle-click still opens the image in a new tab.
let viewer = null;
function openViewer(ev) {
  if (ev.button !== 0 || ev.ctrlKey || ev.metaKey || ev.shiftKey || ev.altKey) return;
  ev.preventDefault();
  const scope = ev.currentTarget.closest("#sheet") || document.body;
  const links = [...scope.querySelectorAll(".thumbs a")];
  const items = links.map((a) => ({ url: a.getAttribute("href"), name: a.title || "" }));
  let i = Math.max(0, links.indexOf(ev.currentTarget));
  closeViewer();
  // A single tap waits a moment to be sure it is not the first of a double tap.
  let lastTap = 0, tapTimer = null, dragged = false;
  const img = h("img", { class: "lb-img", alt: "", draggable: "false",
    onclick: (e) => {
      e.stopPropagation();
      if (dragged) { dragged = false; return; }
      const now = Date.now();
      if (now - lastTap < 300) { clearTimeout(tapTimer); lastTap = 0; toggleZoom(e.clientX, e.clientY); return; }
      lastTap = now;
      tapTimer = setTimeout(() => root.classList.toggle("lb-bare"), 300);
    } });
  const cap = h("div", { class: "lb-cap" });
  const orig = h("a", { class: "lb-orig", target: "_blank", rel: "noopener", text: "Original ↗" });
  const prev = h("button", { class: "lb-nav lb-prev", type: "button", "aria-label": "Previous image", text: "‹", onclick: (e) => { e.stopPropagation(); go(-1); } });
  const next = h("button", { class: "lb-nav lb-next", type: "button", "aria-label": "Next image", text: "›", onclick: (e) => { e.stopPropagation(); go(1); } });
  const close = h("button", { class: "lb-close", type: "button", "aria-label": "Close", text: "×", onclick: closeViewer });
  const stage = h("div", { class: "lb-stage" }, img);
  const root = h("div", { class: "lightbox", role: "dialog", "aria-modal": "true", tabindex: "-1",
    onclick: (e) => { if (z === 1 && (e.target === root || e.target === stage)) closeViewer(); } });
  root.append(stage, prev, next, close, h("div", { class: "lb-bar" }, cap, orig));
  function show() {
    const it = items[i];
    img.src = it.url; img.alt = it.name;
    cap.textContent = `${i + 1} / ${items.length}  ·  ${it.name}`;
    orig.href = it.url;
    prev.hidden = next.hidden = items.length < 2;
    // Load the neighbours ahead, so moving through a long set does not wait on each image.
    for (const d of [1, -1]) { const n = items[(i + d + items.length) % items.length]; if (n) new Image().src = n.url; }
  }
  function go(d) { if (items.length > 1) { i = (i + d + items.length) % items.length; unzoom(); show(); } }
  // Zoom: the image scaled ZOOM times about its middle and moved by (px, py), kept so that it always
  // covers the screen where it is larger than the screen.
  const ZOOM = 2.5;
  let z = 1, px = 0, py = 0;
  function clampPan() {
    const mx = Math.max(0, (img.offsetWidth * z - stage.clientWidth) / 2);
    const my = Math.max(0, (img.offsetHeight * z - stage.clientHeight) / 2);
    px = Math.min(mx, Math.max(-mx, px)); py = Math.min(my, Math.max(-my, py));
  }
  function applyZoom() {
    clampPan();
    img.style.transform = z > 1 ? `translate(${px}px, ${py}px) scale(${z})` : "";
    root.classList.toggle("lb-zoomed", z > 1);
  }
  function unzoom() { z = 1; px = py = 0; applyZoom(); }
  function toggleZoom(x, y) {
    if (z > 1) return unzoom();
    // The spot tapped stays under the finger: it moves by (1 - z) times its distance from the middle.
    const r = stage.getBoundingClientRect();
    z = ZOOM;
    px = (1 - z) * (x - (r.left + r.width / 2));
    py = (1 - z) * (y - (r.top + r.height / 2));
    applyZoom();
  }
  // Panning while zoomed in, with a finger or the mouse.
  let pan = null;
  function panStart(x, y) { pan = { x, y, px, py }; dragged = false; img.classList.add("lb-drag"); }
  function panMove(x, y) {
    if (!pan) return;
    if (Math.hypot(x - pan.x, y - pan.y) > 6) dragged = true;
    px = pan.px + x - pan.x; py = pan.py + y - pan.y; applyZoom();
  }
  function panEnd() { if (pan) { pan = null; img.classList.remove("lb-drag"); } }
  stage.addEventListener("mousedown", (e) => { if (z > 1 && e.button === 0) { e.preventDefault(); panStart(e.clientX, e.clientY); } });
  const mouseMove = (e) => panMove(e.clientX, e.clientY);
  window.addEventListener("mousemove", mouseMove);
  window.addEventListener("mouseup", panEnd);
  function key(e) {
    if (e.key === "Escape") closeViewer();
    else if (e.key === "ArrowLeft") go(-1);
    else if (e.key === "ArrowRight") go(1);
    else return;
    e.preventDefault();
    e.stopPropagation(); // the page's own Esc would close the task under the viewer too
  }
  // Touch: the image follows the finger. Let go after a long enough drag sideways to move to the next
  // image, or down to close; otherwise it springs back.
  let t0 = null, axis = null;
  const zoomed = () => window.visualViewport && window.visualViewport.scale > 1.01;
  function place(dx, dy) {
    img.style.transform = dx || dy ? `translate(${dx}px, ${dy}px)` + (dy > 0 ? ` scale(${Math.max(0.8, 1 - dy / 1500)})` : "") : "";
    root.style.backgroundColor = dy > 0 ? `rgba(12,10,7,${Math.max(0.3, 0.97 - dy / 500)})` : "";
  }
  stage.addEventListener("touchstart", (e) => {
    if (z > 1) { t0 = null; if (e.touches.length === 1) panStart(e.touches[0].clientX, e.touches[0].clientY); else panEnd(); return; }
    if (e.touches.length !== 1 || zoomed()) { t0 = null; place(0, 0); return; }
    t0 = { x: e.touches[0].clientX, y: e.touches[0].clientY }; axis = null;
    img.classList.add("lb-drag");
  }, { passive: true });
  stage.addEventListener("touchmove", (e) => {
    if (pan) { if (e.touches.length === 1) { e.preventDefault(); panMove(e.touches[0].clientX, e.touches[0].clientY); } return; }
    if (!t0) return;
    if (e.touches.length !== 1) { t0 = null; img.classList.remove("lb-drag"); place(0, 0); return; }
    const dx = e.touches[0].clientX - t0.x, dy = e.touches[0].clientY - t0.y;
    if (!axis && Math.hypot(dx, dy) > 10) axis = Math.abs(dx) > Math.abs(dy) ? "x" : "y";
    if (!axis) return;
    e.preventDefault();
    place(axis === "x" ? dx : 0, axis === "y" ? Math.max(0, dy) : 0);
  }, { passive: false });
  stage.addEventListener("touchend", (e) => {
    if (pan) { if (e.touches.length === 0) panEnd(); return; }
    if (!t0) return;
    const dx = e.changedTouches[0].clientX - t0.x, dy = e.changedTouches[0].clientY - t0.y;
    t0 = null;
    img.classList.remove("lb-drag");
    if (axis === "y" && dy > 90) return closeViewer();
    place(0, 0);
    if (axis === "x" && Math.abs(dx) > 50) go(dx < 0 ? 1 : -1);
  }, { passive: true });
  function leftFullscreen() { if (viewer && viewer.root === root && !document.fullscreenElement) closeViewer(); }
  document.addEventListener("keydown", key, true);
  document.body.classList.add("lb-open");
  document.body.append(root);
  viewer = { root, key, back: ev.currentTarget, leftFullscreen, mouseMove, panEnd };
  show();
  root.focus();
  // Full screen where the browser allows it. Leaving full screen (Esc, the system's own back gesture)
  // closes the viewer too, so it never stays behind as a window-sized overlay.
  if (root.requestFullscreen) root.requestFullscreen({ navigationUI: "hide" }).then(() => document.addEventListener("fullscreenchange", leftFullscreen)).catch(() => {});
}
function closeViewer() {
  if (!viewer) return;
  const { root, key, back, leftFullscreen, mouseMove, panEnd } = viewer;
  viewer = null;
  window.removeEventListener("mousemove", mouseMove);
  window.removeEventListener("mouseup", panEnd);
  document.removeEventListener("keydown", key, true);
  document.removeEventListener("fullscreenchange", leftFullscreen);
  if (document.fullscreenElement === root) document.exitFullscreen().catch(() => {});
  root.remove();
  document.body.classList.remove("lb-open");
  if (back && back.isConnected) back.focus();
}

function ls(k, def) { try { const v = localStorage.getItem(k); return v === null ? def : JSON.parse(v); } catch (e) { return def; } }
function lsSet(k, v) { try { localStorage.setItem(k, JSON.stringify(v)); } catch (e) { /* private mode */ } }

async function api(method, path, body, extra) {
  const opt = { method, headers: { ...(extra || {}) }, credentials: "same-origin" };
  if (body instanceof Blob) opt.body = body;
  else if (body !== undefined) { opt.body = JSON.stringify(body); opt.headers["Content-Type"] = "application/json"; }
  const r = await fetch(path, opt);
  let data = null;
  try { data = await r.json(); } catch (e) { /* empty */ }
  if (!r.ok) throw new Error((data && data.error) || `${r.status} ${r.statusText}`);
  return data;
}
function toast(msg) {
  const t = $("#toast"); t.textContent = msg; t.hidden = false;
  clearTimeout(toast.t); toast.t = setTimeout(() => { t.hidden = true; }, 3500);
}
function rel(iso) {
  const s = (Date.now() - Date.parse(iso)) / 1000;
  if (!(s >= 0)) return "just now";
  if (s < 45) return "just now";
  if (s < 3600) return `${Math.round(s / 60)} min ago`;
  if (s < 86400) return `${Math.round(s / 3600)} h ago`;
  if (s < 86400 * 14) return `${Math.round(s / 86400)} d ago`;
  return new Date(iso).toLocaleDateString();
}
const timeEl = (iso) => h("span", { title: new Date(iso).toLocaleString(), text: rel(iso) });
const who = (a) => (a === "user" ? "You" : a);

// ---------- safe minimal markdown, built as DOM ----------
const INLINE_SRC = /`([^`\n]+)`|\*\*([^*\n]+?)\*\*|(?<![\w*])\*([^*\n]+?)\*(?![\w*])|(?<!\w)_([^_\n]+?)_(?!\w)|\[([^\]\n]+)\]\((https?:\/\/[^\s)]+)\)|(https?:\/\/[^\s<>()]*[^\s<>().,;:!?'"])/;
function inline(parent, s) {
  let last = 0, m;
  const INLINE = new RegExp(INLINE_SRC.source, "g"); // one per call: inline() recurses
  while ((m = INLINE.exec(s))) {
    if (m.index > last) parent.append(s.slice(last, m.index));
    if (m[1] !== undefined) parent.append(h("code", { text: m[1] }));
    else if (m[2] !== undefined) { const b = h("strong"); inline(b, m[2]); parent.append(b); }
    else if (m[3] !== undefined || m[4] !== undefined) { const i = h("em"); inline(i, m[3] ?? m[4]); parent.append(i); }
    else if (m[6] !== undefined) parent.append(h("a", { href: m[6], target: "_blank", rel: "noopener noreferrer", text: m[5] }));
    else parent.append(h("a", { href: m[7], target: "_blank", rel: "noopener noreferrer", text: m[7] }));
    last = INLINE.lastIndex;
  }
  if (last < s.length) parent.append(s.slice(last));
}
function lines(parent, ls_) {
  ls_.forEach((l, i) => { if (i) parent.append(h("br")); inline(parent, l); });
}
function md(text) {
  const root = h("div", { class: "md" });
  let cur = null;
  const flush = () => { cur = null; };
  const start = (type) => {
    if (cur && cur.type === type) return cur;
    const el = type === "ul" ? h("ul") : type === "ol" ? h("ol") : type === "q" ? h("blockquote") : h("p");
    root.append(el);
    cur = { type, el, lines: [] };
    return cur;
  };
  for (const raw of String(text || "").replace(/\r/g, "").split("\n")) {
    let m;
    if (!raw.trim()) flush();
    else if ((m = raw.match(/^\s*[-*+]\s+(.*)$/))) { const li = h("li"); inline(li, m[1]); start("ul").el.append(li); }
    else if ((m = raw.match(/^\s*\d+[.)]\s+(.*)$/))) { const li = h("li"); inline(li, m[1]); start("ol").el.append(li); }
    else if ((m = raw.match(/^>\s?(.*)$/))) { const c = start("q"); c.lines.push(m[1]); c.el.replaceChildren(); lines(c.el, c.lines); }
    else if ((m = raw.match(/^#{1,6}\s+(.*)$/))) { flush(); const p = h("p"); const b = h("strong"); inline(b, m[1]); p.append(b); root.append(p); }
    else { const c = start("p"); c.lines.push(raw); c.el.replaceChildren(); lines(c.el, c.lines); }
  }
  return root;
}

// ---------- seen / unseen ----------
const seen = ls("seen", { init: null, tasks: {} });
function isUnseen(t) { return !!t.last_other_at && t.last_other_at > (seen.tasks[t.key] || seen.init || ""); }
function markSeen(t) {
  if (t.last_other_at && seen.tasks[t.key] !== t.last_other_at) { seen.tasks[t.key] = t.last_other_at; lsSet("seen", seen); }
}

// ---------- data ----------
function flatGroups(nodes, depth = 0, out = []) {
  for (const g of nodes) { out.push({ g, depth }); flatGroups(g.children, depth + 1, out); }
  return out;
}
function descendants(g, set = new Set()) { set.add(g.id); g.children.forEach((c) => descendants(c, set)); return set; }
function findGroup(id, nodes = state.board.groups) {
  for (const g of nodes) { if (g.id === id) return g; const r = findGroup(id, g.children); if (r) return r; }
  return null;
}
async function refresh() {
  const b = await api("GET", "/api/board");
  state.board = b; state.cursor = b.last_event;
  if (seen.init === null) { seen.init = b.tasks.reduce((m, t) => (t.last_other_at > m ? t.last_other_at : m), ""); lsSet("seen", seen); }
  render();
  if (sheetCtl) await sheetCtl.reload();
}
async function poll() {
  if (!state.board || document.hidden) return;
  try {
    const r = await api("GET", `/api/events?since=${state.cursor}&limit=500`);
    if (r.events.length) { await refresh(); }
  } catch (e) { /* offline: try again next time */ }
}

function visibleTasks() {
  const b = state.board;
  let ids = null;
  const gsel = state.gsub ?? state.gtop;
  if (gsel !== null) { const g = findGroup(gsel); if (g) ids = descendants(g); }
  const q = state.q.trim().toLowerCase();
  const byKey = new Map(b.tasks.map((t) => [t.id, t]));
  let list = b.tasks.filter((t) => (!ids || ids.has(t.group_id)));
  if (q) {
    list = list.filter((t) => (t.key + " " + t.title + " " + t.description + " " + t.assignee + " " + t.model).toLowerCase().includes(q));
  }
  return { list, byKey };
}

// ---------- chips ----------
function chips() {
  const wrap = h("div");
  const top = h("div", { class: "chips" });
  const mk = (label, on, fn, cls) => h("button", { class: "chip" + (on ? " on" : ""), type: "button", onclick: fn, text: label });
  top.append(mk("All", state.gtop === null, () => { state.gtop = null; state.gsub = null; render(); }));
  for (const g of state.board.groups) if (!g.archived) top.append(mk(g.name, state.gtop === g.id, () => { state.gtop = g.id; state.gsub = null; render(); }));
  wrap.append(top);
  const g = state.gtop !== null ? findGroup(state.gtop) : null;
  if (g && g.children.length) {
    const sub = h("div", { class: "chips sub" });
    sub.append(mk("All of " + g.name, state.gsub === null, () => { state.gsub = null; render(); }));
    for (const c of g.children) sub.append(mk(c.name, state.gsub === c.id, () => { state.gsub = c.id; render(); }));
    wrap.append(sub);
  }
  return wrap;
}

function taskMeta(t) {
  const m = h("div", { class: "meta" }, h("span", { class: "key", text: t.key }));
  if (t.priority !== "normal") m.append(h("span", { class: "tag " + t.priority, text: t.priority }));
  if (t.kind === "bug" || t.kind === "research") m.append(h("span", { class: "tag", text: t.kind }));
  if (t.assignee || t.model) m.append(h("span", { text: [t.assignee && "@" + t.assignee, t.model].filter(Boolean).join(" ") }));
  if (t.blocked) m.append(h("span", { class: "tag blocked", title: `Waiting on ${t.open_deps} task${t.open_deps > 1 ? "s" : ""}`, text: "blocked" }));
  if (t.subtasks) m.append(h("span", { class: "tag prog" + (t.subtasks_done === t.subtasks ? " all" : ""), title: "Subtasks done or closed", text: `${t.subtasks_done}/${t.subtasks}` }));
  if (t.comments) m.append(h("span", { text: `${t.comments} comment${t.comments > 1 ? "s" : ""}` }));
  return m;
}

// ---------- board ----------
const collapsedCols = ls("cols", { done: true, closed: true, backlog: false });
function boardView() {
  const root = h("div");
  root.append(chips());
  const { list } = visibleTasks();
  const board = h("div", { class: "board" });
  for (const s of STATUSES) {
    const ts = list.filter((t) => t.status === s).sort((a, b) => (b.updated_at > a.updated_at ? 1 : -1));
    const col = h("section", { class: "col col-" + s + (collapsedCols[s] ? " collapsed" : "") });
    col.append(h("button", { class: "colh", type: "button", onclick: () => { collapsedCols[s] = !collapsedCols[s]; lsSet("cols", collapsedCols); col.classList.toggle("collapsed"); } },
      h("span", { class: "sdot s-" + s }), h("span", { text: STATUS_LABEL[s] }), h("span", { class: "n", text: String(ts.length) }), h("span", { class: "caret", text: "▾" })));
    const cards = h("div", { class: "cards" });
    for (const t of ts) {
      cards.append(h("button", { class: "card" + (t.status === "closed" ? " closed" : ""), type: "button", onclick: () => openTask(t.key) },
        isUnseen(t) && h("span", { class: "unseen", title: "New activity" }),
        h("span", { class: "t", text: t.title }), taskMeta(t),
        t.group_path && h("div", { class: "meta", text: t.group_path.replace(/\//g, " › ") })));
    }
    if (!ts.length) cards.append(h("div", { class: "empty", text: "Nothing here" }));
    col.append(cards); board.append(col);
  }
  root.append(board);
  return root;
}

// ---------- groups tree ----------
const collapsedG = ls("gcollapsed", {});
function groupsView() {
  const root = h("div");
  const { list, byKey } = visibleTasks();
  const q = state.q.trim();
  const keep = new Set(list.map((t) => t.id));
  if (q) for (const t of list) { let p = t.parent_id; while (p) { keep.add(p); p = byKey.get(p)?.parent_id; } }
  const kids = new Map();
  for (const t of state.board.tasks) if (t.parent_id && keep.has(t.id) && (q || true)) { (kids.get(t.parent_id) || kids.set(t.parent_id, []).get(t.parent_id)).push(t); }
  const tree = h("div", { class: "tree" });
  root.append(h("div", { class: "chips" },
    h("button", { class: "chip", type: "button", onclick: () => newGroup(null), text: "+ Group" }),
    h("button", { class: "chip", type: "button", onclick: () => collapseAll(), text: "Collapse all" })));

  const taskNode = (t) => {
    const ch = kids.get(t.id) || [];
    const key = "t" + t.id;
    const wrap = h("div", { class: collapsedG[key] ? "collapsed" : "" });
    const row = h("div", { class: "row" + (t.status === "closed" ? " closed" : "") },
      ch.length ? h("button", { class: "caret link", type: "button", "aria-label": "Toggle subtasks", text: "▾", onclick: (e) => { e.stopPropagation(); collapsedG[key] = !collapsedG[key]; lsSet("gcollapsed", collapsedG); wrap.classList.toggle("collapsed"); } }) : h("span", { class: "caret" }),
      h("span", { class: "sdot s-" + t.status, title: STATUS_LABEL[t.status] }),
      h("span", { class: "t" }, h("span", { text: t.title }), " ", taskMeta(t)),
      isUnseen(t) && h("span", { class: "unseen" }));
    row.addEventListener("click", () => openTask(t.key));
    row.style.cursor = "pointer";
    wrap.append(row);
    if (ch.length) wrap.append(h("div", { class: "kids" }, ch.map(taskNode)));
    return wrap;
  };
  const rootTasks = (gid) => list.length === 0 && !q ? [] : state.board.tasks.filter((t) => t.group_id === gid && keep.has(t.id) && !(t.parent_id && keep.has(t.parent_id)));
  const groupNode = (g) => {
    const key = "g" + g.id;
    const sel = state.gtop === null ? null : descendants(findGroup(state.gsub ?? state.gtop));
    if (sel && !sel.has(g.id) && !contains(g, sel)) return null;
    const ts = rootTasks(g.id);
    const childNodes = g.children.filter((c) => !c.archived).map(groupNode).filter(Boolean);
    if (q && !ts.length && !childNodes.length) return null;
    const wrap = h("div", { class: "gwrap" + (collapsedG[key] ? " collapsed" : "") });
    const total = state.board.tasks.filter((t) => t.group_id === g.id).length;
    wrap.append(h("div", { class: "row group", onclick: () => { collapsedG[key] = !collapsedG[key]; lsSet("gcollapsed", collapsedG); wrap.classList.toggle("collapsed"); } },
      h("span", { class: "caret", text: "▾" }), h("span", { class: "t" }, g.name, " ", h("span", { class: "count", text: String(total) })),
      h("span", { class: "acts" },
        h("button", { type: "button", "aria-label": "Add task", title: "Add task", text: "+ task", onclick: (e) => { e.stopPropagation(); newTask(g.id); } }),
        h("button", { type: "button", "aria-label": "Add subgroup", title: "Add subgroup", text: "+ group", onclick: (e) => { e.stopPropagation(); newGroup(g.id); } }))));
    const k = h("div", { class: "kids" });
    if (g.description) k.append(h("div", { class: "empty", text: g.description }));
    k.append(...childNodes, ...ts.map(taskNode));
    if (!childNodes.length && !ts.length && !g.description) k.append(h("div", { class: "empty", text: "Empty" }));
    wrap.append(k);
    return wrap;
  };
  const contains = (g, set) => g.children.some((c) => set.has(c.id) || contains(c, set));
  for (const g of state.board.groups.filter((x) => !x.archived)) { const n = groupNode(g); if (n) tree.append(n); }
  const loose = state.gtop === null ? rootTasks(null) : [];
  if (loose.length) {
    const key = "g-none";
    const wrap = h("div", { class: "gwrap" + (collapsedG[key] ? " collapsed" : "") });
    wrap.append(h("div", { class: "row group", onclick: () => { collapsedG[key] = !collapsedG[key]; lsSet("gcollapsed", collapsedG); wrap.classList.toggle("collapsed"); } },
      h("span", { class: "caret", text: "▾" }), h("span", { class: "t" }, "No group ", h("span", { class: "count", text: String(loose.length) })),
      h("span", { class: "acts" }, h("button", { type: "button", text: "+ task", onclick: (e) => { e.stopPropagation(); newTask(null); } }))));
    wrap.append(h("div", { class: "kids" }, loose.map(taskNode)));
    tree.append(wrap);
  }
  if (!tree.children.length) tree.append(h("div", { class: "empty", text: q ? "No matches." : "No groups yet. Add one with + Group." }));
  root.append(tree);
  return root;
}
function collapseAll() {
  const walk = (ns) => ns.forEach((g) => { collapsedG["g" + g.id] = true; walk(g.children); });
  walk(state.board.groups); lsSet("gcollapsed", collapsedG); render();
}

// ---------- render ----------
function render() {
  if (!state.board) return;
  for (const b of document.querySelectorAll("#tabs button")) b.setAttribute("aria-selected", String(b.dataset.view === state.view));
  const y = window.scrollY;
  const v = $("#view");
  v.replaceChildren(state.view === "dashboard" ? dashboardView() : state.view === "board" ? boardView() : groupsView());
  window.scrollTo(0, y);
}

// ---------- modal ----------
function openModal({ title, fields, submit, onSubmit }) {
  const m = $("#modal");
  const form = h("form", { class: "dlg" });
  const inputs = {};
  const grid = h("div", { class: "fields" });
  for (const f of fields) {
    let el;
    if (f.type === "select") el = h("select", {}, f.options.map(([v, l]) => h("option", { value: v, text: l })));
    else if (f.type === "textarea") el = h("textarea", { placeholder: f.placeholder || "" });
    else el = h("input", { type: "text", placeholder: f.placeholder || "", autocomplete: "off" });
    el.value = f.value ?? "";
    inputs[f.name] = el;
    grid.append(h("label", { class: f.wide ? "wide" : "" }, f.label, el));
  }
  const err = h("div", { class: "err" });
  const close = () => { m.hidden = true; m.replaceChildren(); };
  const btn = h("button", { class: "primary", type: "submit", text: submit });
  form.append(h("h3", { text: title }), grid, err, h("div", { class: "btns" }, h("button", { class: "ghost", type: "button", text: "Cancel", onclick: close }), btn));
  form.addEventListener("submit", async (e) => {
    e.preventDefault(); btn.disabled = true; err.textContent = "";
    try { const vals = {}; for (const k in inputs) vals[k] = inputs[k].value; await onSubmit(vals); close(); }
    catch (x) { err.textContent = x.message; btn.disabled = false; }
  });
  m.addEventListener("click", (e) => { if (e.target === m) close(); }, { once: true });
  m.replaceChildren(form); m.hidden = false;
  setTimeout(() => form.querySelector("input,textarea")?.focus(), 30);
}
function groupOptions(blank = "No group") {
  return [["", blank], ...flatGroups(state.board.groups).filter((x) => !x.g.archived).map(({ g, depth }) => [String(g.id), "  ".repeat(depth) + g.name])];
}
function newGroup(parentId) {
  const p = parentId ? findGroup(parentId) : null;
  openModal({
    title: p ? `New subgroup in ${p.name}` : "New group", submit: "Create",
    fields: [{ name: "name", label: "Name", wide: true }, { name: "description", label: "Description", type: "textarea", wide: true }],
    onSubmit: async (v) => { await api("POST", "/api/groups", { name: v.name, description: v.description, parent_id: parentId }); await refresh(); },
  });
}
function newTask(groupId) {
  if (groupId === undefined) groupId = state.gsub ?? state.gtop;
  openModal({
    title: "New task", submit: "Create",
    fields: [
      { name: "title", label: "Title", wide: true },
      { name: "description", label: "Description (markdown)", type: "textarea", wide: true },
      { name: "group_id", label: "Group", type: "select", options: groupOptions(), value: groupId ? String(groupId) : "" },
      { name: "status", label: "Status", type: "select", options: STATUSES.map((s) => [s, STATUS_LABEL[s]]), value: "todo" },
      { name: "priority", label: "Priority", type: "select", options: PRIORITIES.map((s) => [s, s]), value: "normal" },
      { name: "kind", label: "Kind", type: "select", options: KINDS.map((s) => [s, s]), value: "feature" },
      { name: "assignee", label: "Assignee", value: "claude" },
      { name: "model", label: "Model", type: "select", options: MODELS.map((s) => [s, s || "(any)"]), value: "" },
    ],
    onSubmit: async (v) => {
      const t = await api("POST", "/api/tasks", { ...v, group_id: v.group_id ? Number(v.group_id) : null });
      await refresh(); openTask(t.key);
    },
  });
}

// ---------- task sheet ----------
let pushed = false;
function openTask(key) { pushed = true; location.hash = key; }
function closeSheet() {
  history.replaceState(null, "", location.pathname + location.search);
  hideSheet();
}
function hideSheet() { $("#sheet").hidden = true; $("#sheet").replaceChildren(); sheetCtl = null; state.open = null; document.body.style.overflow = ""; render(); }
function route() {
  const m = location.hash.match(/^#(P-\d+)$/);
  if (m && state.board) showSheet(m[1]); else if (!m && !$("#sheet").hidden) hideSheet();
}

function showSheet(key) {
  if (sheetCtl && sheetCtl.key === key) return;
  state.open = key;
  const sheet = $("#sheet");
  sheet.hidden = false;
  if (matchMedia("(max-width: 759px)").matches) document.body.style.overflow = "hidden";
  sheet.replaceChildren(h("div", { class: "sheet-body empty", text: "Loading…" }));
  sheet.scrollTop = 0;
  const ctl = (sheetCtl = buildSheet(key, sheet));
  ctl.reload().catch((e) => { sheet.replaceChildren(h("div", { class: "sheet-body" }, h("p", { class: "err", text: e.message }), h("button", { class: "ghost", onclick: closeSheet, text: "Close" }))); });
}

// A searchable list of tasks in the modal; `pick(task)` runs when one is chosen.
function pickTask({ title, hint, candidates, note, pick }) {
  const m = $("#modal");
  const close = () => { m.hidden = true; m.replaceChildren(); };
  const search = h("input", { type: "search", placeholder: "Search by key or title", autocomplete: "off", "aria-label": "Search tasks", enterkeyhint: "search" });
  const list = h("div", { class: "pick-list" });
  const err = h("div", { class: "err" });
  const paintList = () => {
    const q = search.value.trim().toLowerCase();
    const hits = candidates.filter((t) => !q || (t.key + " " + t.title).toLowerCase().includes(q)).slice(0, 60);
    list.replaceChildren(...hits.map((t) => h("button", { class: "sub-row", type: "button", onclick: async () => {
      err.textContent = "";
      try { await pick(t); close(); } catch (e) { err.textContent = e.message; }
    } }, h("span", { class: "sdot s-" + t.status, title: STATUS_LABEL[t.status] }),
      h("span", { class: "t", style: "flex:1" }, t.title, note && note(t) ? h("span", { class: "sub-note", text: note(t) }) : null),
      h("span", { class: "key", text: t.key }))));
    if (!hits.length) list.append(h("div", { class: "empty", text: candidates.length ? "No open task matches." : "No open task can be linked here." }));
  };
  search.addEventListener("input", paintList);
  const form = h("form", { class: "dlg" }, h("h3", { text: title }), hint && h("p", { class: "hint", text: hint }), search, list, err,
    h("div", { class: "btns" }, h("button", { class: "ghost", type: "button", text: "Cancel", onclick: close })));
  form.addEventListener("submit", (e) => { e.preventDefault(); list.querySelector("button")?.click(); });
  m.addEventListener("click", (e) => { if (e.target === m) close(); }, { once: true });
  m.replaceChildren(form); m.hidden = false; paintList();
  setTimeout(() => search.focus(), 30);
}
// Every task that has to be done before `id`: its dependencies and subtasks, and theirs in turn (as the server checks cycles).
function mustPrecede(id) {
  const kids = new Map(), deps = new Map();
  for (const t of state.board.tasks) if (t.parent_id) (kids.get(t.parent_id) || kids.set(t.parent_id, []).get(t.parent_id)).push(t.id);
  for (const [a, b] of state.board.dependencies || []) (deps.get(a) || deps.set(a, []).get(a)).push(b);
  const seen = new Set(), stack = [id];
  while (stack.length) { const x = stack.pop(); for (const y of [...(kids.get(x) || []), ...(deps.get(x) || [])]) if (!seen.has(y)) { seen.add(y); stack.push(y); } }
  return seen;
}
// Tasks still open (neither done nor closed), newest first: the pickers' candidates.
const openTasks = () => state.board.tasks.filter((t) => !RESOLVED.includes(t.status)).sort((a, b) => b.id - a.id);

function selectField(label, opts, onChange, wide) {
  const sel = h("select", {}, opts.map(([v, l]) => h("option", { value: v, text: l })));
  sel.addEventListener("change", () => onChange(sel.value));
  return { sel, el: h("label", { class: wide ? "wide" : "" }, label, sel) };
}

function buildSheet(key, sheet) {
  let task = null, editingTitle = false, editingDesc = false;
  const files = [];
  const patch = async (body) => {
    try { task = await api("PATCH", `/api/tasks/${key}`, body); await refreshBoardOnly(); paint(); }
    catch (e) { toast(e.message); paint(true); }
  };
  async function refreshBoardOnly() { const b = await api("GET", "/api/board"); state.board = b; state.cursor = b.last_event; render(); }

  const crumbs = h("div", { class: "crumbs" });
  const titleBox = h("div");
  const descBox = h("div");
  const fStatus = selectField("Status", STATUSES.map((s) => [s, STATUS_LABEL[s]]), (v) => patch({ status: v }));
  const fPrio = selectField("Priority", PRIORITIES.map((s) => [s, s]), (v) => patch({ priority: v }));
  const fKind = selectField("Kind", KINDS.map((s) => [s, s]), (v) => patch({ kind: v }));
  const fModel = selectField("Model", MODELS.map((s) => [s, s || "(any)"]), (v) => patch({ model: v }));
  const fGroup = selectField("Group", groupOptions(), (v) => patch({ group_id: v ? Number(v) : null }), true);
  const assignee = h("input", { type: "text", autocomplete: "off", placeholder: "user, claude, agent name" });
  assignee.addEventListener("change", () => patch({ assignee: assignee.value }));
  const fields = h("div", { class: "fields" }, fStatus.el, fPrio.el, fKind.el, fModel.el, h("label", {}, "Assignee", assignee), fGroup.el);
  const parentBox = h("div"), subBox = h("div"), depBox = h("div"), blocksBox = h("div");
  const parentHead = h("h2", { class: "sec", text: "Parent" }), subHead = h("h2", { class: "sec" }), depHead = h("h2", { class: "sec" }), blocksHead = h("h2", { class: "sec", text: "Blocks" });
  const subHint = h("div", { class: "hint" });
  const parentBtns = h("div", { class: "addline" }), subBtns = h("div", { class: "addline" }), depBtns = h("div", { class: "addline" });
  const attBox = h("div"), comBox = h("div");
  const link = async (method, path, body) => { try { await api(method, path, body); await refresh(); } catch (e) { toast(e.message); } };
  const linkBtn = (text, fn) => h("button", { class: "ghost", type: "button", text, onclick: fn });
  const cycleFree = (first, then) => first !== then && !mustPrecede(first).has(then);
  const pickParent = () => {
    const me = task.id;
    pickTask({ title: `Set parent of ${key}`, hint: "The parent can't be done before all its subtasks are done or closed.",
      candidates: openTasks().filter((t) => t.id !== task.parent_id && cycleFree(me, t.id)),
      pick: async (t) => { await api("PUT", `/api/tasks/${key}/parent`, { parent: t.key }); await refresh(); } });
  };
  const pickSub = () => {
    const me = task.id;
    pickTask({ title: `Add a subtask to ${key}`, hint: "Pick an open task to become a child of this one.",
      candidates: openTasks().filter((t) => t.parent_id !== me && cycleFree(t.id, me)),
      note: (t) => (t.parent_key ? `now under ${t.parent_key}` : ""),
      pick: async (t) => { await api("PUT", `/api/tasks/${t.key}/parent`, { parent: key }); await refresh(); } });
  };
  const pickDep = () => {
    const me = task.id, have = new Set(task.depends_on.map((x) => x.id));
    pickTask({ title: `${key} depends on…`, hint: "This task can't be done until the one you pick is done or closed.",
      candidates: openTasks().filter((t) => !have.has(t.id) && cycleFree(t.id, me)),
      pick: async (t) => { await api("POST", `/api/tasks/${key}/dependencies`, { depends_on: t.key }); await refresh(); } });
  };
  const subInput = h("input", { type: "text", placeholder: "New subtask title", autocomplete: "off", enterkeyhint: "done" });
  const addSub = async () => {
    const title = subInput.value.trim(); if (!title) return;
    subInput.disabled = true;
    try { await api("POST", "/api/tasks", { title, parent: key }); subInput.value = ""; await refresh(); } catch (e) { toast(e.message); }
    subInput.disabled = false;
  };
  subInput.addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); addSub(); } });
  const histBox = h("div");

  // composer
  const body = h("textarea", { placeholder: "Write a comment (markdown)…", "aria-label": "Comment" });
  const picked = h("div", { class: "picked" });
  const input = h("input", { type: "file", accept: "image/*", multiple: true });
  const err = h("div", { class: "err" });
  const post = h("button", { class: "primary", type: "button", text: "Comment" });
  const showPicked = () => { picked.replaceChildren(...files.map((f, i) => h("span", { class: "tag" }, f.name + " ", h("button", { class: "link", type: "button", "aria-label": "Remove", text: "×", onclick: () => { files.splice(i, 1); showPicked(); } })))); };
  input.addEventListener("change", () => { for (const f of input.files) files.push(f); input.value = ""; showPicked(); });
  async function upload(f, commentId) {
    if (f.size > 15 * 1024 * 1024) throw new Error(`${f.name} is over 15 MB`);
    const hd = { "X-Filename": encodeURIComponent(f.name || "photo.jpg") };
    if (commentId) hd["X-Comment"] = String(commentId);
    await api("POST", `/api/tasks/${key}/attachments`, f, hd);
  }
  post.addEventListener("click", async () => {
    const text = body.value.trim();
    if (!text && !files.length) return;
    post.disabled = true; err.textContent = "";
    try {
      const c = await api("POST", `/api/tasks/${key}/comments`, { body: text || "(image)" });
      body.value = "";
      const todo = files.splice(0); showPicked();
      for (const f of todo) { try { await upload(f, c.id); } catch (e) { err.textContent = e.message; } }
      await refresh();
    } catch (e) { err.textContent = e.message; }
    post.disabled = false;
  });
  const composer = h("div", { class: "composer" }, body, picked,
    h("div", { class: "bar" }, h("label", { class: "filebtn" }, "Attach image", input), post), err);

  const taskInput = h("input", { type: "file", accept: "image/*", multiple: true });
  taskInput.addEventListener("change", async () => {
    const fs = [...taskInput.files]; taskInput.value = "";
    for (const f of fs) { try { await upload(f, null); } catch (e) { toast(e.message); } }
    await refresh();
  });

  sheet.replaceChildren(
    h("div", { class: "sheet-bar" }, crumbs, h("button", { class: "ghost", type: "button", "aria-label": "Close", text: "✕", onclick: closeSheet })),
    h("div", { class: "sheet-body" }, titleBox, descBox, fields,
      parentHead, parentBox, parentBtns,
      subHead, subHint, subBox, subBtns, h("div", { class: "addline" }, subInput, h("button", { class: "ghost", type: "button", text: "Create", onclick: addSub })),
      depHead, depBox, depBtns,
      blocksHead, blocksBox,
      h("h2", { class: "sec" }, "Attachments ", h("label", { class: "filebtn" }, "+ image", taskInput)), attBox,
      h("h2", { class: "sec", text: "Comments" }), comBox, composer,
      h("details", { class: "hist" }, h("summary", { text: "History" }), histBox)));

  function thumbs(list) {
    return h("div", { class: "thumbs" }, list.map((a) => h("a", { href: a.url, target: "_blank", rel: "noopener", title: a.filename, onclick: openViewer }, h("img", { src: a.url, alt: a.filename, loading: "lazy" }))));
  }

  function paint(force) {
    const t = task;
    crumbs.replaceChildren(...[...t.ancestors.flatMap((a) => [h("a", { href: "#" + a.key, text: a.key }), " › "]), t.key, t.group_path ? "  ·  " + t.group_path.replace(/\//g, " › ") : ""]);
    if (!editingTitle) {
      titleBox.replaceChildren(h("h1", { class: "title", title: "Click to edit", text: t.title, onclick: () => {
        editingTitle = true;
        const inp = h("input", { class: "title-edit", type: "text", value: t.title, maxlength: 200 });
        const done = async (save) => { editingTitle = false; if (save && inp.value.trim() && inp.value.trim() !== task.title) await patch({ title: inp.value.trim() }); else paint(); };
        inp.addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); inp.blur(); } if (e.key === "Escape") { inp.value = task.title; inp.blur(); } });
        inp.addEventListener("blur", () => done(true));
        titleBox.replaceChildren(inp); inp.focus();
      } }));
    }
    if (!editingDesc) {
      const empty = !t.description.trim();
      const view = h("div", { class: "desc" + (empty ? " placeholder" : ""), title: "Click to edit" }, empty ? "Add a description…" : md(t.description));
      view.addEventListener("click", (e) => {
        if (e.target.closest("a")) return;
        editingDesc = true;
        const ta = h("textarea", { "aria-label": "Description" }); ta.value = t.description; ta.style.minHeight = "160px";
        const stop = () => { editingDesc = false; paint(); };
        descBox.replaceChildren(ta, h("div", { class: "addline" }, h("button", { class: "primary", type: "button", text: "Save", onclick: async () => { editingDesc = false; await patch({ description: ta.value }); } }), h("button", { class: "ghost", type: "button", text: "Cancel", onclick: stop })));
        ta.focus();
      });
      descBox.replaceChildren(view);
    }
    const setSel = (f, v) => { if (force || document.activeElement !== f.sel) f.sel.value = v; };
    setSel(fStatus, t.status); setSel(fPrio, t.priority); setSel(fKind, t.kind); setSel(fModel, t.model);
    fGroup.sel.replaceChildren(...groupOptions().map(([v, l]) => h("option", { value: v, text: l })));
    setSel(fGroup, t.group_id ? String(t.group_id) : "");
    if (force || document.activeElement !== assignee) assignee.value = t.assignee;

    // links: each row opens its task; the × removes the link (never the task)
    const linkRow = (x, onRemove, label) => h("div", { class: "link-row" + (x.status === "closed" ? " closed" : "") },
      h("button", { class: "sub-row", type: "button", onclick: () => openTask(x.key) },
        h("span", { class: "sdot s-" + x.status, title: STATUS_LABEL[x.status] }), h("span", { class: "t", text: x.title, style: "flex:1" }),
        h("span", { class: "st", text: label || STATUS_LABEL[x.status] }), h("span", { class: "key", text: x.key })),
      h("button", { class: "ghost x", type: "button", "aria-label": `Remove link to ${x.key}`, title: "Remove the link", text: "×", onclick: onRemove }));
    const none = (text) => h("div", { class: "empty", text });
    parentHead.replaceChildren("Parent");
    parentBox.replaceChildren(t.parent ? linkRow(t.parent, () => link("DELETE", `/api/tasks/${key}/parent`)) : none("None"));
    parentBtns.replaceChildren(linkBtn(t.parent ? "Change parent…" : "Set parent…", pickParent));
    const subOpen = t.subtasks_list.filter((s) => !RESOLVED.includes(s.status)).length;
    subHead.replaceChildren(...["Subtasks", t.subtasks_list.length ? h("span", { class: "tag prog" + (subOpen ? "" : " all"), text: `${t.subtasks_done}/${t.subtasks_list.length}` }) : null].filter(Boolean));
    subHint.textContent = subOpen && !RESOLVED.includes(t.status) ? `${subOpen} still open: this can't be done until they are done or closed.` : "";
    subBox.replaceChildren(...(t.subtasks_list.length ? t.subtasks_list.map((s) => linkRow(s, () => link("DELETE", `/api/tasks/${s.key}/parent`))) : [none("None")]));
    subBtns.replaceChildren(linkBtn("Add subtask…", pickSub));
    depHead.replaceChildren(...["Depends on", t.blocked ? h("span", { class: "tag blocked", text: `blocked by ${t.blocked_by.join(", ")}` }) : null].filter(Boolean));
    depBox.replaceChildren(...(t.depends_on.length ? t.depends_on.map((x) => linkRow(x, () => link("DELETE", `/api/tasks/${key}/dependencies/${x.key}`))) : [none("None")]));
    depBtns.replaceChildren(linkBtn("Add dependency…", pickDep));
    blocksBox.replaceChildren(...(t.blocks.length ? t.blocks.map((x) => linkRow(x, () => link("DELETE", `/api/tasks/${x.key}/dependencies/${key}`))) : [none("None")]));
    const loose = t.attachments_list.filter((a) => !a.comment_id);
    attBox.replaceChildren(loose.length ? thumbs(loose) : h("div", { class: "empty", text: "None" }));

    const byC = {};
    for (const a of t.attachments_list) if (a.comment_id) (byC[a.comment_id] ||= []).push(a);
    comBox.replaceChildren(...t.comments_list.map((c) => {
      const badge = h("span", { class: "badge" + (c.author === "user" ? " you" : ""), text: who(c.author) });
      const model = c.author !== "user" && c.author === t.assignee && t.model ? h("span", { text: t.model }) : null;
      const el = h("div", { class: "comment" + (c.author === "user" ? " mine" : "") }, h("div", { class: "who" }, badge, model, timeEl(c.created_at)), md(c.body));
      if (byC[c.id]) el.append(thumbs(byC[c.id]));
      return el;
    }));
    if (!t.comments_list.length) comBox.append(h("div", { class: "empty", text: "No comments yet" }));
    histBox.replaceChildren(...t.events_list.map((e) => h("div", { class: "ev" }, `${who(e.actor)} · ${e.kind.replaceAll("_", " ")} · ${e.summary} · `, timeEl(e.at))));
    markSeen(t);
  }

  return {
    key,
    async reload() {
      task = await api("GET", `/api/tasks/${key}`);
      paint();
    },
  };
}

// ---------- boot ----------
async function boot() {
  // the dashboard is the first view; #board and #groups open those instead
  state.view = location.hash === "#groups" ? "groups" : location.hash === "#board" ? "board" : "dashboard";
  for (const b of document.querySelectorAll("#tabs button")) b.addEventListener("click", () => { state.view = b.dataset.view; lsSet("view", state.view); render(); });
  $("#search").addEventListener("input", (e) => { state.q = e.target.value; render(); });
  $("#new-task").addEventListener("click", () => (state.board ? newTask() : null));
  window.addEventListener("hashchange", route);
  document.addEventListener("keydown", (e) => { if (e.key === "Escape" && !$("#modal").hidden) { $("#modal").hidden = true; $("#modal").replaceChildren(); } else if (e.key === "Escape" && !$("#sheet").hidden && !/INPUT|TEXTAREA/.test(document.activeElement.tagName)) closeSheet(); });
  document.addEventListener("visibilitychange", () => { if (!document.hidden) poll(); });
  try { await refresh(); } catch (e) { $("#view").replaceChildren(h("p", { class: "err", text: "Could not load: " + e.message })); }
  route();
  setInterval(poll, 10000);
}
boot();
