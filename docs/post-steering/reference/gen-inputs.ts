// Writes inputs.jsonl: realistic calls for `rust-anything record --inputs`.
// All names, products and numbers are made up.
import * as c from "./core.ts";
import { writeFileSync } from "node:fs";

const CONTEXTS = [
  "Nora Patel runs Brightdesk, a small design studio. Brightdesk moved from weekly status meetings to written updates. Meetings dropped from six hours a week to one. The team ships faster and clients get clearer updates.",
  "Our startup Fernway tested cold email against warm intros for 90 days. Warm intros converted at 18 percent, cold email at 2 percent. Founders waste time on volume when trust does the work.",
  "Recipe reel: 10 minute miso pasta. Boil pasta, mix miso with butter and garlic, toss with pasta water. Top with spring onion. Cheap, fast, weeknight friendly.",
  "Lessons from shipping a mobile app solo in 2026: scope small, test on real phones early, write release notes for humans. Toby Reyes launched Pocketlog after 14 months.",
  "",
  "Café notes — naïve résumé tips: keep it to one page, numbers over adjectives, cut the objective line. 👋 Ünïcode test: São Paulo, Zürich, İstanbul.",
  "Hiring tip from Grace Okafor at Lumen Labs: ask candidates to explain a past mistake. Good hires name the fix, not the blame.",
];

const DRAFTS = [
  "",
  "I was wrong about written updates.",
  "Most people get cold email wrong.\n\nHere is the part nobody tells you about trust.",
  "Stop scrolling if pasta still confuses you.\n[Close-up: hands, fast cuts]\nStep one: keep it stupidly simple.",
  "Three years of hiring, in one post.\n\n1. Start smaller than feels right.\n2. Ship before you feel ready.\nAnd then",
  "Okay, real talk about résumés…\nNo filter. No script. Just what worked.",
  "We measured it for six weeks before saying a word. The numbers were not even close! #growth #startups #founders #sales #b2b #marketing",
];

const lines: string[] = [];
const add = (fn: string, args: unknown[]) => lines.push(JSON.stringify({ fn, args }));
let seed = 1;
const rnd = () => {
  seed = (seed * 16807) % 2147483647;
  return seed / 2147483647;
};
const pick = <T>(xs: T[]): T => xs[Math.floor(rnd() * xs.length)];
const platforms: c.Platform[] = ["linkedin", "reel"];

function vectorsFor(p: c.Platform): c.Vec[] {
  const axes = c.platformAxes(p);
  const out: c.Vec[] = [];
  const n = Math.floor(rnd() * 4);
  for (let i = 0; i < n; i++) {
    const a = pick(axes);
    out.push({ dim: a.name, pole: pick(a.poles), strength: Math.round(rnd() * 100) / 100 });
  }
  if (rnd() < 0.15) out.push({ dim: "focus", pole: "Nora", strength: 0.7 });
  if (rnd() < 0.1) out.push({ dim: "weather", pole: "stormy", strength: 1.4 });
  return out;
}

function boxesFor(draft: string): string[] {
  const toks = c.tokenize(draft);
  if (!toks.length || rnd() < 0.4) return [];
  return [pick(toks).w, ...(rnd() < 0.3 ? [pick(toks).w + " " + pick(toks).w] : [])];
}

for (const p of platforms) {
  add("platformAxes", [p]);
  add("platformTasks", [p]);
  add("platformName", [p]);
  add("dialAxes", [c.platformAxes(p)]);
  for (const k of ["continue", "predict", "axes", "scan", "opening"]) add("systemPrompt", [p, k]);
  for (const t of [...c.platformTasks(p), "constructor", "__proto__", "toString"]) add("taskHint", [t]);
}
add("dialAxes", [[{ name: "mood", poles: ["a", "b"] }, { name: "tone", poles: ["x", "y"] }]]);
add("dialAxes", [[{ name: "pace", poles: ["fast", "slow"] }, { name: "stance", poles: ["for", "against"] }, { name: "focus", poles: ["me"] }]]);

