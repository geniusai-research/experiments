// Reference core for Post Steering: the source of truth for the Rust port.
// Pure functions only: no DOM, no network, no clock. Randomness comes in as a seed.
// rust-anything records this file's behaviour, and the Rust port in rust/post-core must match it.
// core.guard.ts checks the inputs first, so the port only sees valid input.

import * as guard from "./core.guard.ts";

export type Platform = "linkedin" | "reel";
export type PromptKind = "continue" | "predict" | "axes" | "scan" | "opening";

export interface Axis { name: string; poles: string[] }
export interface Vec { dim: string; pole: string; strength: number }
export interface Range { a: number; b: number }
export interface Token { w: string; sp: string }
export interface Pred { text: string; p: number }
export interface Attention { lineScore: number[]; pins: number[] }
export interface Stats {
  chars: number; words: number; lines: number; seconds: number; hashtags: number;
  hook: string; limit: number; over: boolean; warnings: string[];
}
export interface Realized { vec: number; sentence: number }
export interface DemoOut { text: string; realized: Realized[]; recent: number[] }
export interface SseOut { events: string[]; rest: string }

// ------------------------------------------------------------------ small helpers

// JS \s, spelled out so the port can match it character for character.
const SPACE = "\t\n\v\f\r \u00a0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a\u2028\u2029\u202f\u205f\u3000\ufeff";
function isSpace(c: string): boolean {
  return SPACE.includes(c);
}

function chars(s: string): string[] {
  return Array.from(s);
}

function tail(s: string, n: number): string {
  const cs = chars(s);
  return cs.length > n ? cs.slice(cs.length - n).join("") : s;
}

// Clamp a word range to whole indexes inside 0..n-1; NaN or empty gives lo > hi.
function span(r: Range, n: number): [number, number] {
  const lo = Math.max(0, Math.ceil(r.a));
  const hi = Math.min(n - 1, Math.floor(r.b));
  return Number.isFinite(lo) && Number.isFinite(hi) ? [lo, hi] : [0, -1];
}

function own(o: Record<string, string>, k: string): string | undefined {
  return Object.prototype.hasOwnProperty.call(o, k) ? o[k] : undefined;
}

function round(x: number): number {
  return Math.floor(x + 0.5);
}

function pct(s: number): number {
  return round(Math.max(0, Math.min(1, s)) * 100);
}

export function strengthWord(s: number): string {
  guard.strengthWord(s);
  return s < 0.34 ? "slight" : s < 0.67 ? "clear" : "strong";
}

export function clip(t: string, n: number): string {
  guard.clip(t, n);
  const cs = chars(t);
  return cs.length > n ? cs.slice(0, Math.max(0, n - 1)).join("") + "…" : t;
}

export function wrapText(t: string, n: number): string[] {
  guard.wrapText(t, n);
  const out: string[] = [];
  let line = "";
  for (const w of splitWords(t)) {
    if (line && chars(line).length + 1 + chars(w).length > n) {
      out.push(line);
      line = w;
    } else line = line ? line + " " + w : w;
  }
  if (line) out.push(line);
  return out;
}

function splitWords(t: string): string[] {
  const out: string[] = [];
  let cur = "";
  for (const c of chars(t)) {
    if (isSpace(c)) {
      if (cur) out.push(cur);
      cur = "";
    } else cur += c;
  }
  if (cur) out.push(cur);
  return out;
}

// ------------------------------------------------------------------ platforms

const AXES: Record<Platform, Axis[]> = {
  linkedin: [
    { name: "tone", poles: ["bold", "warm", "wry", "analytical"] },
    { name: "stance", poles: ["contrarian", "supportive"] },
    { name: "focus", poles: ["reader", "me", "subject"] },
    { name: "format", poles: ["story", "list", "insight"] },
  ],
  reel: [
    { name: "tone", poles: ["hype", "calm", "funny", "raw"] },
    { name: "pace", poles: ["punchy", "slow"] },
    { name: "focus", poles: ["viewer", "creator", "subject"] },
    { name: "format", poles: ["voiceover", "on-screen", "dialogue"] },
  ],
};

const TASKS: Record<Platform, string[]> = {
  linkedin: ["next", "hook", "story", "insight", "proof", "cta"],
  reel: ["next", "hook", "beat", "visual", "caption", "cta"],
};

const TASK_HINTS: Record<string, string> = {
  next: "the most likely next line",
  hook: "a sharper opening hook that stops the scroll",
  story: "a short personal story beat that makes the point real",
  insight: "the key insight, stated plainly",
  proof: "a concrete number, example or result that backs the point",
  cta: "a closing line that invites comments or a follow",
  beat: "the next spoken beat of the script",
  visual: "a shot or b-roll direction for the next beat, in square brackets",
  caption: "a line of on-screen text for the next beat",
};

