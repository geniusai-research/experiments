import { ClaudeEngine, DemoEngine, LocalEngine, DEFAULT_AXES, guessName } from "./engine.js";

// ------------------------------------------------------------------ DOM
const $ = (s) => document.querySelector(s);
const stage = $("#stage"), textEl = $("#text"), railEl = $("#rail"), lnumEl = $("#lnum"), ticksEl = $("#ticks");
const ov = $("#ov"), knob = $("#knob"), labelsEl = $("#labels"), statusEl = $("#status"), toastEl = $("#toast");

// ------------------------------------------------------------------ settings
// Storage can be missing or throw (sandboxed frames, private mode): never let it break the page.
const store = {
  get(k) { try { return localStorage.getItem(k); } catch { return null; } },
  set(k, v) { try { localStorage.setItem(k, v); } catch {} },
};
const settings = {
  engine: store.get("vs.engine") || "demo",
  key: store.get("vs.key") || "",
  model: store.get("vs.model") || "claude-opus-5-5",
  server: store.get("vs.server") || "http://localhost:8000",
  localModel: store.get("vs.localModel") || "",
  sound: store.get("vs.sound") !== "off",
};
let engine = makeEngine();
function makeEngine() {
  if (settings.engine === "local") return new LocalEngine({ url: settings.server, model: settings.localModel });
  if (settings.engine === "claude" && settings.key) return new ClaudeEngine({ apiKey: settings.key, model: settings.model });
  return new DemoEngine();
}
const isDemo = () => engine instanceof DemoEngine;
const isLocal = () => engine instanceof LocalEngine;
// true when the local server steers inside the model (steer_server.py), not through the prompt
const isRealSteer = () => isLocal() && serverInfo?.mode !== "prompt";
let modelAttn = null;   // per-word attention from the model (local engine only)
let serverInfo = null;  // /health of the local server

// ------------------------------------------------------------------ state
let text = "";
let tokens = [];          // { w, sp, s, e }
let sentences = [];       // { a, b } word index ranges
let spans = [];           // DOM spans per token
let rects = [];           // per token { x, y, w, h } in stage coords
let lines = [];           // { top, h, a, b }
let lineScore = [];
let pins = [];            // token indexes
let boxes = [];           // { id, a, b }
let vectors = [];         // { id, dim, pole, strength, poles }
let realized = [];        // { vid, a, b, conf }
let axes = null, axesAt = -1, axesLoading = false;
let renderedCount = 0;
let born = [];           // first render time per token, keeps the fade-in smooth across re-renders
let ghostAfter = null;    // token index during rewind preview
let gesture = null;
let gen = null;           // active generation { ctrl, startWord, targetY, ... }
let stats = { wps: 0, latency: 0, added: 0 };
let nextId = 1;
let knobPos = { x: 0, y: 0 };
let hoverVec = null;