for (let k = 0; k < 160; k++) {
  const p = pick(platforms);
  const context = pick(CONTEXTS);
  let draft = pick(DRAFTS);
  const vectors = vectorsFor(p);
  const words = pick([5, 12, 30, 60, 0, 2.5, 400, 1000]);
  if (rnd() < 0.5) {
    const out = c.demoContinue(p, context, draft, 25, vectors, [], [], k);
    draft = draft + out.text;
  }
  const boxes = boxesFor(draft);
  const recent = rnd() < 0.3 ? [0, 3, 5, 99, -1] : [];
  add("demoContinue", [p, context, draft, words, vectors, boxes, recent, k * 7919 - 50000]);
  add("demoPredict", [p, context, draft, pick([...c.platformTasks(p), "dialogue", "toString"]), boxes, k * 31 + 0.5]);
  add("demoOpening", [p, context, k * 131]);
  add("postStats", [p, draft]);
  add("continuePrompt", [p, context, draft, words, boxes, vectors]);
  add("predictPrompt", [p, context, draft, pick(c.platformTasks(p)), boxes, vectors]);
  add("axesPrompt", [p, context, draft]);
  add("openingPrompt", [p, context]);
  add("guessSubject", [context + "\n" + draft, "my team"]);
  add("guessTopic", [context, "this"]);
  const toks = c.tokenize(draft);
  const sents = c.sentenceRanges(toks);
  add("tokenize", [draft]);
  add("sentenceRanges", [toks]);
  const nb = toks.length;
  const bx = nb && rnd() < 0.6 ? [{ a: Math.floor(rnd() * nb), b: Math.min(nb - 1, Math.floor(rnd() * nb) + 1) }] : [];
  add("textAttention", [toks, sents, bx, vectors.map((v) => v.pole)]);
  add("modelAttention", [toks.map(() => Math.round(rnd() * 1000) / 1000), toks, sents, bx]);
  const lineTexts = sents.map((s) => toks.slice(s.a, s.b + 1).map((t) => t.w).join(" "));
  add("scanPrompt", [lineTexts, vectors]);
  if (toks.length) add("stem", [pick(toks).w]);
  add("clip", [draft, pick([0, 1, 5, 24, 210])]);
  add("wrapText", [draft, pick([1, 10, 22, 40])]);
  const raw = c.demoPredict(p, context, draft, "next", boxes, k);
  if (rnd() < 0.3) raw.push({ text: raw[0]?.text.toUpperCase() || "x", p: 0.5 });
  if (rnd() < 0.2) raw.push({ text: "   ", p: 0.9 });
  add("normalizePredictions", [raw, pick([1, 3, 4, 5])]);
}

add("normalizePredictions", [[{ text: "a", p: 0 }, { text: "b", p: 0 }], 4]);
add("normalizePredictions", [[{ text: "a", p: -1 }, { text: "b", p: 1e308 }, { text: "c", p: 1e308 }], 4]);
add("normalizeAxes", [[{ name: "Tone Of Voice", poles: [" bold ", "", "calm"] }, { name: "Energy", poles: ["low", "high", "x", "y", "z"] }], "linkedin"]);
add("normalizeAxes", [[{ name: "  ", poles: ["a", "b"] }], "reel"]);
add("sseSplit", ['data: {"choices":[{"delta":{"content":"Hi"}}]}\n\ndata: [DONE]\n\n']);
add("sseSplit", ["event: content_block_delta\r\ndata: {\"a\":1}\r\n\r\n: comment\n\ndata:x\ndata: y\n\ndata: part"]);
add("sseSplit", ["data: one\n\n\n\ndata: two"]);
for (const [dx, dy] of [[1, 1], [-1, -1], [0, -0], [-0, 0], [0, 0], [-5, 2], [3, -0.0001]]) add("pointerAngle", [dx, dy]);
for (const n of [0, 1, 2, 3, 5, 8, 64, 1000]) for (const a of [0, 0.5, 1.5, Math.PI, -1]) {
  add("dialPick", [a, n, "dim"]);
  add("dialPick", [a, n, "pole"]);
}

writeFileSync(new URL("./inputs.jsonl", import.meta.url), lines.join("\n") + "\n");
console.log(`${lines.length} inputs`);
