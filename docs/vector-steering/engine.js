// Text engines for the steering instrument.
//   ClaudeEngine - real model calls through the official Anthropic TypeScript SDK (browser bundle).
//   DemoEngine   - offline, rule-based writer so the page works with no key.
// Both expose the same API:
//   continue({ story, words, boxes, vectors, onText, signal }) -> { refusal?: bool, realized?: [...] }
//   axes(story)                -> [{ name, poles: [..] }]
//   scan(sentences, vectors)   -> [{ vector, sentence, confidence }]
//   opening(premise)           -> string

import Anthropic from "./vendor/anthropic.min.js";

export const DEFAULT_AXES = [
  { name: "tone", poles: ["wry", "tender", "somber", "wondrous"] },
  { name: "tension", poles: ["relaxed", "strained"] },
  { name: "pace", poles: ["lingering", "brisk"] },
  { name: "focus", poles: ["protagonist", "narrator"] },
  { name: "mode", poles: ["description", "action", "dialogue"] },
  { name: "distance", poles: ["close", "distant"] },
];

export function strengthWord(s) {
  return s < 0.34 ? "slight" : s < 0.67 ? "clear" : "strong";
}

// ---------------------------------------------------------------- Claude

const CONT_SYSTEM = `You are the co-writer inside a live, steerable story instrument. You receive the story so far and continue it.

Rules:
- Output only the continuation prose. No preamble, title, notes, or quotation marks around the output.
- Continue seamlessly from the last character of the story. If it stops mid-sentence, finish that sentence first.
- Write about the number of words requested, and end on a sentence boundary.
- Keep characters, setting, tense, and voice consistent with the story so far, unless a steering vector asks for a change.
- Attention items are words or phrases the reader has boxed. Make them matter in what happens next.
- Steering vectors give the direction for the next passage. Strength says how hard to push: slight = a hint, clear = noticeable, strong = dominant. Realise each vector in at least one concrete sentence, without naming the vector itself.`;

const AXES_SYSTEM = `You design steering controls for a story that a reader is co-writing with a model.
Read the story and propose exactly 6 axes the reader could use to steer the next passage.
- name: one lowercase word, such as tone, tension, pace, focus, mode, distance, surprise, weather, memory.
- poles: 2 to 4 short labels (one or two words each), ordered so opposite ideas sit at the two ends.
Poles must be specific to this story. A focus axis names the actual characters or objects in it. A tone axis lists tones that could plausibly fit the next passage.`;

const SCAN_SYSTEM = `You check whether steering was applied to a passage.
You get numbered sentences and numbered steering vectors. For each vector, pick the one sentence that most clearly realises it, and give a confidence from 0 to 1.
Leave a vector out if no sentence realises it.`;

const AXES_SCHEMA = {
  type: "object",
  properties: {
    axes: {
      type: "array",
      items: {
        type: "object",
        properties: {
          name: { type: "string" },
          poles: { type: "array", items: { type: "string" } },
        },
        required: ["name", "poles"],
        additionalProperties: false,
      },
    },
  },
  required: ["axes"],
  additionalProperties: false,
};

export const TASK_HINTS = {
  next: "the most likely next sentence",
  dialogue: "a line of dialogue spoken next",
  twist: "a surprising turn of events",
  action: "a sudden physical action",
  memory: "a memory the main character recalls",
};

const PREDICT_SYSTEM = `You predict how a story could continue. Give 4 clearly different possible next sentences for the requested task.
Each one must follow on directly from the last sentence of the story and fit the steering and attention items if any are given.
For each, give p: your estimate of how likely a skilled author would be to write it next. The four p values sum to 1.`;

const PREDICT_SCHEMA = {
  type: "object",
  properties: {
    predictions: {
      type: "array",
      items: {
        type: "object",
        properties: { text: { type: "string" }, p: { type: "number" } },
        required: ["text", "p"],
        additionalProperties: false,
      },
    },
  },
  required: ["predictions"],
  additionalProperties: false,
};

const SCAN_SCHEMA = {
  type: "object",
  properties: {
    matches: {
      type: "array",
      items: {
        type: "object",
        properties: {
          vector: { type: "integer" },
          sentence: { type: "integer" },
          confidence: { type: "number" },
        },
        required: ["vector", "sentence", "confidence"],
        additionalProperties: false,
      },
    },
  },
  required: ["matches"],
  additionalProperties: false,
};

