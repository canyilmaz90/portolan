"use strict";
// The dashboard: the page's first view. Loaded before app.js, whose helpers (h, api, rel, ...) it uses when called.
// Each part has its own endpoint (/api/dash/<part>) and paints itself when it arrives, so a slow one never holds the rest.
// DOM nodes only, as in app.js: no innerHTML.
const DASH_PARTS = ["quota", "agents", "tasks", "prs", "repo"];
const dash = { data: {}, errors: {}, at: 0, boxes: {}, busy: false };

// ---------- helpers ----------
function dur(s) {
  s = Math.max(0, Math.round(s));
  const d = Math.floor(s / 86400), hh = Math.floor((s % 86400) / 3600), m = Math.floor((s % 3600) / 60);
  if (d) return hh ? `${d} d ${hh} h` : `${d} d`;
  if (hh) return m ? `${hh} h ${m} min` : `${hh} h`;
  return m ? `${m} min` : "< 1 min";
}
function tok(n) { n = Number(n) || 0; return n >= 1e6 ? (n / 1e6).toFixed(1) + " M" : n >= 1e3 ? Math.round(n / 1e3) + " k" : String(n); }
function agoSec(sec) { return rel(new Date(sec * 1000).toISOString()); }
const SVG = "http://www.w3.org/2000/svg";
function svg(tag, attrs, ...kids) {
  const el = document.createElementNS(SVG, tag);
  for (const [k, v] of Object.entries(attrs || {})) el.setAttribute(k, v);
  for (const c of kids.flat()) if (c) el.append(c.nodeType ? c : document.createTextNode(String(c)));
  return el;
}
function card(title, body, note) {
  return h("section", { class: "dcard" }, h("h2", { class: "dh" }, h("span", { text: title }), note ? h("span", { class: "dnote", text: note }) : null), body);
}
const taskLink = (k) => h("a", { class: "key", href: "#" + k, text: k });
const emptyNote = (t) => h("div", { class: "empty", text: t });

// ---------- account limits ----------
const WSTATE = {
  under: "under-used: allowance is lost at the reset",
  over: "ahead of an even spend",
  even: "on an even pace",
  out: "used up",
  idle: "not started",
};
function windowRow(w, now) {
  const pct = Math.round(w.used * 100);
  const live = w.state !== "idle";
  const left = w.resets - now;
  const bar = h("div", { class: "bar s-" + w.state, role: "img", "aria-label": `${w.name}: ${pct}% used, ${Math.round(w.elapsed * 100)}% of the time gone` },
    h("div", { class: "fill", style: `width:${Math.max(w.used * 100, live && w.used > 0 ? 1.5 : 0)}%` }),
    live ? h("div", { class: "pace", style: `left:${w.elapsed * 100}%`, title: `even pace: ${Math.round(w.elapsed * 100)}% of the window is gone` }) : null);
  return h("div", { class: "win" },
    h("div", { class: "wtop" }, h("b", { text: w.name }),
      h("span", { class: "wnum", text: live ? `${pct}% used` : "not started" }),
      h("span", { class: "wreset", text: live ? `resets in ${dur(left)}` : "" })),
    bar,
    h("div", { class: "wstate s-" + w.state, text: live ? `${WSTATE[w.state]}` + (w.state === "under" ? ` (${Math.round((w.elapsed - w.used) * 100)} points behind the clock)` : "") : WSTATE.idle }));
}
function quotaCard(q) {
  const now = q.now;
  const pools = q.pools.map((p) => {
    const worst = p.windows.some((w) => w.state === "out") ? "out" : p.windows.some((w) => w.state === "under") ? "under" : "";
    return h("div", { class: "pool" + (worst ? " p-" + worst : "") },
      h("div", { class: "ptitle" }, h("b", { text: p.label }), h("span", { class: "key", text: p.id })),
      p.windows.length ? p.windows.map((w) => windowRow(w, now)) : h("div", { class: "empty", text: p.note || "no reading" }));
  });
  const err = Object.entries(q.errors || {}).map(([k, v]) => h("div", { class: "err", text: `${k}: ${v}` }));
  const read = `others read ${q.others_at ? agoSec(q.others_at) : "never"}, Claude's ${q.claude_at ? agoSec(q.claude_at) : "never"}`;
  return card("Account limits", h("div", {},
    h("div", { class: "pools" }, pools),
    h("div", { class: "legend" }, h("span", { class: "lg-pace" }), " the tick is an even pace (the share of the window's time already gone); a bar short of it is allowance that will be wasted at the reset."),
    err), read);
}

