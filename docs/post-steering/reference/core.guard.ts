// Input checks for core.ts. rust-anything calls these before the Rust port too,
// so the port only sees input that passed and does not repeat the checks.

const fail = (fn: string, what: string): never => {
  throw new TypeError(`${fn}: ${what}`);
};
const isStr = (x: unknown): x is string => typeof x === "string";
const isNum = (x: unknown): x is number => typeof x === "number";
const isObj = (x: unknown): x is Record<string, unknown> => typeof x === "object" && x !== null && !Array.isArray(x);

function str(fn: string, name: string, x: unknown) { if (!isStr(x)) fail(fn, `${name} must be a string`); }
function num(fn: string, name: string, x: unknown) { if (!isNum(x)) fail(fn, `${name} must be a number`); }
function platform(fn: string, x: unknown) { if (x !== "linkedin" && x !== "reel") fail(fn, `platform must be "linkedin" or "reel"`); }
function list(fn: string, name: string, x: unknown, item: (v: unknown) => boolean, what: string) {
  if (!Array.isArray(x) || !x.every(item)) fail(fn, `${name} must be an array of ${what}`);
}
const strs = (fn: string, name: string, x: unknown) => list(fn, name, x, isStr, "strings");
const nums = (fn: string, name: string, x: unknown) => list(fn, name, x, isNum, "numbers");
const vecs = (fn: string, x: unknown) =>
  list(fn, "vectors", x, (v) => isObj(v) && isStr(v.dim) && isStr(v.pole) && isNum(v.strength), "{dim, pole, strength}");
const ranges = (fn: string, name: string, x: unknown) =>
  list(fn, name, x, (r) => isObj(r) && isNum(r.a) && isNum(r.b), "{a, b}");
const tokens = (fn: string, x: unknown) => list(fn, "tokens", x, (t) => isObj(t) && isStr(t.w) && isStr(t.sp), "{w, sp}");
const axes = (fn: string, x: unknown) =>
  list(fn, "axes", x, (a) => isObj(a) && isStr(a.name) && Array.isArray(a.poles) && a.poles.every(isStr), "{name, poles}");

export function strengthWord(s: number) { num("strengthWord", "s", s); }
export function clip(t: string, n: number) { str("clip", "t", t); num("clip", "n", n); }
export function wrapText(t: string, n: number) { str("wrapText", "t", t); num("wrapText", "n", n); }
export function platformAxes(p: string) { platform("platformAxes", p); }
export function platformTasks(p: string) { platform("platformTasks", p); }
export function taskHint(task: string) { str("taskHint", "task", task); }
export function platformName(p: string) { platform("platformName", p); }
export function dialAxes(a: unknown) { axes("dialAxes", a); }
export function tokenize(text: string) { str("tokenize", "text", text); }
export function sentenceRanges(t: unknown) { tokens("sentenceRanges", t); }
export function stem(w: string) { str("stem", "w", w); }
export function textAttention(t: unknown, lines: unknown, boxes: unknown, poles: unknown) {
  tokens("textAttention", t);
  ranges("textAttention", "lines", lines);
  ranges("textAttention", "boxes", boxes);
  strs("textAttention", "poles", poles);
}
export function modelAttention(w: unknown, t: unknown, lines: unknown, boxes: unknown) {
  nums("modelAttention", "weights", w);
  tokens("modelAttention", t);
  ranges("modelAttention", "lines", lines);
  ranges("modelAttention", "boxes", boxes);
}
export function dimAngle(i: number, n: number) { num("dimAngle", "i", i); num("dimAngle", "n", n); }
export function poleAngle(i: number, n: number) { num("poleAngle", "i", i); num("poleAngle", "n", n); }
export function pointerAngle(dx: number, dy: number) { num("pointerAngle", "dx", dx); num("pointerAngle", "dy", dy); }
export function dialPick(a: number, n: number, ring: string) {
  num("dialPick", "a", a);
  num("dialPick", "n", n);
  if (ring !== "dim" && ring !== "pole") fail("dialPick", `ring must be "dim" or "pole"`);
}
export function postStats(p: string, text: string) { platform("postStats", p); str("postStats", "text", text); }
export function systemPrompt(p: string, kind: string) {
  platform("systemPrompt", p);
  if (!["continue", "predict", "axes", "scan", "opening"].includes(kind)) fail("systemPrompt", "kind is not a prompt kind");
}
export function continuePrompt(p: string, context: string, draft: string, words: number, boxes: unknown, vectors: unknown) {
  platform("continuePrompt", p);
  str("continuePrompt", "context", context);
  str("continuePrompt", "draft", draft);
  num("continuePrompt", "words", words);
  strs("continuePrompt", "boxes", boxes);
  vecs("continuePrompt", vectors);
}
export function predictPrompt(p: string, context: string, draft: string, task: string, boxes: unknown, vectors: unknown) {
  platform("predictPrompt", p);
  str("predictPrompt", "context", context);
  str("predictPrompt", "draft", draft);
  str("predictPrompt", "task", task);
  strs("predictPrompt", "boxes", boxes);
  vecs("predictPrompt", vectors);
}
export function axesPrompt(p: string, context: string, draft: string) {
  platform("axesPrompt", p);
  str("axesPrompt", "context", context);
  str("axesPrompt", "draft", draft);
}
export function scanPrompt(lines: unknown, vectors: unknown) { strs("scanPrompt", "lines", lines); vecs("scanPrompt", vectors); }
export function openingPrompt(p: string, context: string) { platform("openingPrompt", p); str("openingPrompt", "context", context); }
export function normalizePredictions(preds: unknown, max: number) {
  list("normalizePredictions", "preds", preds, (x) => isObj(x) && isStr(x.text) && isNum(x.p), "{text, p}");
  num("normalizePredictions", "max", max);
}
export function normalizeAxes(a: unknown, p: string) { axes("normalizeAxes", a); platform("normalizeAxes", p); }
export function sseSplit(buffer: string) { str("sseSplit", "buffer", buffer); }
export function guessSubject(text: string, fallback: string) { str("guessSubject", "text", text); str("guessSubject", "fallback", fallback); }
export function guessTopic(text: string, fallback: string) { str("guessTopic", "text", text); str("guessTopic", "fallback", fallback); }
export function demoContinue(
  p: string, context: string, draft: string, words: number, vectors: unknown, boxes: unknown, recent: unknown, seed: number
) {
  platform("demoContinue", p);
  str("demoContinue", "context", context);
  str("demoContinue", "draft", draft);
  num("demoContinue", "words", words);
  vecs("demoContinue", vectors);
  strs("demoContinue", "boxes", boxes);
  nums("demoContinue", "recent", recent);
  num("demoContinue", "seed", seed);
}
export function demoPredict(p: string, context: string, draft: string, task: string, boxes: unknown, seed: number) {
  platform("demoPredict", p);
  str("demoPredict", "context", context);
  str("demoPredict", "draft", draft);
  str("demoPredict", "task", task);
  strs("demoPredict", "boxes", boxes);
  num("demoPredict", "seed", seed);
}
export function demoOpening(p: string, context: string, seed: number) {
  platform("demoOpening", p);
  str("demoOpening", "context", context);
  num("demoOpening", "seed", seed);
}