export class ClaudeEngine {
  constructor({ apiKey, model }) {
    this.client = new Anthropic({ apiKey, dangerouslyAllowBrowser: true });
    this.model = model;
    // Server-side refusal fallback is on by default for Opus 5.5 / Sonnet 5.5.
    // If the API rejects the beta, it is switched off for the rest of the session.
    this.useFallback = /opus-5-5|sonnet-5-5/.test(model);
  }

  params(extra) {
    const p = { model: this.model, ...extra };
    p.output_config = { effort: "low", ...(extra.output_config || {}) };
    if (this.useFallback) {
      p.betas = ["server-side-fallback-2026-07-01"];
      p.fallbacks = "default";
    }
    return p;
  }

  async withFallbackRetry(fn) {
    try {
      return await fn();
    } catch (e) {
      if (this.useFallback && e instanceof Anthropic.BadRequestError && /fallback/i.test(e.message)) {
        this.useFallback = false;
        return await fn();
      }
      throw e;
    }
  }

  async continue({ story, words, boxes, vectors, onText, signal }) {
    const parts = [`<story>\n${story}\n</story>`];
    if (boxes.length) parts.push(`<attention>\n${boxes.map((b) => `- "${b}"`).join("\n")}\n</attention>`);
    if (vectors.length) {
      parts.push(
        `<steering>\n${vectors
          .map((v) => `- ${v.dim}: toward "${v.pole}" (${strengthWord(v.strength)}, ${Math.round(v.strength * 100)}%)`)
          .join("\n")}\n</steering>`
      );
    }
    parts.push(`Continue the story now. Write about ${words} words.`);

    return this.withFallbackRetry(async () => {
      const stream = this.client.beta.messages.stream(
        this.params({
          max_tokens: 4096,
          system: CONT_SYSTEM,
          messages: [{ role: "user", content: parts.join("\n\n") }],
        })
      );
      const onAbort = () => stream.abort();
      signal?.addEventListener("abort", onAbort);
      let stop = null;
      try {
        for await (const ev of stream) {
          if (ev.type === "content_block_delta" && ev.delta.type === "text_delta") onText(ev.delta.text);
          else if (ev.type === "message_delta" && ev.delta.stop_reason) stop = ev.delta.stop_reason;
        }
      } catch (e) {
        if (signal?.aborted || e instanceof Anthropic.APIUserAbortError) return { aborted: true };
        throw e;
      } finally {
        signal?.removeEventListener("abort", onAbort);
      }
      return { refusal: stop === "refusal" };
    });
  }

  async json(system, user, schema) {
    const msg = await this.withFallbackRetry(() =>
      this.client.beta.messages.create(
        this.params({
          max_tokens: 4096,
          system,
          output_config: { format: { type: "json_schema", schema } },
          messages: [{ role: "user", content: user }],
        })
      )
    );
    if (msg.stop_reason === "refusal") throw new Error("The model declined this request.");
    const block = msg.content.find((b) => b.type === "text");
    return JSON.parse(block.text);
  }

  async predict({ story, task, boxes = [], vectors = [] }) {
    let user = `<story>\n${story.slice(-6000)}\n</story>\n\nTask: ${TASK_HINTS[task] || task}.`;
    if (boxes.length) user += `\nAttention items: ${boxes.map((b) => `"${b}"`).join(", ")}.`;
    if (vectors.length) user += `\nSteering: ${vectors.map((v) => `${v.dim} → ${v.pole} (${strengthWord(v.strength)})`).join("; ")}.`;
    const out = await this.json(PREDICT_SYSTEM, user, PREDICT_SCHEMA);
    const preds = (out.predictions || []).filter((p) => p.text).slice(0, 4);
    const sum = preds.reduce((a, p) => a + Math.max(0, p.p), 0) || 1;
    return preds.map((p) => ({ text: p.text.trim(), p: Math.max(0, p.p) / sum })).sort((a, b) => b.p - a.p);
  }