// ---------- agents ----------
function agentRow(r) {
  const running = r.state === "running" || r.state === "lost";
  const tags = [h("span", { class: "tag", text: r.pool }), r.model ? h("span", { class: "tag", text: r.model.replace(/^opencode(-go)?\//, "") }) : null];
  const stats = running ? [h("span", { text: `${dur(r.seconds)} so far` })] : [h("span", { text: `took ${dur(r.seconds)}` }), h("span", { text: agoSec(r.started) })];
  if (r.tokens.output || r.tokens.input) stats.push(h("span", { text: `${tok(r.tokens.output)} out · ${tok(r.tokens.input)} in` }));
  if (r.changed !== null && r.changed !== undefined) stats.push(h("span", { text: `${r.changed} file${r.changed === 1 ? "" : "s"}` }));
  if (r.exit) stats.push(h("span", { class: "bad", text: `exit ${r.exit}` }));
  return h("div", { class: "arow" + (running ? " running" : "") },
    h("div", { class: "atop" }, running ? h("span", { class: "pulse" + (r.state === "lost" ? " lost" : ""), title: r.state }) : null,
      r.key ? taskLink(r.key) : null, h("span", { class: "at", text: r.title }),
      r.pr ? h("a", { class: "pr-link", href: r.pr, target: "_blank", rel: "noopener noreferrer", text: "PR " + (r.pr.match(/(\d+)$/) || ["", "?"])[1] }) : null),
    h("div", { class: "meta" }, tags, stats, r.state === "lost" ? h("span", { class: "bad", text: "process gone" }) : null),
    r.warnings.length ? h("div", { class: "warns" }, r.warnings.map((w) => h("div", { text: "⚠ " + w }))) : null);
}
function agentsCard(a) {
  const body = h("div", {});
  body.append(h("div", { class: "sub", text: a.running.length ? `${a.running.length} running` : "Nothing running" }));
  for (const r of a.running) body.append(agentRow(r));
  body.append(h("div", { class: "sub", text: "Last finished" }));
  if (!a.finished.length) body.append(emptyNote("No runs yet."));
  for (const r of a.finished) body.append(agentRow(r));
  const wk = Object.entries(a.week_by_pool);
  if (wk.length) body.append(h("div", { class: "meta spend" }, "Last 7 days: ", wk.map(([p, s]) => h("span", { class: "tag", text: `${p} ${s.runs} runs · ${tok(s.output)} out` }))));
  return card("Agents at work", body, `${a.total} runs on record`);
}

// ---------- tasks ----------
const SCOL = { backlog: "--st-backlog", todo: "--st-todo", in_progress: "--st-in_progress", review: "--st-review", done: "--st-done", closed: "--st-closed" };
function countsStrip(t) {
  return h("div", { class: "counts" }, STATUSES.map((s) => h("div", { class: "cnt" },
    h("span", { class: "n", style: `color:var(${SCOL[s]})`, text: String(t.counts[s]) }), h("span", { class: "l", text: STATUS_LABEL[s] }))));
}
function dayChart(days) {
  const W = 336, H = 120, pl = 22, pb = 18, pt = 10, max = Math.max(1, ...days.map((d) => d.n));
  const bw = (W - pl) / days.length, ph = H - pb - pt;
  const root = svg("svg", { viewBox: `0 0 ${W} ${H}`, class: "chart", role: "img", "aria-label": "Tasks done per day over the last two weeks" });
  for (const v of [0, max]) root.append(svg("line", { x1: pl, x2: W, y1: pt + ph - (v / max) * ph, y2: pt + ph - (v / max) * ph, class: "grid" }), svg("text", { x: pl - 4, y: pt + ph - (v / max) * ph + 3, class: "ax", "text-anchor": "end" }, String(v)));
  days.forEach((d, i) => {
    const hh = (d.n / max) * ph;
    root.append(svg("rect", { x: pl + i * bw + 2, y: pt + ph - hh, width: bw - 4, height: Math.max(hh, d.n ? 1 : 0), rx: 2, class: "bar-done" }, svg("title", {}, `${d.day}: ${d.n} done`)));
    if (d.n) root.append(svg("text", { x: pl + i * bw + bw / 2, y: pt + ph - hh - 3, class: "ax", "text-anchor": "middle" }, String(d.n)));
  });
  for (const i of [0, Math.floor(days.length / 2), days.length - 1]) root.append(svg("text", { x: pl + i * bw + bw / 2, y: H - 4, class: "ax", "text-anchor": i === 0 ? "start" : i === days.length - 1 ? "end" : "middle" }, days[i].day.slice(5)));
  return root;
}
function hbars(rows) {
  if (!rows.length) return emptyNote("Nothing done yet.");
  const max = Math.max(...rows.map((r) => r.n));
  return h("div", { class: "hbars" }, rows.slice(0, 8).map((r) => h("div", { class: "hb" },
    h("span", { class: "hl", text: r.name, title: r.name }), h("span", { class: "hv" }, h("span", { class: "hf", style: `width:${(r.n / max) * 100}%` })), h("span", { class: "hn", text: String(r.n) }))));
}
function taskLine(r, right) {
  return h("div", { class: "tl" }, taskLink(r.key), h("a", { class: "tt", href: "#" + r.key, text: r.title }), h("span", { class: "tr", text: right }));
}
function tasksCards(t) {
  const out = [];
  out.push(card("Tasks", h("div", {}, countsStrip(t),
    h("div", { class: "meta spend" }, h("span", { text: `${t.done_last_7} done in the last 7 days` }),
      t.median_cycle !== null ? h("span", { text: `median ${dur(t.median_cycle)} from creation to done` }) : null)), `${t.total} in all`));
  out.push(card("Waiting for you", t.review.length ? h("div", {}, t.review.map((r) => taskLine(r, dur(r.waited)))) : emptyNote("Nothing waits for your review."),
    t.review.length ? "oldest first" : ""));
  if (t.blocked.length || t.stalled.length) {
    out.push(card("Blocked and stalled", h("div", {},
      t.blocked.map((r) => taskLine(r, `waits on ${r.open_deps}`)),
      t.stalled.map((r) => taskLine(r, `idle ${dur(r.idle)}`)),
      t.stalled.length ? h("div", { class: "hint", text: "Idle: in progress with no change for 12 hours or more." }) : null)));
  }
  out.push(card("Done per day", dayChart(t.done_per_day), "last 14 days"));
  out.push(card("Done by", h("div", {}, h("div", { class: "sub", text: "Assignee" }), hbars(t.done_by_assignee), h("div", { class: "sub", text: "Model" }), hbars(t.done_by_model))));
  out.push(card("Latest activity", h("div", { class: "acts-list" }, t.activity.map((e) => h("div", { class: "ev" },
    `${who(e.actor)} · ${e.kind.replaceAll("_", " ")} `, e.task ? taskLink(e.task) : null, ` ${e.summary} · `, timeEl(e.at))))));
  return out;
}

// ---------- pull requests and the repository ----------
function prsCard(p) {
  let body;
  if (p.unavailable) body = emptyNote("Pull requests are not available (gh is missing or offline).");
  else if (p.loading) body = emptyNote("Asking GitHub…");
  else if (!p.prs.length) body = emptyNote("No pull requests.");
  else body = h("div", {}, p.prs.slice(0, 12).map((r) => h("div", { class: "tl" },
    h("span", { class: "tag pr-" + String(r.state).toLowerCase(), text: String(r.state).toLowerCase() }),
    h("a", { class: "tt", href: r.url, target: "_blank", rel: "noopener noreferrer", text: `#${r.number} ${r.title}` }), h("span", { class: "tr" }, timeEl(r.updatedAt)))));
  return card("Pull requests", body, p.at ? `read ${agoSec(p.at)}` : "");
}
const SERIES = ["--accent", "--gilt", "--st-review", "--st-todo", "--danger"];
function benchChart(runs) {
  const keys = [];
  for (const r of runs) for (const k of Object.keys(r.modes)) if (/\/terrain$/.test(k) && !keys.includes(k)) keys.push(k);
  if (runs.length < 1 || !keys.length) return emptyNote("No bench runs recorded yet: scripts/check.sh notes one at each full run.");
  const W = 336, H = 130, pl = 28, pb = 18, pt = 8;
  let max = 0;
  for (const r of runs) for (const k of keys) if (r.modes[k] > max) max = r.modes[k];
  max = Math.ceil(max * 1.1 * 2) / 2 || 1;
  const x = (i) => pl + (runs.length === 1 ? (W - pl) / 2 : (i / (runs.length - 1)) * (W - pl - 6));
  const y = (v) => pt + (H - pb - pt) * (1 - v / max);
  const root = svg("svg", { viewBox: `0 0 ${W} ${H}`, class: "chart", role: "img", "aria-label": "GPU time in terrain mode, per bench run" });
  for (const v of [0, max]) root.append(svg("line", { x1: pl, x2: W, y1: y(v), y2: y(v), class: "grid" }), svg("text", { x: pl - 4, y: y(v) + 3, class: "ax", "text-anchor": "end" }, v.toFixed(1)));
  keys.forEach((k, ki) => {
    const pts = runs.map((r, i) => (k in r.modes ? [x(i), y(r.modes[k])] : null)).filter(Boolean);
    const col = `var(${SERIES[ki % SERIES.length]})`;
    root.append(svg("polyline", { points: pts.map((p) => p.join(",")).join(" "), fill: "none", stroke: col, "stroke-width": 2, "stroke-linejoin": "round" }));
    for (const p of pts) root.append(svg("circle", { cx: p[0], cy: p[1], r: 2.5, fill: col }));
  });
  root.append(svg("text", { x: pl, y: H - 4, class: "ax" }, runs[0].commit), svg("text", { x: W - 6, y: H - 4, class: "ax", "text-anchor": "end" }, runs[runs.length - 1].commit));
  const last = runs[runs.length - 1];
  const legend = h("div", { class: "meta spend" }, keys.map((k, ki) => h("span", { class: "lgi" }, h("span", { class: "sw", style: `background:var(${SERIES[ki % SERIES.length]})` }),
    `${k.replace("/terrain", "")} ${k in last.modes ? last.modes[k].toFixed(2) + " ms" : ""}`)));
  return h("div", {}, root, legend);
}
function repoCard(r) {
  const log = r.commits.length ? h("div", {}, r.commits.map((c) => h("div", { class: "tl" }, h("span", { class: "key", text: c.hash }),
    h("span", { class: "tt", text: c.subject }), h("span", { class: "tr", text: agoSec(c.at) })))) : emptyNote("No git history here.");
  return [card("Latest on main", log), card("GPU bench: terrain mode", benchChart(r.bench), "ms per frame, median")];
}

// ---------- assembling ----------
const PAINT = {
  quota: (d) => [quotaCard(d)],
  agents: (d) => [agentsCard(d)],
  tasks: (d) => tasksCards(d),
  prs: (d) => [prsCard(d)],
  repo: (d) => repoCard(d),
};
function dashPaint(part) {
  const box = dash.boxes[part];
  if (!box || !box.isConnected) return;
  if (dash.data[part]) {
    try { box.replaceChildren(...PAINT[part](dash.data[part])); } catch (e) { box.replaceChildren(h("div", { class: "dcard err", text: `${part}: ${e.message}` })); }
  } else if (dash.errors[part]) box.replaceChildren(h("div", { class: "dcard err", text: `${part}: ${dash.errors[part]}` }));
  else box.replaceChildren(h("div", { class: "dcard" }, emptyNote("Loading…")));
}
async function dashLoad() {
  if (dash.busy) return;
  dash.busy = true;
  try {
    await Promise.all(DASH_PARTS.map(async (p) => {
      try { dash.data[p] = await api("GET", "/api/dash/" + p); delete dash.errors[p]; } catch (e) { dash.errors[p] = e.message; }
      dashPaint(p);
    }));
    dash.at = Date.now();
    // the pull requests may still be on their way: ask again soon
    if (dash.data.prs && dash.data.prs.loading) setTimeout(() => { if (state.view === "dashboard") dashLoad(); }, 3000);
  } finally { dash.busy = false; }
}
function dashboardView() {
  const root = h("div", { class: "dash" });
  const cols = { quota: h("div", { class: "dwide" }), side: h("div", { class: "dcol" }), main: h("div", { class: "dcol" }) };
  dash.boxes = { quota: h("div", { class: "dbox" }), agents: h("div", { class: "dbox" }), tasks: h("div", { class: "dbox" }), prs: h("div", { class: "dbox" }), repo: h("div", { class: "dbox" }) };
  cols.quota.append(dash.boxes.quota);
  cols.main.append(dash.boxes.agents, dash.boxes.prs);
  cols.side.append(dash.boxes.tasks, dash.boxes.repo);
  root.append(cols.quota, h("div", { class: "dgrid" }, cols.main, cols.side));
  for (const p of DASH_PARTS) dashPaint(p);
  if (!dash.at || Date.now() - dash.at > 5000) dashLoad();
  return root;
}
setInterval(() => { if (typeof state !== "undefined" && state.view === "dashboard" && !document.hidden) dashLoad(); }, 30000);