export function platformAxes(platform: Platform): Axis[] {
  guard.platformAxes(platform);
  return AXES[platform].map((a) => ({ name: a.name, poles: a.poles.slice() }));
}

export function platformTasks(platform: Platform): string[] {
  guard.platformTasks(platform);
  return TASKS[platform].slice();
}

export function taskHint(task: string): string {
  guard.taskHint(task);
  return own(TASK_HINTS, task) || task;
}

export function platformName(platform: Platform): string {
  guard.platformName(platform);
  return platform === "linkedin" ? "LinkedIn post" : "Instagram Reel script";
}

// The dial shows these three axes; the rest stay in the settings.
export function dialAxes(axes: Axis[]): Axis[] {
  guard.dialAxes(axes);
  const pick = ["tone", "stance", "pace", "focus"]
    .map((n) => axes.find((a) => a.name === n))
    .filter((a): a is Axis => !!a)
    .slice(0, 3);
  return pick.length >= 2 ? pick : axes.slice(0, 3);
}

// ------------------------------------------------------------------ text model

export function tokenize(text: string): Token[] {
  guard.tokenize(text);
  const out: Token[] = [];
  let w = "", sp = "";
  for (const c of chars(text)) {
    if (isSpace(c)) {
      if (w) sp += c;
    } else {
      if (sp) {
        out.push({ w, sp });
        w = "";
        sp = "";
      }
      w += c;
    }
  }
  if (w) out.push({ w, sp });
  return out;
}