  async axes(story) {
    const out = await this.json(AXES_SYSTEM, `<story>\n${story.slice(-6000)}\n</story>`, AXES_SCHEMA);
    const axes = (out.axes || [])
      .map((a) => ({ name: String(a.name).toLowerCase().split(/\s+/)[0], poles: (a.poles || []).slice(0, 4).map(String) }))
      .filter((a) => a.name && a.poles.length >= 2)
      .slice(0, 6);
    return axes.length >= 2 ? axes : DEFAULT_AXES;
  }

  async scan(sentences, vectors) {
    const user =
      `<sentences>\n${sentences.map((s, i) => `${i}. ${s}`).join("\n")}\n</sentences>\n\n` +
      `<vectors>\n${vectors.map((v, i) => `${i}. ${v.dim}: ${v.pole}`).join("\n")}\n</vectors>`;
    const out = await this.json(SCAN_SYSTEM, user, SCAN_SCHEMA);
    return (out.matches || []).filter(
      (m) => m.vector >= 0 && m.vector < vectors.length && m.sentence >= 0 && m.sentence < sentences.length
    );
  }

  async opening(premise) {
    const msg = await this.withFallbackRetry(() =>
      this.client.beta.messages.create(
        this.params({
          max_tokens: 4096,
          system:
            "Write the opening of a short story: about 70 words of prose, ending on a complete sentence. Name the main character. Output only the prose.",
          messages: [{ role: "user", content: premise || "Surprise me with an evocative, original premise." }],
        })
      )
    );
    const block = msg.content.find((b) => b.type === "text");
    return (block?.text || "").trim();
  }
}

// ---------------------------------------------------------------- Demo (offline)

// Tags: t=tone, x=tension, p=pace, f=focus, m=mode, d=distance.  {N}=name, {B}=boxed word.
const BANK = [
  ["{N} laughed quietly; of course the one door that mattered was the one that stuck.", "t:wry f:char m:action x:relaxed d:close"],
  ["Somewhere a gull complained, as gulls do, about everything at once.", "t:wry m:description x:relaxed d:distant"],
  ["I have never trusted a staircase that counts its own steps, and this one seemed to.", "t:wry f:narrator m:description d:close"],
  ['"Wonderful," {N} said to no one. "Another mystery, and me without a sandwich."', "t:wry f:char m:dialogue x:relaxed"],
  ["The {B} sat there looking smug, the way old things do when they know more than you.", "t:wry m:description B"],
  ["I will not pretend I was brave; I was mostly curious, which is worse.", "t:wry f:narrator d:close"],
  ["{N} touched the {B} gently, the way one might touch the hand of someone asleep.", "t:tender f:char d:close p:lingering B"],
  ["For a moment the cold seemed to soften, and {N} let the quiet settle like a blanket.", "t:tender f:char x:relaxed p:lingering"],
  ["I remember thinking that even ruined things want to be held.", "t:tender f:narrator p:lingering"],
  ['"It\'s all right," {N} whispered, though there was no one to hear it but the dark.', "t:tender f:char m:dialogue d:close"],
  ["Warm light pooled along the {B}, patient and kind, as if it had been waiting for company.", "t:tender m:description p:lingering B"],
  ["The silence that followed was the kind that remembers every name it has swallowed.", "t:somber m:description d:distant p:lingering"],
  ["{N} thought of the long winters the light had stayed dark, and of who had paid for that.", "t:somber f:char p:lingering d:distant"],
  ["I knew then that some doors close for reasons, and that the reasons are rarely kind.", "t:somber f:narrator d:distant"],
  ["Time had worn the {B} down to a shadow of itself, and nothing would make it whole again.", "t:somber m:description B"],
  ['"They never came back," {N} said, and the words fell flat against the stone.', "t:somber f:char m:dialogue"],
  ["Then the {B} began to glow, faintly at first, then brighter, like a held breath let go.", "t:wondrous m:description p:brisk B"],
  ["{N} stared as threads of pale light rose from the floor and braided themselves into the air.", "t:wondrous f:char m:description d:close"],
  ["I have seen many strange things, but never a light that seemed to listen.", "t:wondrous f:narrator"],
  ["Every surface shimmered, as if the whole room were the inside of a shell held up to the sun.", "t:wondrous m:description p:lingering d:distant"],
  ['"Do you see it?" {N} breathed, though the question was mostly for the stars.', "t:wondrous f:char m:dialogue"],
  ["A board cracked somewhere below, and {N} froze.", "x:strained m:action f:char p:brisk d:close"],
  ["Footsteps, slow and deliberate, began to climb the stairs behind {N}.", "x:strained m:action p:brisk f:char"],
  ["The {B} shuddered, and something on the other side pushed back.", "x:strained m:action p:brisk B"],
  ["{N} counted heartbeats, waiting for the sound to come again.", "x:strained f:char d:close p:lingering"],
  ["I should have run; instead I listened, and the listening was worse.", "x:strained f:narrator d:close"],
  ['"Who\'s there?" {N} called, and the dark did not answer.', "x:strained m:dialogue f:char p:brisk"],
  ["{N} grabbed the lantern and took the last steps two at a time.", "m:action p:brisk f:char"],
  ["In three quick moves {N} had the cover off, the latch open, and the key turning.", "m:action p:brisk f:char d:close"],
  ["Outside, the tide went about its slow business, unbothered by any of it.", "x:relaxed m:description d:distant p:lingering"],
  ["The wind eased, and the night grew wide and still.", "x:relaxed m:description d:distant t:tender"],
  ["{N} could feel the grit of salt under each fingernail and the pulse ticking in one thumb.", "d:close f:char m:description p:lingering"],
  ["Up close, the {B} was covered in tiny marks, each one deliberate, each one a word.", "d:close m:description B t:wondrous"],
  ["From the village, the tower would have looked like nothing at all: a dark tooth against the sky.", "d:distant m:description"],
  ["Years later, people would argue about what happened that night, and all of them would be wrong.", "d:distant f:narrator t:somber"],
  ["I tell this part slowly, because it is the part I still do not understand.", "f:narrator p:lingering t:tender"],
  ["{N} wiped the dust away and read the line again, slower this time.", "f:char m:action p:lingering"],
  ['"Fine," {N} muttered. "Show me, then."', "m:dialogue f:char p:brisk t:wry"],
  ["The {B} turned under {N}'s hand, and a draught of cold air came up from below.", "m:action x:strained f:char B"],
  ["It was quiet, the ordinary quiet of a place that has been left alone for a long time.", "x:relaxed m:description p:lingering"],
].map(([s, tags]) => ({ s, tags: new Set(tags.split(" ")) }));