// ------------------------------------------------------------------ text model
function tokenize() {
  tokens = [];
  const re = /(\S+)(\s*)/g;
  let m;
  while ((m = re.exec(text))) tokens.push({ w: m[1], sp: m[2], s: m.index, e: m.index + m[1].length });
  sentences = [];
  let a = 0;
  tokens.forEach((t, i) => {
    if (/[.!?]["'”’)\]]*$/.test(t.w) || i === tokens.length - 1) {
      sentences.push({ a, b: i });
      a = i + 1;
    }
  });
}
const sentenceOf = (i) => sentences.find((s) => i >= s.a && i <= s.b);
const tokenText = (a, b) => text.slice(tokens[a].s, tokens[b].e);

function truncateAfter(i) {
  // keep tokens[0..i]
  text = i < 0 ? "" : text.slice(0, tokens[i].e);
  tokenize();
  const n = tokens.length;
  boxes = boxes.filter((b) => b.b < n);
  realized = realized.filter((r) => r.b < n);
  renderedCount = Math.min(renderedCount, n);
  born.length = n;
  if (modelAttn) modelAttn = modelAttn.slice(0, n);
  refreshAttention();
}

// ------------------------------------------------------------------ attention (local TF-IDF)
const STOP = new Set(
  "the a an and or but of to in on at by for with from as is was were be been being it its this that these those he she they them his her their i me my we our you your not no so then than there here what which who whom when where why how all any each every some such into onto over under up down out off again once only own same too very can will just would could should had has have do did does doing one ones like about after before while through upon itself himself herself themselves if yet nor also even still more most much many other others another".split(" ")
);
function stem(w) {
  w = w.toLowerCase().replace(/[’']s$/, "").replace(/[^a-z]/g, "");
  if (w.length < 3 || STOP.has(w)) return null;
  for (const suf of ["ing", "ed", "es", "ly", "s"]) if (w.endsWith(suf) && w.length - suf.length >= 4) return w.slice(0, -suf.length);
  return w;
}

function computeAttention() {
  if (isLocal() && modelAttn) return modelAttention();
  const n = tokens.length;
  const stems = tokens.map((t) => stem(t.w));
  const F = Math.min(45, n);
  const frontStart = n - F;
  // document frequency over lines
  const df = new Map();
  for (const L of lines) {
    const seen = new Set();
    for (let i = L.a; i <= L.b; i++) if (stems[i] && !seen.has(stems[i])) { seen.add(stems[i]); df.set(stems[i], (df.get(stems[i]) || 0) + 1); }
  }
  const N = Math.max(lines.length, 1);
  const idf = (s) => Math.log(1 + N / (1 + (df.get(s) || 0)));
  // frontier vector: recent text + boxed words + vector poles
  const front = new Map();
  const add = (s, w) => s && front.set(s, (front.get(s) || 0) + w);
  for (let i = frontStart; i < n; i++) add(stems[i], idf(stems[i] || ""));
  for (const b of boxes) for (let i = b.a; i <= b.b; i++) add(stems[i], 2.5 * idf(stems[i] || ""));
  for (const v of vectors) for (const w of v.pole.split(/\s+/)) add(stem(w), 1.5);
  const fNorm = Math.sqrt([...front.values()].reduce((s, x) => s + x * x, 0)) || 1;
  // per line cosine
  lineScore = lines.map((L) => {
    const lv = new Map();
    for (let i = L.a; i <= L.b; i++) if (stems[i]) lv.set(stems[i], (lv.get(stems[i]) || 0) + idf(stems[i]));
    let dot = 0, nn = 0;
    for (const [s, x] of lv) { nn += x * x; dot += x * (front.get(s) || 0); }
    return dot / (Math.sqrt(nn) * fNorm || 1);
  });
  const mx = Math.max(...lineScore, 1e-6);
  lineScore = lineScore.map((s) => Math.pow(s / mx, 0.7));
  // pins: strongest links before the frontier
  const boxed = new Set();
  boxes.forEach((b) => { for (let i = b.a; i <= b.b; i++) boxed.add(i); });
  const best = new Map();
  for (let i = 0; i < frontStart; i++) {
    const s = stems[i];
    if (!s || boxed.has(i) || !front.has(s)) continue;
    const score = front.get(s) * idf(s);
    if (!best.has(s) || best.get(s).i < i) best.set(s, { i, score });
  }
  pins = [...best.values()].sort((a, b) => b.score - a.score).slice(0, 4).map((p) => p.i);
}

// Real attention from the model: the attention row of the position that writes the next token,
// averaged over heads and mid/late layers, summed per word (see server/steer_server.py).
function modelAttention() {
  const n = tokens.length;
  const a = tokens.map((_, i) => modelAttn[i] || 0);
  lineScore = lines.map((L) => { let s = 0; for (let i = L.a; i <= L.b; i++) s += a[i]; return s; });
  const mx = Math.max(...lineScore, 1e-9);
  lineScore = lineScore.map((s) => Math.sqrt(s / mx));
  // pins: most-attended words outside the last ~2 lines (recent words always get attention)
  const recentFrom = lines.length > 2 ? lines[lines.length - 2].a : n;
  const boxed = new Set();
  boxes.forEach((b) => { for (let i = b.a; i <= b.b; i++) boxed.add(i); });
  pins = a
    .map((w, i) => ({ w, i }))
    .filter((x) => x.i > 0 && x.i < recentFrom && !boxed.has(x.i) && /[A-Za-z]{3,}/.test(tokens[x.i].w))
    .sort((p, q) => q.w - p.w)
    .slice(0, 4)
    .map((x) => x.i);
}

let attnT = 0;
function refreshAttention() {
  if (!isLocal() || gen) return;
  clearTimeout(attnT);
  attnT = setTimeout(async () => {
    try {
      modelAttn = await engine.analyze(text.replace(/\s+$/, ""), boxes.map((b) => [b.a, b.b]));
      scheduleRender();
    } catch (e) { apiError(e); }
  }, 150);
}

// ------------------------------------------------------------------ render
let raf = 0;
function scheduleRender() { if (!raf) raf = requestAnimationFrame(() => { raf = 0; render(); }); }

function render() {
  tokenize();
  const boxedA = new Map(), boxedB = new Map(), boxedIn = new Set();
  boxes.forEach((b) => { boxedA.set(b.a, b); boxedB.set(b.b, b); for (let i = b.a; i <= b.b; i++) boxedIn.add(i); });
  const realIn = new Map();
  realized.forEach((r) => { for (let i = r.a; i <= r.b; i++) realIn.set(i, r.vid); });
  const sel = gesture?.type === "select" ? [Math.min(gesture.a, gesture.b), Math.max(gesture.a, gesture.b)] : null;

  const frag = document.createDocumentFragment();
  spans = [];
  tokens.forEach((t, i) => {
    const sp = document.createElement("span");
    let c = "w";
    const now = performance.now();
    if (i >= renderedCount || born[i] === undefined) born[i] = now;
    const age = now - born[i];
    if (age < 450) { c += " in"; sp.style.animationDelay = `-${Math.round(age)}ms`; }
    if (ghostAfter !== null && i > ghostAfter) c += " ghost";
    if (boxedIn.has(i)) c += " bx";
    if (boxedA.has(i)) c += " bx-a";
    if (boxedB.has(i)) c += " bx-b";
    if (sel && i >= sel[0] && i <= sel[1]) c += " sel";
    if (realIn.has(i)) c += " real" + (realIn.get(i) === hoverVec ? " hl" : "");
    sp.className = c;
    sp.dataset.i = i;
    sp.textContent = t.w;
    frag.appendChild(sp);
    if (t.sp) frag.appendChild(document.createTextNode(t.sp));
    spans.push(sp);
  });
  textEl.replaceChildren(frag);
  renderedCount = tokens.length;
  measure();
  computeAttention();
  pins.forEach((i) => spans[i]?.classList.add("pin"));
  drawRail();
  placeKnob();
  placeLabels();
  drawOverlay();
  updateStatus();
}

function measure() {
  const sr = stage.getBoundingClientRect();
  rects = [];
  lines = [];
  let cur = null;
  spans.forEach((sp, i) => {
    const r = sp.getBoundingClientRect();
    const y = r.top - sr.top;
    rects[i] = { x: r.left - sr.left, y, w: r.width, h: r.height };
    if (!cur || Math.abs(y - cur.top) > 4) { cur = { top: y, h: r.height, a: i, b: i }; lines.push(cur); }
    else cur.b = i;
  });
  ov.setAttribute("width", stage.scrollWidth);
  ov.setAttribute("height", stage.scrollHeight);
}

function drawRail() {
  const boxedLines = new Set(), pinLines = new Set();
  const lineOf = (i) => lines.findIndex((L) => i >= L.a && i <= L.b);
  boxes.forEach((b) => { for (let i = b.a; i <= b.b; i++) boxedLines.add(lineOf(i)); });
  pins.forEach((i) => pinLines.add(lineOf(i)));
  let rail = "", nums = "", ticks = "";
  lines.forEach((L, k) => {
    const filled = Math.round(lineScore[k] * 10);
    const top = L.top + L.h / 2 - 5;
    let cells = "";
    for (let c = 0; c < 10; c++) {
      const on = c >= 10 - filled;
      cells += `<i class="${on ? (boxedLines.has(k) && c >= 7 ? "on box" : "on") : ""}"></i>`;
    }
    if (pinLines.has(k) || boxedLines.has(k)) cells += `<span class="pm"></span>`;
    rail += `<div class="rl" style="top:${top}px">${cells}</div>`;
    if ((k + 1) % 5 === 0 || k === 0) nums += `<div class="ln" style="top:${L.top}px">${k + 1}</div>`;
  });
  realized.forEach((r) => {
    const a = rects[r.a], b = rects[r.b];
    if (a && b) ticks += `<div class="tk" style="top:${a.y + 3}px;height:${b.y + b.h - a.y - 6}px"></div>`;
  });
  railEl.innerHTML = rail;
  lnumEl.innerHTML = nums;
  ticksEl.innerHTML = ticks;
}

function endPos(i) {
  // While streaming, the newest words may not be measured yet; use the last measured one.
  i = Math.min(i, rects.length - 1);
  if (i < 0 || !rects[i]) {
    const tr = textEl.getBoundingClientRect(), sr = stage.getBoundingClientRect();
    return { x: tr.left - sr.left + 4, y: tr.top - sr.top + 11 };
  }
  const r = rects[i];
  return { x: r.x + r.w + 8, y: r.y + r.h / 2 };
}

function placeKnob() {
  if (gesture?.type === "scrub" && gesture.pull) knobPos = endPos(tokens.length - 1);
  else knobPos = endPos(ghostAfter !== null ? ghostAfter : tokens.length - 1);
  knob.style.left = knobPos.x + "px";
  knob.style.top = knobPos.y + "px";
}

// ------------------------------------------------------------------ overlay (svg)
const P = (cx, cy, r, a) => [cx + r * Math.cos(a), cy + r * Math.sin(a)];
function arc(cx, cy, r, a1, a2) {
  const [x1, y1] = P(cx, cy, r, a1), [x2, y2] = P(cx, cy, r, a2);
  const large = Math.abs(a2 - a1) > Math.PI ? 1 : 0;
  return `M${x1.toFixed(1)},${y1.toFixed(1)} A${r},${r} 0 ${large} ${a2 > a1 ? 1 : 0} ${x2.toFixed(1)},${y2.toFixed(1)}`;
}
function tag(x, y, label, hot, anchor = "middle") {
  if (!hot) return `<text x="${x}" y="${y}" text-anchor="${anchor}" dominant-baseline="middle">${esc(label)}</text>`;
  const w = label.length * 6.4 + 10;
  const bx = anchor === "middle" ? x - w / 2 : anchor === "end" ? x - w : x;
  return `<rect x="${bx}" y="${y - 8}" width="${w}" height="16" fill="#ff5a3c"/><text class="hot" x="${bx + w / 2}" y="${y}" text-anchor="middle" dominant-baseline="middle">${esc(label)}</text>`;
}
const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);

function knobSvg(x, y, active) {
  let dots = "";
  for (const [dx, dy] of [[-2.5, -2.5], [2.5, -2.5], [-2.5, 2.5], [2.5, 2.5], [0, 0]]) dots += `<circle cx="${x + dx}" cy="${y + dy}" r="0.9" fill="#bbb"/>`;
  return `<circle cx="${x}" cy="${y}" r="7" fill="#050505" stroke="${active ? "#ff5a3c" : "#9a9a9a"}" stroke-width="1"/>${dots}`;
}

function drawOverlay() {
  const W = stage.scrollWidth, H = stage.scrollHeight;
  const { x, y } = knobPos;
  let s = "";
  // crosshair through the knob
  s += `<line x1="0" y1="${y}" x2="${W}" y2="${y}" stroke="rgba(255,60,40,.22)" stroke-width=".6"/>`;
  s += `<line x1="${x}" y1="0" x2="${x}" y2="${H}" stroke="rgba(255,60,40,.22)" stroke-width=".6"/>`;
  // attention lines: knob -> pins (grey) and knob -> boxes (hot)
  for (const i of pins) {
    const r = rects[i];
    if (r) s += `<line x1="${x}" y1="${y}" x2="${r.x + r.w / 2}" y2="${r.y + r.h - 2}" stroke="rgba(200,200,200,.28)" stroke-width=".7"/>`;
  }
  for (const b of boxes) {
    const r = rects[b.a], r2 = rects[b.b];
    if (r && r2) s += `<line x1="${x}" y1="${y}" x2="${(r.x + r2.x + r2.w) / 2}" y2="${r.y + r.h - 2}" stroke="rgba(255,90,60,.55)" stroke-width=".8"/>`;
  }
  // vector links: label -> realising sentence
  for (const r of realized) {
    const v = vectors.find((v) => v.id === r.vid);
    const lab = v && labelsEl.querySelector(`[data-v="${v.id}"]`);
    const end = rects[r.b];
    if (!v || !end) continue;
    const ly = v._ly ?? y, lx = v._lx ?? x + 200;
    const hot = hoverVec === v.id;
    s += `<path d="M${lx - 4},${ly} C${lx - 60},${ly} ${end.x + end.w + 40},${end.y + end.h / 2} ${end.x + end.w + 2},${end.y + end.h / 2}" fill="none" stroke="${hot ? "#ff5a3c" : "rgba(200,200,200,.35)"}" stroke-dasharray="2 3" stroke-width=".8"/>`;
  }
  // generation pull string
  if (gesture?.type === "scrub" && gesture.pull) {
    const py = gesture.py;
    s += `<line x1="${x}" y1="${y}" x2="${gesture.px}" y2="${py}" stroke="#ff5a3c" stroke-dasharray="3 3" stroke-width=".8"/>`;
    s += `<circle cx="${gesture.px}" cy="${py}" r="3" fill="#ff5a3c"/>`;
    const lines = Math.max(0, Math.round((py - y) / 22.75));
    s += `<text x="${gesture.px + 10}" y="${py}" dominant-baseline="middle">+${lines} lines</text>`;
  }
  if (gesture?.type === "steer") s += steerSvg(gesture);
  s += knobSvg(x, y, gesture?.type === "scrub" || gesture?.type === "steer" || !!gen);
  ov.innerHTML = s;
}

// ------------------------------------------------------------------ steering dial geometry
let R1 = 112, RA = 210; // dial radii, scaled down on narrow screens
const dimAngle = (i, n) => Math.PI * (0.92 - (0.84 * i) / Math.max(n - 1, 1));
const poleAngle = (i, n) => Math.PI * (0.88 - (0.76 * i) / Math.max(n - 1, 1));
function pointerAngle(dx, dy) {
  let a = Math.atan2(dy, dx);
  if (dy < 0) a = dx < 0 ? Math.PI : 0;
  return a;
}

// The dial goes deeper the further you drag:
//   ring 1 (near)    - tasks: predict a kind of future, or steer a dimension
//   ring 2 (further) - that task's options: several futures the model predicts (with its probability),
//                      or a steering pole (distance = strength)
//   ring 3 (beyond)  - for a future: add it and keep writing
const PREDICT_TASKS = ["next", "dialogue", "twist", "action", "memory"];
function dialItems() {
  const ax = axes || DEFAULT_AXES;
  let steer = ["tone", "tension", "focus"].map((n) => ax.find((a) => a.name === n)).filter(Boolean);
  if (steer.length < 2) steer = ax.slice(0, 3);
  return [...PREDICT_TASKS.map((name) => ({ name, kind: "predict" })), ...steer.map((a) => ({ ...a, kind: "steer" }))];
}

const predCache = new Map(); // key -> { loading, preds, error }
function predKey(task) {
  return `${task}|${text.length}|${boxes.map((b) => b.a + "-" + b.b).join(",")}|${vectors.map((v) => v.pole + v.strength.toFixed(2)).join(",")}`;
}
function fetchPreds(task) {
  const key = predKey(task);
  if (predCache.has(key)) return predCache.get(key);
  const entry = { loading: true, preds: [], t0: performance.now() };
  predCache.set(key, entry);
  engine
    .predict({ story: text.replace(/\s+$/, ""), task, boxRanges: boxes.map((b) => [b.a, b.b]), boxes: boxes.map((b) => tokenText(b.a, b.b)), vectors })
    .then((preds) => { entry.preds = preds.slice(0, 5); })
    .catch((e) => { entry.error = true; apiError(e); })
    .finally(() => { entry.loading = false; entry.ms = performance.now() - entry.t0; if (gesture?.type === "steer") drawOverlay(); });
  return entry;
}
const clip = (t, n) => (t.length > n ? t.slice(0, n - 1) + "…" : t);
function wrap(t, n) {
  const out = [];
  let line = "";
  for (const w of t.split(/\s+/)) {
    if ((line + " " + w).trim().length > n) { out.push(line.trim()); line = w; } else line += " " + w;
  }
  if (line.trim()) out.push(line.trim());
  return out;
}

function predictSvg(g) {
  const { cx, cy } = g;
  const entry = g.entry;
  let s = "";
  s += `<text x="${cx}" y="${cy + R1 * 0.55}" text-anchor="middle" style="font-size:10px;fill:#ff5a3c">${esc(g.item.name)}</text>`;
  if (!entry || entry.loading || !entry.preds.length) {
    s += `<path d="${arc(cx, cy, RA, Math.PI * 0.12, Math.PI * 0.88)}" fill="none" stroke="#444" stroke-dasharray="2 4"/>`;
    const secs = entry ? ((performance.now() - entry.t0) / 1000).toFixed(0) : 0;
    const msg = entry?.error ? "prediction failed" : entry && !entry.loading ? "no futures came back" : `the model is sampling futures… ${secs}s`;
    s += `<text class="big" x="${cx}" y="${cy + RA + 30}" text-anchor="middle">${esc(msg)}</text>`;
    return s;
  }
  const preds = entry.preds, n = preds.length;
  s += `<path d="${arc(cx, cy, RA, poleAngle(n - 1, n) - 0.06, poleAngle(0, n) + 0.06)}" fill="none" stroke="#9a9a9a"/>`;
  s += `<path d="${arc(cx, cy, RA + 46, Math.PI * 0.1, Math.PI * 0.9)}" fill="none" stroke="${g.go ? "#ff5a3c" : "#333"}" stroke-dasharray="3 4"/>`;
  s += `<text x="${cx}" y="${cy + RA + 58}" text-anchor="middle" style="font-size:9.5px;fill:${g.go ? "#ff5a3c" : "#555"}">${g.go ? "▸ add + keep writing" : "further out: add + keep writing"}</text>`;
  preds.forEach((p, i) => {
    const ang = poleAngle(i, n);
    // tick length shows the model's probability for this future
    const len = 4 + 18 * Math.sqrt(p.p ?? 0.25);
    const [x1, y1] = P(cx, cy, RA - len / 2, ang), [x2, y2] = P(cx, cy, RA + len / 2, ang);
    s += `<line x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}" stroke="${g.pick === i ? "#ff5a3c" : "#bbb"}" stroke-width="2"/>`;
    const [lx, ly] = P(cx, cy, RA + 22, ang);
    const anchor = Math.cos(ang) < -0.3 ? "end" : Math.cos(ang) > 0.3 ? "start" : "middle";
    s += tag(lx, ly, `${clip(p.text, 22)} ${Math.round((p.p ?? 0) * 100)}%`, g.pick === i, anchor);
  });
  s += `<line x1="${cx}" y1="${cy}" x2="${g.px}" y2="${g.py}" stroke="#ddd" stroke-width=".8"/>`;
  s += `<circle cx="${g.px}" cy="${g.py}" r="5" fill="#ff5a3c"/>`;
  const sel = preds[g.pick];
  if (sel) {
    const lines = wrap(sel.text, 64).slice(0, 3);
    lines.forEach((l, k) => { s += `<text class="big" x="${cx}" y="${cy + RA + 82 + k * 16}" text-anchor="middle">${esc(l)}</text>`; });
    const src = isRealSteer() ? "model probability" : isDemo() ? "demo" : "model's estimate";
    s += `<text x="${cx}" y="${cy + RA + 86 + lines.length * 16}" text-anchor="middle" style="font-size:9.5px;fill:#666">${Math.round((sel.p ?? 0) * 100)}% ${src} · release: add it${g.go ? " and keep writing" : " · drag further: add + keep writing"}</text>`;
  }
  return s;
}

function steerSvg(g) {
  const { cx, cy } = g;
  const list = dialItems();
  let s = "";
  if (g.stage === 1) {
    const n = list.length;
    s += `<path d="${arc(cx, cy, R1, dimAngle(n - 1, n), dimAngle(0, n))}" fill="none" stroke="#777" stroke-dasharray="2 3"/>`;
    list.forEach((a, i) => {
      const ang = dimAngle(i, n);
      const [tx, ty] = P(cx, cy, R1, ang);
      const [lx, ly] = P(cx, cy, R1 + 30, ang);
      s += `<line x1="${P(cx, cy, R1 - 5, ang)[0]}" y1="${P(cx, cy, R1 - 5, ang)[1]}" x2="${P(cx, cy, R1 + 5, ang)[0]}" y2="${P(cx, cy, R1 + 5, ang)[1]}" stroke="#aaa"/>`;
      s += tag(lx, ly, a.kind === "steer" ? "◇ " + a.name : a.name, g.hover === i);
    });
    s += `<line x1="${cx}" y1="${cy}" x2="${g.px}" y2="${g.py}" stroke="#aaa" stroke-dasharray="2 3" stroke-width=".8"/>`;
    s += `<circle cx="${g.px}" cy="${g.py}" r="4" fill="#ff5a3c"/>`;
    const h = list[g.hover];
    const cap = !h ? (axesLoading ? "reading the story…" : "pick a task · drag further for its options")
      : h.kind === "predict" ? `${h.name}: the model predicts several futures`
      : `${h.name}: ${h.poles.join(" · ")}`;
    s += `<text class="big" x="${cx}" y="${cy + R1 + 64}" text-anchor="middle">${esc(cap)}</text>`;
  } else if (g.item.kind === "predict") {
    s += predictSvg(g);
  } else {
    const ax = g.item;
    const n = ax.poles.length;
    const a0 = poleAngle(n - 1, n) - 0.08, a1 = poleAngle(0, n) + 0.08;
    for (const f of [0.25, 0.5, 0.75]) {
      s += `<path d="${arc(cx, cy, RA * f, Math.PI * 0.62, Math.PI * 0.9)}" fill="none" stroke="#2c2c2c"/>`;
      const [tx, ty] = P(cx, cy, RA * f, Math.PI * 0.62);
      s += `<text x="${tx - 8}" y="${ty - 6}" text-anchor="middle" style="font-size:9px;fill:#555">${f * 100}</text>`;
    }
    s += `<path d="${arc(cx, cy, RA, a0, a1)}" fill="none" stroke="#9a9a9a" stroke-width="1"/>`;
    // end caps + mid tick
    for (const a of [a0, a1]) {
      const [x1, y1] = P(cx, cy, RA - 6, a), [x2, y2] = P(cx, cy, RA + 6, a);
      s += `<line x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}" stroke="#9a9a9a"/>`;
    }
    const [mx1, my1] = P(cx, cy, RA - 6, Math.PI / 2), [mx2, my2] = P(cx, cy, RA + 6, Math.PI / 2);
    s += `<line x1="${mx1}" y1="${my1}" x2="${mx2}" y2="${my2}" stroke="#ccc"/>`;
    // highlight from neutral (bottom) toward the chosen pole
    const pa = poleAngle(g.pole, n);
    if (Math.abs(pa - Math.PI / 2) > 0.01) s += `<path d="${arc(cx, cy, RA, Math.min(pa, Math.PI / 2), Math.max(pa, Math.PI / 2))}" fill="none" stroke="#ff5a3c" stroke-width="2.5"/>`;
    ax.poles.forEach((p, i) => {
      const ang = poleAngle(i, n);
      const [tx1, ty1] = P(cx, cy, RA - 5, ang), [tx2, ty2] = P(cx, cy, RA + 5, ang);
      s += `<line x1="${tx1}" y1="${ty1}" x2="${tx2}" y2="${ty2}" stroke="#bbb"/>`;
      const [lx, ly] = P(cx, cy, RA + 26, ang);
      const anchor = Math.cos(ang) < -0.3 ? "end" : Math.cos(ang) > 0.3 ? "start" : "middle";
      s += tag(lx, ly, p, g.pole === i, anchor);
    });
    s += `<line x1="${cx}" y1="${cy}" x2="${g.px}" y2="${g.py}" stroke="#ddd" stroke-width=".8"/>`;
    for (const f of [0.25, 0.5, 0.75]) {
      const d = Math.hypot(g.px - cx, g.py - cy);
      if (d > RA * f) {
        const t = (RA * f) / d;
        const qx = cx + (g.px - cx) * t, qy = cy + (g.py - cy) * t;
        s += `<line x1="${qx - 4}" y1="${qy}" x2="${qx + 4}" y2="${qy}" stroke="#aaa" transform="rotate(${(Math.atan2(g.py - cy, g.px - cx) * 180) / Math.PI + 90} ${qx} ${qy})"/>`;
      }
    }
    s += `<circle cx="${g.px}" cy="${g.py}" r="5" fill="#ff5a3c"/>`;
    s += `<text class="big" x="${cx}" y="${cy + RA + 50}" text-anchor="middle">${esc(ax.name)}: <tspan fill="#ff5a3c">${esc(ax.poles[g.pole])}</tspan> ${Math.round(g.strength * 100)}%</text>`;
  }
  return s;
}

// ------------------------------------------------------------------ vector labels
function placeLabels() {
  const tr = textEl.getBoundingClientRect(), sr = stage.getBoundingClientRect();
  const lx = Math.min(tr.right - sr.left + 34, window.innerWidth - sr.left - 190);
  const items = vectors.map((v, k) => {
    const r = realized.filter((r) => r.vid === v.id).pop();
    const y = r && rects[r.b] ? rects[r.b].y + rects[r.b].h / 2 : knobPos.y - 20 - 24 * (vectors.length - 1 - k);
    return { v, y };
  });
  items.sort((a, b) => a.y - b.y);
  for (let k = 1; k < items.length; k++) if (items[k].y < items[k - 1].y + 24) items[k].y = items[k - 1].y + 24;
  labelsEl.innerHTML = "";
  for (const { v, y } of items) {
    v._lx = lx; v._ly = y;
    const el = document.createElement("div");
    el.className = "lab";
    el.dataset.v = v.id;
    el.style.left = lx + "px";
    el.style.top = y + "px";
    const deg = Math.round(v.strength * 360);
    el.innerHTML = `<span class="dot" style="background:conic-gradient(#ff5a3c ${deg}deg,#2a2a2a ${deg}deg)"></span>${esc(v.dim)}: ${esc(v.pole)} <span class="pct">${Math.round(v.strength * 100)}%</span><span class="x">×</span>`;
    el.onmouseenter = () => { hoverVec = v.id; scheduleRender(); };
    el.onmouseleave = () => { hoverVec = null; scheduleRender(); };
    el.onclick = () => {
      vectors = vectors.filter((x) => x !== v);
      realized = realized.filter((r) => r.vid !== v.id);
      hoverVec = null;
      tick(220, 0.05);
      scheduleRender();
    };
    labelsEl.appendChild(el);
  }
}

// ------------------------------------------------------------------ status
function updateStatus() {
  const busy = !!gen;
  statusEl.innerHTML =
    `<span>speed <b>${stats.wps ? stats.wps.toFixed(1) : "–"}</b> w/s</span>` +
    `<span>first word <b>${stats.latency ? Math.round(stats.latency) + " ms" : "–"}</b></span>` +
    `<span>words <b>${tokens.length}</b>${stats.added ? " +" + stats.added : ""}</span>` +
    `<span>box <b>${boxes.length}</b></span>` +
    `<span>steer <b>${vectors.length}</b></span>` +
    `<span>pin <b>${pins.length}</b></span>` +
    `<span>attn <b>${isLocal() && modelAttn ? "model" : "est."}</b></span>` +
    `<span class="click" id="stSound">sound <b>${settings.sound ? "on" : "off"}</b></span>` +
    `<span>${busy ? "<b style='color:var(--hot)'>writing</b>" : engineLabel()}</span>`;
  $("#stSound").onclick = () => {
    settings.sound = !settings.sound;
    store.set("vs.sound", settings.sound ? "on" : "off");
    updateStatus();
  };
  $("#modeTag").textContent = "· " + engineLabel();
  $("#aWrite").textContent = busy ? "stop" : "write";
  $("#aWrite").classList.toggle("busy", !!busy);
}

function engineLabel() {
  if (isDemo()) return "demo engine";
  if (isLocal()) {
    if (!serverInfo) return "local (connecting…)";
    const name = settings.localModel && serverInfo.mode === "prompt" ? settings.localModel.replace(":", " ") : serverInfo.model.split("/").pop();
    return `local · ${name} · ${serverInfo.mode === "prompt" ? "prompt steering" : "real steering"}`;
  }
  return settings.model + " · prompt steering";
}

async function connectLocal() {
  try {
    serverInfo = await engine.health();
    toast(serverInfo.mode === "prompt"
      ? `Connected: ${serverInfo.device}. Steering goes through the prompt.`
      : `Connected: ${serverInfo.model} on ${serverInfo.device}. Steering layer ${serverInfo.steer_layer}.`);
    axes = null;
    prefetchAxes(true);
    refreshAttention();
  } catch (e) {
    serverInfo = null;
    toast(`No local server at ${settings.server}. Run: python3 server/claude_local_server.py (or pick another engine).`, true);
  }
  updateStatus();
}

// ------------------------------------------------------------------ sound
let actx = null;
function tick(freq = 1400, gain = 0.025) {
  if (!settings.sound) return;
  try {
    actx = actx || new AudioContext();
    const o = actx.createOscillator(), g = actx.createGain();
    o.frequency.value = freq * (0.95 + Math.random() * 0.1);
    o.type = "sine";
    g.gain.setValueAtTime(gain, actx.currentTime);
    g.gain.exponentialRampToValueAtTime(0.0001, actx.currentTime + 0.05);
    o.connect(g).connect(actx.destination);
    o.start();
    o.stop(actx.currentTime + 0.06);
  } catch {}
}

// ------------------------------------------------------------------ toast
let toastT = 0;
function toast(msg, err = false) {
  toastEl.textContent = msg;
  toastEl.className = err ? "err" : "";
  toastEl.style.display = "block";
  clearTimeout(toastT);
  toastT = setTimeout(() => (toastEl.style.display = "none"), err ? 6000 : 2500);
}
function apiError(e) {
  console.error(e);
  const m = e?.status === 401 ? "API key rejected (401). Check settings." : e?.status === 429 ? "Rate limited (429). Wait a moment." : e?.message || String(e);
  toast(m, true);
}

// ------------------------------------------------------------------ generation
const LINE_H = () => (lines[0]?.h || 22.75);

function needMore() {
  if (!gen) return false;
  return endPos(tokens.length - 1).y < gen.targetY - LINE_H() * 0.5;
}

async function startGeneration(targetY) {
  if (gen) { gen.targetY = Math.max(gen.targetY, targetY); return; }
  const ctrl = new AbortController();
  gen = { ctrl, targetY, t0: performance.now(), words: 0 };
  stats.added = 0;
  const startWord = tokens.length;
  const realizedDemo = [];
  updateStatus();
  try {
    while (!ctrl.signal.aborted) {
      if (!needMore()) {
        // Text reached the target. While the user still holds the pull, wait for them to pull further.
        if (!gesture?.pull) break;
        await new Promise((r) => setTimeout(r, 80));
        continue;
      }
      const linesLeft = Math.max(1, (gen.targetY - endPos(tokens.length - 1).y) / LINE_H());
      const words = Math.max(25, Math.min(180, Math.round(linesLeft * 10 + 10)));
      const chunkStartWord = tokens.length;
      const boxTexts = boxes.map((b) => tokenText(b.a, b.b));
      const chunk = new AbortController();
      const relay = () => chunk.abort();
      ctrl.signal.addEventListener("abort", relay);
      const t0 = performance.now();
      let gotFirst = false;
      text = text.replace(/\s+$/, "");
      const res = await engine.continue({
        story: text,
        words,
        boxes: boxTexts,
        boxRanges: boxes.map((b) => [b.a, b.b]),
        vectors,
        signal: chunk.signal,
        onAttn: (w) => { modelAttn = w; scheduleRender(); },
        onInfo: (ev) => { gen && (gen.info = ev); },
        onText: (piece) => {
          if (chunk.signal.aborted) return;
          // Only the first piece of a reply may need a joining space; later pieces can split a word.
          if (!gotFirst) {
            gotFirst = true;
            stats.latency = performance.now() - t0;
            if (!text.length) piece = piece.replace(/^\s+/, "");
            else if (!/\s$/.test(text) && /^[A-Za-z0-9"“'(]/.test(piece)) piece = " " + piece;
          }
          const before = tokens.length;
          text += piece;
          tokenize();
          const added = tokens.length - before;
          if (added > 0) {
            gen.words += added;
            stats.added = tokens.length - startWord;
            stats.wps = gen.words / Math.max((performance.now() - gen.t0) / 1000, 0.2);
            tick();
          }
          scheduleRender();
          followKnob();
          // Stop this chunk at a sentence end once the text reaches the target (or a little past it).
          const past = endPos(tokens.length - 1).y - gen.targetY;
          if (!needMore() && (/[.!?]["'”’)]*\s*$/.test(text) || past > LINE_H() * 4)) chunk.abort();
        },
      });
      ctrl.signal.removeEventListener("abort", relay);
      if (res?.realized) {
        // The demo engine reports which of its sentences realised which vector.
        const sents = sentences.filter((s) => s.b >= chunkStartWord);
        for (const r of res.realized) {
          const s = sents[r.sentence];
          if (s) realizedDemo.push({ vid: r.vectorId, a: Math.max(s.a, chunkStartWord), b: s.b, conf: 0.8 });
        }
      }
      if (res?.refusal) { toast("The model declined to continue this passage.", true); break; }
    }
  } catch (e) {
    apiError(e);
  }
  // An automatic stop can cut a sentence short: drop the fragment if the passage has a full sentence.
  const last = sentences[sentences.length - 1];
  if (!gen.userStopped && last && last.a > startWord && !/[.!?]["'”’)\]]*\s*$/.test(text)) truncateAfter(last.a - 1);
  text = text.replace(/\s+$/, "");
  gen = null;
  render();
  if (vectors.length && tokens.length > startWord) runScan(startWord, realizedDemo);
  prefetchAxes();
}

function stopGeneration() {
  if (gen) { gen.userStopped = true; gen.ctrl.abort(); }
}

function followKnob() {
  if (gesture) return; // never scroll under a held pointer: it would move the pull target
  const sr = stage.getBoundingClientRect();
  const ky = sr.top + endPos(tokens.length - 1).y;
  if (ky > window.innerHeight - 220) window.scrollBy({ top: ky - (window.innerHeight - 220), behavior: "auto" });
}

async function runScan(startWord, demoRealized) {
  const newSents = sentences.filter((s) => s.b >= startWord).map((s) => ({ a: Math.max(s.a, startWord), b: s.b }));
  if (!newSents.length) return;
  let found = [];
  try {
    if (isDemo()) {
      // keep the strongest realisation per vector
      for (const v of vectors) {
        const r = demoRealized.filter((r) => r.vid === v.id).pop();
        if (r) found.push(r);
      }
    } else {
      const vs = vectors.slice();
      const baseSents = sentences.filter((s) => s.b < startWord).slice(-12);
      const ctx = {
        story: text,
        newRanges: newSents.map((s) => [s.a, s.b]),
        baseRanges: baseSents.map((s) => [s.a, s.b]),
      };
      const matches = await engine.scan(newSents.map((s) => tokenText(s.a, s.b)), vs, ctx);
      for (const m of matches) {
        const s = newSents[m.sentence];
        // local engine: z-score of the sentence's activation along the vector vs earlier sentences
        const ok = isRealSteer() ? m.z >= 1.0 : m.confidence >= 0.35;
        if (s && ok) found.push({ vid: vs[m.vector].id, a: s.a, b: s.b, conf: m.confidence, z: m.z });
      }
    }
  } catch (e) {
    apiError(e);
    return;
  }
  if (tokens.length < startWord) return; // rewound meanwhile
  realized = realized.filter((r) => !found.some((f) => f.vid === r.vid));
  realized.push(...found.filter((f) => f.b < tokens.length));
  if (found.length) {
    const zs = isRealSteer() ? " · " + found.map((f) => `${vectors.find((v) => v.id === f.vid)?.pole} z=${f.z}`).join(", ") : "";
    toast(`scan: ${found.length} of ${vectors.length} vector${vectors.length > 1 ? "s" : ""} realised${zs}`);
  } else if (isRealSteer() && vectors.length) toast("scan: no sentence moved clearly along the vectors (z < 1)");
  scheduleRender();
}

async function prefetchAxes(force = false) {
  if (axesLoading) return;
  if (!force && axes && Math.abs(tokens.length - axesAt) < 40) return;
  axesLoading = true;
  try {
    const a = await engine.axes(text);
    axes = a;
    axesAt = tokens.length;
  } catch (e) {
    apiError(e);
  }
  axesLoading = false;
  if (gesture?.type === "steer") drawOverlay();
}

// ------------------------------------------------------------------ pointer helpers
function stagePoint(ev) {
  const sr = stage.getBoundingClientRect();
  return { x: ev.clientX - sr.left, y: ev.clientY - sr.top };
}
function tokenAt(p) {
  if (!lines.length) return -1;
  let L = lines.find((L) => p.y >= L.top - 2 && p.y <= L.top + L.h + 2);
  if (!L) L = p.y < lines[0].top ? lines[0] : lines[lines.length - 1];
  let best = L.a, bd = 1e9;
  for (let i = L.a; i <= L.b; i++) {
    const r = rects[i];
    const d = p.x < r.x ? r.x - p.x : p.x > r.x + r.w ? p.x - r.x - r.w : 0;
    if (d < bd) { bd = d; best = i; }
  }
  return best;
}

// ------------------------------------------------------------------ knob gestures
knob.addEventListener("pointerdown", (ev) => {
  ev.preventDefault();
  knob.setPointerCapture(ev.pointerId);
  const p = stagePoint(ev);
  gesture = { type: "knob", sx: p.x, sy: p.y, cx: knobPos.x, cy: knobPos.y, px: p.x, py: p.y, t: performance.now() };
  gesture.hold = setTimeout(() => { if (gesture?.type === "knob") beginSteer(); }, 450);
  prefetchAxes();
});

let dialTimer = 0;
function beginSteer() {
  clearTimeout(gesture.hold);
  clearInterval(dialTimer);
  dialTimer = setInterval(() => { if (gesture?.type === "steer") drawOverlay(); else clearInterval(dialTimer); }, 500);
  if (gen) stopGeneration();
  RA = Math.min(210, window.innerWidth * 0.38);
  R1 = Math.min(112, RA * 0.53);
  Object.assign(gesture, { type: "steer", stage: 1, hover: -1 });
  tick(900, 0.04);
  drawOverlay();
}

knob.addEventListener("pointermove", (ev) => {
  if (!gesture) return;
  const p = stagePoint(ev);
  gesture.px = p.x;
  gesture.py = p.y;
  const dx = p.x - gesture.sx, dy = p.y - gesture.sy;
  if (gesture.type === "knob" && Math.hypot(dx, dy) > 8) {
    clearTimeout(gesture.hold);
    if (Math.abs(dx) > Math.abs(dy) * 1.2) beginSteer();
    else gesture.type = "scrub";
  }
  if (gesture.type === "scrub") scrubMove(p);
  else if (gesture.type === "steer") steerMove(p);
});

function scrubMove(p) {
  const endY = endPos(tokens.length - 1).y;
  if (p.y > endY + LINE_H() * 0.8) {
    // pull: write until the text reaches the pointer
    if (ghostAfter !== null) { ghostAfter = null; scheduleRender(); }
    gesture.pull = true;
    startGeneration(p.y);
    if (gen) gen.targetY = p.y;
  } else {
    gesture.pull = false;
    if (gen) stopGeneration();
    const i = tokenAt(p);
    const ng = i >= tokens.length - 1 ? null : i;
    if (ng !== ghostAfter) { ghostAfter = ng; tick(600, 0.02); }
  }
  scheduleRender();
}

function steerMove(p) {
  const g = gesture;
  const list = dialItems();
  const dx = p.x - g.cx, dy = p.y - g.cy, d = Math.hypot(dx, dy);
  const a = pointerAngle(dx, dy);
  if (g.stage === 1) {
    let best = -1, bd = 1e9;
    if (d > 24) list.forEach((_, i) => { const e = Math.abs(dimAngle(i, list.length) - a); if (e < bd) { bd = e; best = i; } });
    if (best !== g.hover) {
      g.hover = best;
      clearTimeout(g.dwell);
      if (best >= 0) {
        tick(1100, 0.02);
        // start sampling once the pointer rests on a task (not for every task it passes over)
        if (list[best].kind === "predict") g.dwell = setTimeout(() => fetchPreds(list[best].name), 250);
      }
    }
    if (d > R1 + 22 && g.hover >= 0) {
      g.stage = 2;
      g.item = list[g.hover];
      if (g.item.kind === "predict") g.entry = fetchPreds(g.item.name);
      tick(1500, 0.04);
    }
  }
  if (g.stage === 2 && g.item.kind === "predict") {
    const preds = g.entry?.preds || [];
    const n = preds.length;
    let best = -1, bd = 1e9;
    for (let i = 0; i < n; i++) { const e = Math.abs(poleAngle(i, n) - a); if (e < bd) { bd = e; best = i; } }
    if (best !== g.pick && best >= 0) tick(1200, 0.02);
    g.pick = best;
    const go = d > RA + 40;
    if (go !== !!g.go) tick(go ? 1700 : 900, 0.03);
    g.go = go;
  } else if (g.stage === 2) {
    g.axis = g.item;
    const n = g.axis.poles.length;
    let best = 0, bd = 1e9;
    for (let i = 0; i < n; i++) { const e = Math.abs(poleAngle(i, n) - a); if (e < bd) { bd = e; best = i; } }
    if (best !== g.pole) tick(1200, 0.02);
    g.pole = best;
    g.strength = Math.max(0.05, Math.min(1, d / RA));
  }
  drawOverlay();
}

knob.addEventListener("pointerup", endKnob);
knob.addEventListener("pointercancel", () => { cancelGesture(); });

function endKnob(ev) {
  if (!gesture) return;
  clearTimeout(gesture.hold);
  const g = gesture;
  gesture = null;
  if (g.type === "knob") {
    // tap
    if (gen) stopGeneration();
    else startGeneration(endPos(tokens.length - 1).y + LINE_H() * 4);
  } else if (g.type === "scrub") {
    if (ghostAfter !== null) {
      stopGeneration();
      truncateAfter(ghostAfter);
      ghostAfter = null;
      stats.added = 0;
      tick(500, 0.04);
    } else if (g.pull && gen) {
      gen.targetY = g.py;
    }
  } else if (g.type === "steer" && g.stage === 2 && g.item.kind === "predict") {
    const sel = g.entry?.preds?.[g.pick];
    if (sel && Math.hypot(g.px - g.cx, g.py - g.cy) > R1) {
      addPrediction(sel);
      if (g.go) { render(); startGeneration(endPos(tokens.length - 1).y + LINE_H() * 4); return; }
    }
  } else if (g.type === "steer") {
    if (g.stage === 2 && Math.hypot(g.px - g.cx, g.py - g.cy) > 18) {
      const ax = g.axis;
      vectors = vectors.filter((v) => v.dim !== ax.name);
      realized = realized.filter((r) => vectors.some((v) => v.id === r.vid));
      const nv = { id: nextId++, dim: ax.name, pole: ax.poles[g.pole], strength: g.strength, poles: ax.poles };
      vectors.push(nv);
      if (isLocal()) engine.prepare(nv).catch(apiError); // build the activation direction now
      tick(1800, 0.05);
    }
  }
  render();
}

function addPrediction(sel) {
  text = text.replace(/\s+$/, "");
  const piece = sel.text.trim();
  text += (text && !/^[,.;:!?]/.test(piece) ? " " : "") + piece;
  tokenize();
  stats.added = 0;
  predCache.clear();
  tick(1800, 0.05);
  toast(`added a predicted future (${Math.round((sel.p ?? 0) * 100)}%)`);
  refreshAttention();
}

function cancelGesture() {
  if (gesture) clearTimeout(gesture.hold);
  gesture = null;
  ghostAfter = null;
  render();
}

// ------------------------------------------------------------------ attention box gestures
textEl.addEventListener("pointerdown", (ev) => {
  const el = ev.target.closest?.(".w");
  if (!el || gen) return;
  ev.preventDefault();
  const i = +el.dataset.i;
  textEl.setPointerCapture(ev.pointerId);
  const box = boxes.find((b) => i >= b.a && i <= b.b);
  if (box) gesture = { type: "move", box, grab: i - box.a, moved: false };
  else gesture = { type: "select", a: i, b: i };
  scheduleRender();
});
textEl.addEventListener("pointermove", (ev) => {
  if (!gesture || (gesture.type !== "select" && gesture.type !== "move")) return;
  const i = tokenAt(stagePoint(ev));
  if (i < 0) return;
  if (gesture.type === "select") {
    if (i !== gesture.b) { gesture.b = i; tick(1000, 0.012); scheduleRender(); }
  } else {
    const len = gesture.box.b - gesture.box.a;
    const a = Math.max(0, Math.min(tokens.length - 1 - len, i - gesture.grab));
    if (a !== gesture.box.a) {
      gesture.box.a = a;
      gesture.box.b = a + len;
      gesture.moved = true;
      tick(1000, 0.012);
      scheduleRender();
    }
  }
});
textEl.addEventListener("pointerup", () => {
  if (!gesture) return;
  if (gesture.type === "select") {
    const a = Math.min(gesture.a, gesture.b), b = Math.max(gesture.a, gesture.b);
    if (b - a <= 8) {
      boxes = boxes.filter((x) => x.b < a || x.a > b);
      boxes.push({ id: nextId++, a, b });
      if (boxes.length > 6) boxes.shift();
      tick(1600, 0.04);
    } else toast("Box up to 9 words at a time.");
  }
  if (gesture.type === "select" || gesture.moved) refreshAttention();
  gesture = null;
  render();
});
textEl.addEventListener("dblclick", (ev) => {
  const el = ev.target.closest?.(".w");
  if (!el) return;
  const i = +el.dataset.i;
  const n = boxes.length;
  boxes = boxes.filter((b) => !(i >= b.a && i <= b.b));
  if (boxes.length !== n) { tick(400, 0.04); render(); refreshAttention(); }
});
textEl.addEventListener("contextmenu", (ev) => {
  const el = ev.target.closest?.(".w");
  if (!el) return;
  const i = +el.dataset.i;
  if (boxes.some((b) => i >= b.a && i <= b.b)) {
    ev.preventDefault();
    boxes = boxes.filter((b) => !(i >= b.a && i <= b.b));
    render();
    refreshAttention();
  }
});

// ------------------------------------------------------------------ keyboard
window.addEventListener("keydown", (ev) => {
  if (document.querySelector(".modal.open")) {
    if (ev.key === "Escape") closeModals();
    return;
  }
  if (ev.target.closest?.("#draft")) return; // typing a new draft: keys belong to the text box
  if (ev.key === "ArrowDown" || ev.key === " ") {
    ev.preventDefault();
    writeMore();
  } else if (ev.key === "ArrowUp") {
    ev.preventDefault();
    rewindSentence();
  } else if (ev.key === "Escape") {
    if (gesture) cancelGesture();
    stopGeneration();
  }
});

function writeMore() { startGeneration(endPos(tokens.length - 1).y + LINE_H() * 4); }
function rewindSentence() {
  stopGeneration();
  const last = sentences[sentences.length - 1];
  const prev = sentences[sentences.length - 2];
  if (last && prev) { truncateAfter(prev.b); stats.added = 0; tick(500, 0.04); render(); }
}
// thumb buttons (phones): the same actions as the keys
$("#aWrite").onclick = () => (gen ? stopGeneration() : writeMore());
$("#aRewind").onclick = rewindSentence;

// ------------------------------------------------------------------ modals
function openModal(id) { closeModals(); $(id).classList.add("open"); }
function closeModals() { document.querySelectorAll(".modal").forEach((m) => m.classList.remove("open")); }
document.querySelectorAll("[data-close]").forEach((b) => (b.onclick = closeModals));
document.querySelectorAll(".modal").forEach((m) => m.addEventListener("pointerdown", (e) => { if (e.target === m) closeModals(); }));
$("#btnHelp").onclick = () => openModal("#mHelp");
$("#btnSettings").onclick = () => {
  document.querySelectorAll('input[name="engine"]').forEach((r) => (r.checked = r.value === settings.engine));
  $("#sKey").value = settings.key;
  $("#sModel").value = settings.model;
  $("#sServer").value = settings.server;
  loadLocalModels();
  openModal("#mSettings");
};
// Fill the local-model list with what the server on this computer reports as available.
let modelsReq = 0;
async function loadLocalModels() {
  const sel = $("#sLocalModel"), hint = $("#sLocalHint");
  const url = $("#sServer").value.trim() || "http://localhost:8000";
  const mine = ++modelsReq;
  const one = (label, value = "", disabled = false) => {
    const o = document.createElement("option");
    o.value = value; o.textContent = label; o.disabled = disabled;
    return o;
  };
  sel.replaceChildren(one("looking on this computer…", settings.localModel));
  let list = null, health = null;
  try {
    const probe = new LocalEngine({ url });
    health = await probe.health();
    list = await probe.models();
  } catch {}
  if (mine !== modelsReq) return;
  if (!health) {
    sel.replaceChildren(one("no local server found", settings.localModel, true));
    sel.selectedIndex = 0;
    hint.textContent = `Nothing answers at ${url}. In a terminal run: python3 server/claude_local_server.py`;
    return;
  }
  if (!list) { // steer_server.py: one open-weights model
    sel.replaceChildren(one(`${health.model.split("/").pop()} · real steering — available`, ""));
    hint.textContent = `steer_server.py is running ${health.model} on ${health.device}.`;
    return;
  }
  sel.replaceChildren(...list.models.map((m) =>
    one(`${m.label} — ${m.available ? "available" : m.note || "not available"}`, m.id, !m.available)));
  const want = settings.localModel || list.default;
  sel.value = list.models.some((m) => m.id === want && m.available) ? want : (list.models.find((m) => m.available)?.id || "");
  const ready = list.models.filter((m) => m.available).length;
  hint.textContent = ready
    ? `${ready} model${ready > 1 ? "s" : ""} ready on this computer. Claude and Ollama models steer through the prompt.`
    : "The local server is running, but no model is ready on this computer.";
}
$("#sServer").addEventListener("change", loadLocalModels);
$("#sSave").onclick = () => {
  settings.engine = document.querySelector('input[name="engine"]:checked')?.value || "demo";
  settings.key = $("#sKey").value.trim();
  settings.model = $("#sModel").value;
  settings.server = $("#sServer").value.trim() || "http://localhost:8000";
  settings.localModel = $("#sLocalModel").value || "";
  store.set("vs.localModel", settings.localModel);
  if (settings.engine === "claude" && !settings.key) { toast("Add an API key to use the Claude engine.", true); return; }
  store.set("vs.engine", settings.engine);
  store.set("vs.key", settings.key);
  store.set("vs.model", settings.model);
  store.set("vs.server", settings.server);
  stopGeneration();
  engine = makeEngine();
  axes = null;
  modelAttn = null;
  closeModals();
  if (isLocal()) connectLocal();
  prefetchAxes(true);
  updateStatus();
  if (!isLocal()) toast(isDemo() ? "Demo engine" : `Claude engine · ${settings.model}`);
};
$("#btnNew").onclick = () => { $("#nPremise").value = ""; openModal("#mNew"); };
$("#nGo").onclick = async () => {
  const premise = $("#nPremise").value.trim();
  const verbatim = $("#nVerbatim").checked;
  closeModals();
  stopGeneration();
  toast("writing an opening…");
  try {
    const opening = verbatim && premise ? premise : await engine.opening(premise);
    newStory(opening);
  } catch (e) {
    apiError(e);
  }
};

// ------------------------------------------------------------------ new draft (on the same screen)
// Type or paste an opening in the bar at the bottom: it replaces the text and steering starts
// from it. Empty = a fresh opening. "undo" brings back the draft that was replaced.
const dText = $("#dText"), draftBar = $("#draft");
let replaced = null;
function growDraft() {
  dText.style.height = "22px";
  if (dText.value) dText.style.height = Math.min(dText.scrollHeight, window.innerHeight * 0.4) + "px";
}
dText.addEventListener("input", growDraft);
dText.addEventListener("keydown", (ev) => {
  if (ev.key === "Enter" && !ev.shiftKey && !ev.isComposing) { ev.preventDefault(); draftBar.requestSubmit(); }
  else if (ev.key === "Escape") dText.blur();
});
draftBar.addEventListener("submit", async (ev) => {
  ev.preventDefault();
  const typed = dText.value.trim();
  stopGeneration();
  const before = text;
  try {
    newStory(typed || (await engine.opening("")));
  } catch (e) { apiError(e); return; }
  replaced = before;
  draftBar.classList.toggle("undo", !!before.trim());
  dText.value = "";
  growDraft();
  dText.blur();
  toast(typed ? "New draft. Drag the knob down, or press space, to write on from it." : "Fresh draft. Drag the knob down, or press space, to write.");
});
$("#dUndo").onclick = () => {
  if (replaced === null) return;
  stopGeneration();
  newStory(replaced);
  replaced = null;
  draftBar.classList.remove("undo");
  toast("Brought back the previous draft.");
};

function newStory(opening) {
  text = opening.trim();
  boxes = [];
  vectors = [];
  realized = [];
  axes = null;
  axesAt = -1;
  stats = { wps: 0, latency: 0, added: 0 };
  renderedCount = 0;
  born = [];
  modelAttn = null;
  tokenize();
  render();
  refreshAttention();
  window.scrollTo({ top: 0 });
  prefetchAxes(true);
}

window.addEventListener("resize", () => scheduleRender());

// ------------------------------------------------------------------ boot
const FIRST =
  "The lighthouse on Gull Point had been dark for eleven years when Mara Quill climbed its stairs with a lantern and a borrowed key. Salt had crusted the railings into lace, and every step rang like a struck bell. At the top, the great lens waited under a canvas shroud, and beneath it, scratched into the brass, was a line of writing she did not remember putting there.";
newStory(FIRST);
// When the page is served by steer_server.py, use the local model unless the user picked an engine.
(async () => {
  if (store.get("vs.engine") || !/^https?:/.test(location.protocol)) { if (isLocal()) connectLocal(); return; }
  try {
    const h = await (await fetch(location.origin + "/health", { cache: "no-store" })).json();
    if (h && h.steer) {
      settings.engine = "local";
      settings.server = location.origin;
      engine = makeEngine();
      connectLocal();
    }
  } catch {}
})();
if (!store.get("vs.seenHelp")) {
  store.set("vs.seenHelp", "1");
  openModal("#mHelp");
}

// small debugging hook
window.__vs = { get text() { return text; }, get vectors() { return vectors; }, get boxes() { return boxes; }, get realized() { return realized; }, guessName };