const END = /[.!?…]["'”’)\]]*$/;

export function sentenceRanges(tokens: Token[]): Range[] {
  guard.sentenceRanges(tokens);
  const out: Range[] = [];
  let a = 0;
  tokens.forEach((t, i) => {
    if (END.test(t.w) || t.sp.includes("\n") || i === tokens.length - 1) {
      out.push({ a, b: i });
      a = i + 1;
    }
  });
  return out;
}

const STOP = new Set(
  "the a an and or but of to in on at by for with from as is was were be been being it its this that these those he she they them his her their i me my we our you your not no so then than there here what which who whom when where why how all any each every some such into onto over under up down out off again once only own same too very can will just would could should had has have do did does doing one ones like about after before while through upon itself himself herself themselves if yet nor also even still more most much many other others another get got make made really thing things dont im its youre".split(" ")
);

export function stem(w: string): string | null {
  guard.stem(w);
  let s = "";
  for (const c of chars(w.toLowerCase().replace(/[’']s$/, ""))) if (c >= "a" && c <= "z") s += c;
  if (s.length < 3 || STOP.has(s)) return null;
  for (const suf of ["ing", "ed", "es", "ly", "s"]) if (s.endsWith(suf) && s.length - suf.length >= 4) return s.slice(0, -suf.length);
  return s;
}

function boxedSet(boxes: Range[], n: number): Set<number> {
  const out = new Set<number>();
  for (const b of boxes) {
    const [lo, hi] = span(b, n);
    for (let i = lo; i <= hi; i++) out.add(i);
  }
  return out;
}

// Local attention: how strongly each line links to the frontier (recent words, boxed words, steering poles).
export function textAttention(tokens: Token[], lines: Range[], boxes: Range[], poles: string[]): Attention {
  guard.textAttention(tokens, lines, boxes, poles);
  const n = tokens.length;
  const stems = tokens.map((t) => stem(t.w));
  const F = Math.min(45, n);
  const frontStart = n - F;
  const df = new Map<string, number>();
  for (const L of lines) {
    const seen = new Set<string>();
    const [lo, hi] = span(L, n);
    for (let i = lo; i <= hi; i++) {
      const s = stems[i];
      if (s && !seen.has(s)) {
        seen.add(s);
        df.set(s, (df.get(s) || 0) + 1);
      }
    }
  }
  const N = Math.max(lines.length, 1);
  const idf = (s: string | null) => Math.log(1 + N / (1 + ((s && df.get(s)) || 0)));
  const front = new Map<string, number>();
  const add = (s: string | null, w: number) => { if (s) front.set(s, (front.get(s) || 0) + w); };
  for (let i = frontStart; i < n; i++) add(stems[i], idf(stems[i]));
  for (const b of boxes) {
    const [lo, hi] = span(b, n);
    for (let i = lo; i <= hi; i++) add(stems[i], 2.5 * idf(stems[i]));
  }
  for (const p of poles) for (const w of splitWords(p)) add(stem(w), 1.5);
  let fn = 0;
  for (const x of front.values()) fn += x * x;
  const fNorm = Math.sqrt(fn) || 1;
  let lineScore = lines.map((L) => {
    const lv = new Map<string, number>();
    const [lo, hi] = span(L, n);
    for (let i = lo; i <= hi; i++) {
      const s = stems[i];
      if (s) lv.set(s, (lv.get(s) || 0) + idf(s));
    }
    let dot = 0, nn = 0;
    for (const [s, x] of lv) {
      nn += x * x;
      dot += x * (front.get(s) || 0);
    }
    return dot / (Math.sqrt(nn) * fNorm || 1);
  });
  let mx = 1e-6;
  for (const s of lineScore) if (s > mx) mx = s;
  lineScore = lineScore.map((s) => Math.pow(s / mx, 0.7));
  const boxed = boxedSet(boxes, n);
  const best = new Map<string, { i: number; score: number }>();
  for (let i = 0; i < frontStart; i++) {
    const s = stems[i];
    if (!s || boxed.has(i) || !front.has(s)) continue;
    const score = (front.get(s) || 0) * idf(s);
    const prev = best.get(s);
    if (!prev || prev.i < i) best.set(s, { i, score });
  }
  const pins = [...best.values()].sort((a, b) => b.score - a.score).slice(0, 4).map((p) => p.i);
  return { lineScore, pins };
}

// Real attention from a local model: per-word weights summed per line.
export function modelAttention(weights: number[], tokens: Token[], lines: Range[], boxes: Range[]): Attention {
  guard.modelAttention(weights, tokens, lines, boxes);
  const n = tokens.length;
  const a = tokens.map((_, i) => (i < weights.length && weights[i] > 0 ? weights[i] : 0));
  let lineScore = lines.map((L) => {
    let s = 0;
    const [lo, hi] = span(L, n);
    for (let i = lo; i <= hi; i++) s += a[i];
    return s;
  });
  let mx = 1e-9;
  for (const s of lineScore) if (s > mx) mx = s;
  lineScore = lineScore.map((s) => Math.sqrt(s / mx));
  const recentFrom = lines.length > 2 ? lines[lines.length - 2].a : n;
  const boxed = boxedSet(boxes, n);
  const pins = a
    .map((w, i) => ({ w, i }))
    .filter((x) => x.i > 0 && x.i < recentFrom && !boxed.has(x.i) && /[A-Za-z]{3,}/.test(tokens[x.i].w))
    .sort((p, q) => q.w - p.w)
    .slice(0, 4)
    .map((x) => x.i);
  return { lineScore, pins };
}

// ------------------------------------------------------------------ dial geometry

export function dimAngle(i: number, n: number): number {
  guard.dimAngle(i, n);
  return Math.PI * (0.92 - (0.84 * i) / Math.max(n - 1, 1));
}

export function poleAngle(i: number, n: number): number {
  guard.poleAngle(i, n);
  return Math.PI * (0.88 - (0.76 * i) / Math.max(n - 1, 1));
}

export function pointerAngle(dx: number, dy: number): number {
  guard.pointerAngle(dx, dy);
  if (dy < 0) return dx < 0 ? Math.PI : 0;
  return Math.atan2(dy, dx);
}

// Index of the ring item nearest to angle a; -1 when the ring is empty.
export function dialPick(a: number, n: number, ring: "dim" | "pole"): number {
  guard.dialPick(a, n, ring);
  let best = -1, bd = Infinity;
  const m = Math.min(Math.floor(n), 64);
  for (let i = 0; i < m; i++) {
    const e = Math.abs((ring === "dim" ? dimAngle(i, m) : poleAngle(i, m)) - a);
    if (e < bd) {
      bd = e;
      best = i;
    }
  }
  return best;
}

// ------------------------------------------------------------------ post checks

const LIMIT_CHARS = 3000;
const SEE_MORE = 210;

export function postStats(platform: Platform, text: string): Stats {
  guard.postStats(platform, text);
  const body = text.trim();
  const toks = tokenize(body);
  const words = toks.length;
  const nChars = chars(body).length;
  const lineList = body ? body.split("\n") : [];
  const hashtags = toks.filter((t) => t.w.startsWith("#") && chars(t.w).length > 1).length;
  const first = (lineList.find((l) => l.trim()) || "").trim();
  const warnings: string[] = [];
  if (platform === "linkedin") {
    const seconds = round(words / 4);
    const hook = clip(first, SEE_MORE);
    if (chars(first).length > SEE_MORE) warnings.push(`Hook runs past "see more" (${chars(first).length} chars).`);
    if (hashtags > 5) warnings.push(`${hashtags} hashtags: 3 is plenty.`);
    if (lineList.some((l) => chars(l).length > 320)) warnings.push("Long block: add a line break.");
    const over = nChars > LIMIT_CHARS;
    if (over) warnings.push(`Over the ${LIMIT_CHARS} character limit by ${nChars - LIMIT_CHARS}.`);
    return { chars: nChars, words, lines: lineList.length, seconds, hashtags, hook, limit: LIMIT_CHARS, over, warnings };
  }
  const seconds = round(words / 2.5);
  const hookWords = tokenize(first);
  const hook = hookWords.slice(0, 8).map((t) => t.w).join(" ");
  if (hookWords.length > 12) warnings.push("Slow hook: say it in under 3 seconds.");
  if (seconds > 75) warnings.push(`${seconds}s is long for a Reel: aim for 45-75s.`);
  const over = seconds > 90;
  if (over) warnings.push("Over 90 seconds.");
  return { chars: nChars, words, lines: lineList.length, seconds, hashtags, hook, limit: 90, over, warnings };
}

// ------------------------------------------------------------------ prompts

const VOICE: Record<Platform, string> = {
  linkedin: `You are the co-writer inside a live, steerable LinkedIn post editor.
Write like a real person on LinkedIn: short lines, plain words, one idea per line, white space between beats.
No hashtag walls (at most 3, only at the very end), no emoji spam, no "I'm humbled to announce", no corporate filler.`,
  reel: `You are the co-writer inside a live, steerable Instagram Reel script editor.
Write a spoken script: short beats, one beat per line, said out loud in 45 to 75 seconds.
The first beat must hook in under 3 seconds. Put shot or b-roll directions in square brackets on their own line when they help.`,
};

const KIND: Record<PromptKind, string> = {
  continue: `You receive the source context and the draft so far, and you continue the draft.
Rules:
- Output only the continuation text. No preamble, title, notes, or quotation marks around the output.
- Continue seamlessly from the last character of the draft. If it stops mid-sentence, finish that sentence first.
- Write about the number of words requested, and end on a complete line.
- Stay true to the source context: do not invent facts, numbers or names that are not in it.
- Attention items are words or phrases the writer has boxed. Make them matter in what comes next.
- Steering vectors give the direction for the next lines. Strength says how hard to push: slight = a hint, clear = noticeable, strong = dominant. Realise each vector in at least one concrete line, without naming the vector itself.`,
  predict: `You predict how the draft could continue. Give 4 clearly different options for the requested task.
Each one must follow on directly from the last line of the draft, stay true to the source context, and fit the steering and attention items if any are given.
For each, give p: your estimate of how likely a skilled writer would be to write it next. The four p values sum to 1.`,
  axes: `You design steering controls for a post that a writer is co-writing with a model.
Read the context and the draft and propose exactly 4 axes the writer could use to steer the next lines.
- name: one lowercase word, such as tone, stance, pace, focus, format, energy.
- poles: 2 to 4 short labels (one or two words each), ordered so opposite ideas sit at the two ends.
Poles must be specific to this post. A focus axis names the actual people, products or ideas in it.`,
  scan: `You check whether steering was applied to a passage.
You get numbered lines and numbered steering vectors. For each vector, pick the one line that most clearly realises it, and give a confidence from 0 to 1.
Leave a vector out if no line realises it.`,
  opening: `Write only the opening hook: one or two short lines, about 20 words, that make the right reader stop scrolling.
Base it on the source context. Output only the hook text.`,
};

export function systemPrompt(platform: Platform, kind: PromptKind): string {
  guard.systemPrompt(platform, kind);
  return VOICE[platform] + "\n\n" + KIND[kind];
}

function steeringBlock(vectors: Vec[]): string {
  return vectors
    .map((v) => `- ${v.dim}: toward "${v.pole}" (${strengthWord(v.strength)}, ${pct(v.strength)}%)`)
    .join("\n");
}

function contextBlock(context: string): string {
  const c = context.trim();
  return c ? `<context>\n${tail(c, 12000)}\n</context>` : "<context>\n(none given: write from general knowledge, and keep claims modest)\n</context>";
}

export function continuePrompt(platform: Platform, context: string, draft: string, words: number, boxes: string[], vectors: Vec[]): string {
  guard.continuePrompt(platform, context, draft, words, boxes, vectors);
  const parts = [contextBlock(context), `<draft platform="${platformName(platform)}">\n${tail(draft, 8000)}\n</draft>`];
  if (boxes.length) parts.push(`<attention>\n${boxes.map((b) => `- "${b}"`).join("\n")}\n</attention>`);
  if (vectors.length) parts.push(`<steering>\n${steeringBlock(vectors)}\n</steering>`);
  parts.push(`Continue the ${platformName(platform)} now. Write about ${Math.max(1, round(words))} words.`);
  return parts.join("\n\n");
}

export function predictPrompt(platform: Platform, context: string, draft: string, task: string, boxes: string[], vectors: Vec[]): string {
  guard.predictPrompt(platform, context, draft, task, boxes, vectors);
  let user = `${contextBlock(context)}\n\n<draft platform="${platformName(platform)}">\n${tail(draft, 6000)}\n</draft>\n\nTask: ${taskHint(task)}.`;
  if (boxes.length) user += `\nAttention items: ${boxes.map((b) => `"${b}"`).join(", ")}.`;
  if (vectors.length) user += `\nSteering: ${vectors.map((v) => `${v.dim} → ${v.pole} (${strengthWord(v.strength)})`).join("; ")}.`;
  return user;
}

export function axesPrompt(platform: Platform, context: string, draft: string): string {
  guard.axesPrompt(platform, context, draft);
  return `${contextBlock(context)}\n\n<draft platform="${platformName(platform)}">\n${tail(draft, 6000)}\n</draft>`;
}

export function scanPrompt(lines: string[], vectors: Vec[]): string {
  guard.scanPrompt(lines, vectors);
  return (
    `<lines>\n${lines.map((s, i) => `${i}. ${s}`).join("\n")}\n</lines>\n\n` +
    `<vectors>\n${vectors.map((v, i) => `${i}. ${v.dim}: ${v.pole}`).join("\n")}\n</vectors>`
  );
}

export function openingPrompt(platform: Platform, context: string): string {
  guard.openingPrompt(platform, context);
  return `${contextBlock(context)}\n\nWrite the opening hook of the ${platformName(platform)}.`;
}

// ------------------------------------------------------------------ model output clean-up

export function normalizePredictions(preds: Pred[], max: number): Pred[] {
  guard.normalizePredictions(preds, max);
  const seen = new Set<string>();
  const out: Pred[] = [];
  for (const p of preds) {
    const text = p.text.trim();
    const key = text.toLowerCase();
    if (!text || seen.has(key)) continue;
    seen.add(key);
    out.push({ text, p: Number.isFinite(p.p) ? Math.max(0, p.p) : 0 });
    if (out.length >= max) break;
  }
  let sum = 0;
  for (const p of out) sum += p.p;
  if (!(sum > 0)) sum = 0;
  return out
    .map((p) => ({ text: p.text, p: sum ? p.p / sum : 1 / out.length }))
    .sort((a, b) => b.p - a.p);
}

export function normalizeAxes(axes: Axis[], platform: Platform): Axis[] {
  guard.normalizeAxes(axes, platform);
  const out: Axis[] = [];
  for (const a of axes) {
    const name = splitWords(a.name.toLowerCase())[0] || "";
    const poles = a.poles.map((p) => p.trim()).filter((p) => p).slice(0, 4);
    if (name && poles.length >= 2) out.push({ name, poles });
    if (out.length >= 6) break;
  }
  return out.length >= 2 ? out : platformAxes(platform);
}

// Server-sent events: split a buffer into complete events (their joined data lines) and the unfinished rest.
export function sseSplit(buffer: string): SseOut {
  guard.sseSplit(buffer);
  const norm = buffer.split("\r\n").join("\n");
  const blocks = norm.split("\n\n");
  const rest = blocks.pop() || "";
  const events: string[] = [];
  for (const block of blocks) {
    const data: string[] = [];
    for (const line of block.split("\n")) {
      if (line.startsWith("data:")) data.push(line.startsWith("data: ") ? line.slice(6) : line.slice(5));
    }
    if (data.length) events.push(data.join("\n"));
  }
  return { events, rest };
}

// ------------------------------------------------------------------ names and topics

const NOT_NAMES = new Set(
  "I The A An At In On It He She They We Then But And For From Every Up Years Somewhere Outside That This Under Do Who Fine Show Another Time Most Here What Why How My Our You Your If When Stop Don Most Nobody Everyone Last Next First Today Yesterday Tomorrow Monday Tuesday Wednesday Thursday Friday Saturday Sunday January February March April May June July August September October November December Instagram LinkedIn Reel Reels Post Posts Hook".split(" ")
);

function isUpper(c: string): boolean { return c >= "A" && c <= "Z"; }
function isLower(c: string): boolean { return c >= "a" && c <= "z"; }

// The most mentioned proper name (a person, brand or product); fallback when there is none.
export function guessSubject(text: string, fallback: string): string {
  guard.guessSubject(text, fallback);
  const cs = chars(text);
  const counts = new Map<string, number>();
  let i = 0;
  while (i < cs.length) {
    const startOk = i === 0 || (i >= 2 && isSpace(cs[i - 1]) && !".!?\"".includes(cs[i - 2])) || (i === 1 && isSpace(cs[0]));
    if (startOk && isUpper(cs[i])) {
      let j = i + 1;
      while (j < cs.length && isLower(cs[j])) j++;
      if (j - i >= 3 && (j >= cs.length || !isLower(cs[j]))) {
        const w = cs.slice(i, j).join("");
        // optional second capitalised word
        let k = j;
        while (k < cs.length && isSpace(cs[k])) k++;
        let next = "";
        if (k > j && k < cs.length && isUpper(cs[k])) {
          let m = k + 1;
          while (m < cs.length && isLower(cs[m])) m++;
          if (m - k >= 2) next = cs.slice(k, m).join("");
        }
        if (!NOT_NAMES.has(w)) {
          const score = next && !NOT_NAMES.has(next) ? 3 : 1;
          counts.set(w, (counts.get(w) || 0) + score);
        }
        i = j;
        continue;
      }
    }
    i++;
  }
  let best = "", n = 0;
  for (const [w, c] of counts) if (c > n) { best = w; n = c; }
  return best || fallback;
}

// Time words (and generic words such as "people") are frequent in notes but never the topic.
const TIME_WORDS = new Set(["week", "weekly", "day", "daily", "month", "monthly", "year", "yearly", "hour", "minut", "minute", "second", "time", "today", "person", "people"]);

// The most repeated content word of the context; fallback when there is none.
// It keeps its capital only when every mention has one (a name such as "Brightdesk").
export function guessTopic(text: string, fallback: string): string {
  guard.guessTopic(text, fallback);
  const counts = new Map<string, { w: string; n: number; cap: boolean }>();
  for (const t of tokenize(text)) {
    const s = stem(t.w);
    if (!s || TIME_WORDS.has(s)) continue;
    let w = "";
    for (const c of chars(t.w)) if ((c >= "a" && c <= "z") || (c >= "A" && c <= "Z") || c === "-") w += c;
    w = w.replace(/^-+|-+$/g, "");
    const cap = isUpper(chars(w)[0] || "");
    const e = counts.get(s);
    if (e) {
      e.n++;
      e.cap = e.cap && cap;
    } else counts.set(s, { w: w || s, n: 1, cap });
  }
  let best = "", n = 0;
  for (const e of counts.values()) if (e.n > n) { best = e.cap ? e.w : e.w.toLowerCase(); n = e.n; }
  return best || fallback;
}

// ------------------------------------------------------------------ demo writer (offline)

// mulberry32: a small seeded generator, so the demo is reproducible from a seed.
function rng(seed: number): () => number {
  let a = seed | 0;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

// Tags: t=tone, s=stance/pace, f=focus (you/me/subject), m=format, B=uses a boxed word.
// {S}=subject, {T}=topic, {B}=boxed word.
const BANK: Record<Platform, [string, string][]> = {
  linkedin: [
    ["Most people get {T} wrong.", "t:bold s:contrarian f:you m:insight"],
    ["I used to think {T} was about working harder.", "t:warm f:me m:story"],
    ["Here is the part nobody tells you about {T}.", "t:bold f:you m:insight"],
    ["It took me three tries to admit it.", "t:warm f:me m:story"],
    ["{S} changed how I see {T}.", "f:subject m:story t:warm"],
    ["The numbers were not even close.", "t:analytical m:insight s:contrarian"],
    ["We measured it for six weeks before saying a word.", "t:analytical f:me m:story"],
    ["1. Start smaller than feels right.", "m:list t:analytical f:you"],
    ["2. Ship before you feel ready.", "m:list t:bold f:you"],
    ["3. Write down what you learned, every week.", "m:list t:warm f:you"],
    ["Hot take: {T} is not a talent problem. It's a habit problem.", "t:bold s:contrarian m:insight"],
    ["And honestly? That's fine.", "t:wry s:supportive f:you"],
    ["If you're stuck on {T} right now, you're not behind.", "t:warm s:supportive f:you"],
    ["Turns out the {B} was the whole point.", "t:wry m:insight B"],
    ["Everyone talks about the {B}. Almost nobody measures it.", "t:analytical s:contrarian B"],
    ["I almost deleted this post. Then I remembered why I started.", "t:wry f:me m:story"],
    ["Here is what {S} did differently.", "f:subject m:list t:analytical"],
    ["The lesson was simple, and it stung a little.", "t:warm f:me m:insight"],
    ["You don't need permission to get good at {T}.", "t:bold s:supportive f:you"],
    ["Small, boring, repeated. That's the whole playbook.", "t:wry m:insight s:contrarian"],
    ["What would you add?", "f:you s:supportive m:insight"],
    ["If this helped, pass it to one person who needs it.", "f:you s:supportive t:warm"],
    ["Disagree? Tell me where I'm wrong.", "t:bold s:contrarian f:you"],
    ["{S} said it best: do the obvious thing, on purpose.", "f:subject t:wry m:insight"],
  ],
  reel: [
    ["Stop scrolling if {T} still confuses you.", "t:hype s:punchy f:viewer m:voiceover"],
    ["Okay, real talk about {T}.", "t:raw s:punchy f:creator m:voiceover"],
    ["[Close-up: hands, fast cuts]", "m:on-screen s:punchy t:hype"],
    ["[On screen: \"{T} in 30 seconds\"]", "m:on-screen s:punchy f:viewer"],
    ["Here's the thing nobody shows you.", "t:hype f:viewer m:voiceover"],
    ["I tried this for a week. Day one was a mess.", "t:funny f:creator m:voiceover"],
    ["Breathe. This part is easier than it looks.", "t:calm s:slow f:viewer m:voiceover"],
    ["Step one: keep it stupidly simple.", "s:punchy f:viewer m:voiceover"],
    ["Step two: do it again tomorrow.", "s:punchy f:viewer t:calm"],
    ["\"Wait, that's it?\" Yep. That's it.", "m:dialogue t:funny s:punchy"],
    ["[Cut to {S}, nodding like they knew all along]", "m:on-screen f:subject t:funny"],
    ["{S} does this every single morning.", "f:subject m:voiceover t:calm"],
    ["Watch what happens to the {B}.", "t:hype s:punchy B m:voiceover"],
    ["[Slow push-in on the {B}]", "m:on-screen s:slow B"],
    ["Honestly? I almost didn't post this.", "t:raw f:creator s:slow"],
    ["No filter. No script. Just what worked.", "t:raw s:punchy f:creator"],
    ["Me, explaining {T} to my mum: \"It's like a recipe.\"", "m:dialogue t:funny f:creator"],
    ["Take a second with that.", "t:calm s:slow f:viewer"],
    ["Here's the before. Here's the after.", "s:punchy t:hype m:voiceover"],
    ["Save this for later. You'll want it.", "f:viewer s:punchy t:hype"],
    ["Follow for part two.", "f:viewer s:punchy t:hype"],
    ["Comment \"{T}\" and I'll send you the checklist.", "f:viewer t:hype m:voiceover"],
  ],
};

const HOOKS: Record<Platform, string[]> = {
  linkedin: [
    "I was wrong about {T}.",
    "{T} is simpler than we make it.",
    "Three years of {T}, in one post.",
  ],
  reel: [
    "You're doing {T} the hard way.",
    "{T} in 30 seconds. Go.",
    "POV: you finally get {T}.",
  ],
};

const DIM_KEY: Record<string, string> = { tone: "t", stance: "s", pace: "s", focus: "f", format: "m" };

function focusTag(pole: string): string {
  return ["reader", "viewer", "you"].includes(pole) ? "you" : ["me", "creator"].includes(pole) ? "me" : "subject";
}

function tagOf(v: Vec): string | null {
  const k = own(DIM_KEY, v.dim);
  if (!k) return null;
  return k === "f" ? "f:" + focusTag(v.pole) : k + ":" + v.pole;
}

function hasTag(tags: string, tag: string): boolean {
  return (" " + tags + " ").includes(" " + tag + " ");
}

function hasKey(tags: string, k: string): boolean {
  return tags.split(" ").some((t) => t.startsWith(k + ":"));
}

function fill(s: string, subject: string, topic: string, box: string): string {
  return s.split("{S}").join(subject).split("{T}").join(topic).split("{B}").join(box);
}

function cleanBox(b: string): string {
  let out = "";
  for (const c of chars(b.toLowerCase())) if ((c >= "a" && c <= "z") || c === "'" || c === " " || c === "-") out += c;
  return out.trim();
}

function capFirst(s: string): string {
  const cs = chars(s);
  if (!cs.length) return s;
  return cs[0].toUpperCase() + cs.slice(1).join("");
}

// The next chunk of an offline demo draft: about `words` words, with which vector each sentence realised.
export function demoContinue(
  platform: Platform, context: string, draft: string, words: number,
  vectors: Vec[], boxes: string[], recent: number[], seed: number
): DemoOut {
  guard.demoContinue(platform, context, draft, words, vectors, boxes, recent, seed);
  const r = rng(seed);
  const bank = BANK[platform];
  const subject = guessSubject(context + "\n" + draft, platform === "linkedin" ? "my team" : "my friend");
  const topic = guessTopic(context || draft, "this");
  const kept = recent.filter((x) => x >= 0 && x < bank.length).slice(-12);
  const realized: Realized[] = [];
  let text = "";
  let written = 0, sentence = 0;
  const body = draft.replace(/\s+$/, "");
  if (body && !END.test(body)) {
    text += " and that was the moment it clicked.";
    written += 7;
    sentence++;
  }
  const target = Math.max(1, Math.min(400, round(words)));
  let loops = 0;
  while (written < target && loops++ < 200) {
    let best = -1, bestScore = -Infinity, bestVec = -1;
    for (let i = 0; i < bank.length; i++) {
      const tags = bank[i][1];
      if (hasTag(tags, "B") && !boxes.length) continue;
      if (kept.includes(i)) continue;
      let score = r() * 0.7, topGain = 0, topVec = -1;
      vectors.forEach((v, vi) => {
        const tag = tagOf(v);
        if (!tag) return;
        const st = Math.max(0, Math.min(1, v.strength));
        if (hasTag(tags, tag)) {
          const g = 1.4 * st;
          score += g;
          if (g > topGain) { topGain = g; topVec = vi; }
        } else if (hasKey(tags, tag.split(":")[0])) score -= 0.6 * st;
      });
      if (hasTag(tags, "B")) score += 0.5;
      if (score > bestScore) { bestScore = score; best = i; bestVec = topVec; }
    }
    if (best < 0) {
      kept.length = 0;
      continue;
    }
    kept.push(best);
    if (kept.length > 12) kept.shift();
    if (bestVec >= 0) realized.push({ vec: bestVec, sentence });
    const box = boxes.length ? cleanBox(boxes[Math.floor(r() * boxes.length)]) : "";
    const line = fill(bank[best][0], subject, topic, box);
    // LinkedIn: one idea per line, often with a blank line between. Reels: one beat per line.
    const lead = !body && !text ? "" : platform === "reel" ? "\n" : r() < 0.55 ? "\n\n" : "\n";
    text += lead + line;
    written += tokenize(line).length;
    sentence++;
  }
  return { text, realized, recent: kept };
}

export function demoPredict(platform: Platform, context: string, draft: string, task: string, boxes: string[], seed: number): Pred[] {
  guard.demoPredict(platform, context, draft, task, boxes, seed);
  const r = rng(seed);
  const subject = guessSubject(context + "\n" + draft, platform === "linkedin" ? "my team" : "my friend");
  const topic = guessTopic(context || draft, "this");
  const want: Record<string, string> = {
    hook: "t:bold", story: "m:story", insight: "m:insight", proof: "t:analytical", cta: "f:you",
    beat: "m:voiceover", visual: "m:on-screen", caption: "m:on-screen",
  };
  const tag = own(want, task);
  const bank = BANK[platform];
  let pool: number[] = [];
  for (let i = 0; i < bank.length; i++) {
    const tags = bank[i][1];
    if ((!tag || hasTag(tags, tag)) && (boxes.length || !hasTag(tags, "B"))) pool.push(i);
  }
  for (let i = pool.length - 1; i > 0; i--) {
    const j = Math.floor(r() * (i + 1));
    const t = pool[i];
    pool[i] = pool[j];
    pool[j] = t;
  }
  pool = pool.slice(0, 4);
  const w = pool.map(() => r() + 0.2);
  let sum = 0;
  for (const x of w) sum += x;
  const box = boxes.length ? cleanBox(boxes[0]) : "";
  const preds = pool.map((i, k) => ({ text: fill(bank[i][0], subject, topic, box), p: w[k] / sum }));
  return preds.sort((a, b) => b.p - a.p);
}

export function demoOpening(platform: Platform, context: string, seed: number): string {
  guard.demoOpening(platform, context, seed);
  const r = rng(seed);
  const hooks = HOOKS[platform];
  const topic = guessTopic(context, "this");
  return capFirst(fill(hooks[Math.floor(r() * hooks.length)], "", topic, ""));
}