const DEMO_OPENINGS = [
  "The lighthouse on Gull Point had been dark for eleven years when Mara Quill climbed its stairs with a lantern and a borrowed key. Salt had crusted the railings into lace, and every step rang like a struck bell. At the top, the great lens waited under a canvas shroud, and beneath it, scratched into the brass, was a line of writing she did not remember putting there.",
  "Tobias Venn found the map folded inside a library book that nobody had borrowed since the war. It showed his own street, his own house, and one door he had never seen, drawn in ink that still looked wet. That evening he walked the length of the street twice, counting doors, and both times he came up one short.",
  "The orchard had stopped bearing fruit the year Ilse Marrow's grandmother died, and nobody in the valley would say why. Ilse went out at dusk with a lamp and a pair of shears, meaning only to cut back the dead wood. Under the oldest tree she found a small iron gate set flat into the ground, its hinges freshly oiled.",
];

const NOT_NAMES = new Set(["I", "The", "A", "An", "At", "In", "On", "It", "He", "She", "They", "We", "Then", "But", "And", "For", "From", "Every", "Up", "Years", "Somewhere", "Outside", "That", "This", "Under", "Salt", "Do", "Who", "Fine", "Show", "Wonderful", "Another", "Time", "Warm"]);

const PLACE_WORDS = new Set(["Point", "Street", "Road", "Lane", "Hill", "Bay", "Island", "River", "Lake", "Bridge", "House", "Hall", "Park", "Square", "Avenue", "Mountain", "Valley", "Forest", "Sea", "Ocean", "Harbor", "Harbour"]);

export function guessName(story) {
  const counts = new Map();
  const re = /(^|[^.!?"]\s)([A-Z][a-z]{2,})(\s+([A-Z][a-z]+))?/g;
  let m;
  while ((m = re.exec(story))) {
    const w = m[2], next = m[4];
    if (NOT_NAMES.has(w)) continue;
    if (next && PLACE_WORDS.has(next)) continue; // "Gull Point" is a place
    let score = 1;
    if (next && !NOT_NAMES.has(next)) score += 2; // first name + surname
    counts.set(w, (counts.get(w) || 0) + score);
  }
  let best = null, n = 0;
  for (const [w, c] of counts) if (c > n) { best = w; n = c; }
  return best || "the stranger";
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

export class DemoEngine {
  constructor() {
    this.recent = [];
  }

  axisTag(v) {
    const k = { tone: "t", tension: "x", pace: "p", focus: "f", mode: "m", distance: "d" }[v.dim];
    if (!k) return null;
    const pole = k === "f" ? (v.pole === "narrator" ? "narrator" : "char") : v.pole;
    return { k, tag: `${k}:${pole}` };
  }

  pickSentence(vectors, boxes) {
    let best = null, bestScore = -1e9, bestVec = null;
    for (const item of BANK) {
      if (item.tags.has("B") && !boxes.length) continue;
      if (this.recent.includes(item)) continue;
      let score = Math.random() * 0.7, topVec = null, topGain = 0;
      for (const v of vectors) {
        const a = this.axisTag(v);
        if (!a) continue;
        if (item.tags.has(a.tag)) {
          const g = 1.4 * v.strength;
          score += g;
          if (g > topGain) { topGain = g; topVec = v; }
        } else if ([...item.tags].some((t) => t.startsWith(a.k + ":"))) score -= 0.6 * v.strength;
      }
      if (item.tags.has("B")) score += 0.5;
      if (score > bestScore) { bestScore = score; best = item; bestVec = topVec; }
    }
    this.recent.push(best);
    if (this.recent.length > 12) this.recent.shift();
    return { item: best, vec: bestVec };
  }

  async continue({ story, words, boxes, vectors, onText, signal }) {
    const name = guessName(story);
    await sleep(140 + Math.random() * 160);
    let written = 0, sentenceIndex = 0;
    const realized = [];
    // Finish a dangling sentence first.
    if (!/[.!?]["'”’)]*\s*$/.test(story)) {
      const tail = " and then, for a while, nothing moved.";
      for (const w of tail.trim().split(" ")) {
        if (signal?.aborted) return { aborted: true, realized };
        onText(" " + w);
        await sleep(25 + Math.random() * 30);
      }
      sentenceIndex++;
    }
    while (written < words) {
      const { item, vec } = this.pickSentence(vectors, boxes);
      if (vec) realized.push({ vectorId: vec.id, sentence: sentenceIndex });
      const box = boxes.length ? boxes[Math.floor(Math.random() * boxes.length)].toLowerCase().replace(/[^a-z' -]/g, "") : "";
      const s = item.s.replaceAll("{N}", name).replaceAll("{B}", box);
      const ws = s.split(" ");
      for (let i = 0; i < ws.length; i++) {
        if (signal?.aborted) return { aborted: true, realized };
        const lead = i === 0 && Math.random() < 0.18 && written > 20 ? "\n\n" : " ";
        onText(lead + ws[i]);
        written++;
        await sleep(22 + Math.random() * 34);
      }
      sentenceIndex++;
    }
    return { realized };
  }

  async predict({ story, task, boxes = [], vectors = [] }) {
    await sleep(350);
    const name = guessName(story);
    const want = { dialogue: "m:dialogue", action: "m:action", twist: "x:strained", memory: "f:narrator" }[task];
    let pool = BANK.filter((b) => (!want || b.tags.has(want)) && (boxes.length || !b.tags.has("B")));
    pool = pool.sort(() => Math.random() - 0.5).slice(0, 4);
    const w = pool.map(() => Math.random() + 0.2);
    const sum = w.reduce((a, b) => a + b, 0);
    const box = boxes[0]?.toLowerCase().replace(/[^a-z' -]/g, "") || "";
    return pool
      .map((b, i) => ({ text: b.s.replaceAll("{N}", name).replaceAll("{B}", box), p: w[i] / sum }))
      .sort((a, b) => b.p - a.p);
  }

  async axes(story) {
    await sleep(120);
    const name = guessName(story);
    return DEFAULT_AXES.map((a) => (a.name === "focus" ? { name: "focus", poles: [name, "narrator"] } : a));
  }

  async scan() {
    return null; // demo writer reports what it realised directly from continue()
  }

  async opening(premise) {
    await sleep(200);
    if (premise) return premise;
    return DEMO_OPENINGS[Math.floor(Math.random() * DEMO_OPENINGS.length)];
  }
}

// ---------------------------------------------------------------- Local model (real steering)
// Talks to a server on this computer. Two servers speak this API:
// - server/claude_local_server.py: the Claude Code already installed here (prompt steering).
// - server/steer_server.py: an open-weights model, steered inside the model (real attention
//   readout, attention-bias boxes, residual-stream steering vectors, activation scan).

export class LocalEngine {
  constructor({ url, model }) {
    this.url = (url || "").replace(/\/$/, "");
    this.model = model || ""; // which local model to write with (ids from /models)
    this.real = true; // attention comes from the model itself
  }

  async post(path, body, signal) {
    const r = await fetch(this.url + path, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(this.model ? { ...body, model: this.model } : body),
      signal,
    });
    if (!r.ok) {
      let msg = "";
      try { msg = (await r.json()).error || ""; } catch {}
      throw new Error(msg || `local server ${path}: HTTP ${r.status}`);
    }
    return r;
  }

  // What this computer can write with: [{ id, label, available, steering, note }]
  async models() {
    const r = await fetch(this.url + "/models", { cache: "no-store" });
    if (!r.ok) return null; // steer_server.py has no list: it runs one model
    return r.json();
  }

  static vec(v) {
    return { dim: v.dim, pole: v.pole, poles: v.poles, strength: v.strength };
  }

  async health() {
    const r = await fetch(this.url + "/health");
    return r.json();
  }

  async continue({ story, words, boxRanges = [], vectors, onText, onAttn, onInfo, signal }) {
    let r;
    try {
      r = await this.post("/generate", { story, words, boxes: boxRanges, vectors: vectors.map(LocalEngine.vec) }, signal);
    } catch (e) {
      if (signal?.aborted) return { aborted: true };
      throw e;
    }
    const reader = r.body.getReader();
    const dec = new TextDecoder();
    let buf = "";
    try {
      for (;;) {
        const { value, done } = await reader.read();
        if (done) break;
        buf += dec.decode(value, { stream: true });
        let k;
        while ((k = buf.indexOf("\n\n")) >= 0) {
          const line = buf.slice(0, k);
          buf = buf.slice(k + 2);
          if (!line.startsWith("data: ")) continue;
          const ev = JSON.parse(line.slice(6));
          if (ev.t === "text") onText(ev.s);
          else if (ev.t === "attn") onAttn?.(ev.w);
          else if (ev.t === "info") onInfo?.(ev);
          else if (ev.t === "error") throw new Error(ev.msg || "the local model stopped");
        }
        if (signal?.aborted) { reader.cancel().catch(() => {}); return { aborted: true }; }
      }
    } catch (e) {
      if (signal?.aborted) return { aborted: true };
      throw e;
    }
    return {};
  }

  // Several futures sampled by the model in one batch, with its own probability for each.
  async predict({ story, task, boxRanges = [], vectors = [] }) {
    const r = await this.post("/predict", { story, task, n: 3, boxes: boxRanges, vectors: vectors.map(LocalEngine.vec) });
    return (await r.json()).predictions;
  }

  async prepare(v) {
    await this.post("/prepare", LocalEngine.vec(v));
  }

  async analyze(story, boxRanges = []) {
    const r = await this.post("/analyze", { story, boxes: boxRanges });
    return (await r.json()).w;
  }

  async axes(story) {
    const r = await this.post("/axes", { story });
    return (await r.json()).axes;
  }

  // sentences: texts (unused here); ctx: { story, newRanges, baseRanges } in word indexes
  async scan(sentences, vectors, ctx) {
    const r = await this.post("/scan", { story: ctx.story, new: ctx.newRanges, base: ctx.baseRanges, vectors: vectors.map(LocalEngine.vec) });
    return (await r.json()).matches;
  }

  async opening(premise) {
    return premise || DEMO_OPENINGS[Math.floor(Math.random() * DEMO_OPENINGS.length)];
  }
}
