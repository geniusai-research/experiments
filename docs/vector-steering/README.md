# Realtime LLM Vector Steering

A live writing instrument. The model writes a story. You steer it while it writes.

Open `index.html` (GitHub Pages: `/vector-steering/`). No build step.

## Controls

| Gesture | Effect |
|---|---|
| Drag the knob **down** | The model writes until the text reaches your pointer. |
| Drag the knob **up** onto a word | Rewind to that word. Write again for a fresh take. |
| Drag the knob **sideways** (or hold it) | Open the dial. It goes deeper the further you drag (see below). |
| Tap the knob | Write about 4 more lines. Tap while writing: stop. |
| Drag across words | Make an attention box. Boxed words get extra weight next. |
| Drag a box | Move it. Double-click (or right-click) to remove. |
| Click a vector label | Remove that vector. |
| `↓` / `space`, `↑`, `esc` | Write, rewind one sentence, stop. |

## The dial: deeper the further you drag

| Distance | Ring | What you pick |
|---|---|---|
| near | 1 · tasks | `next`, `dialogue`, `twist`, `action`, `memory`, or a ◇ steering dimension (`tone`, `tension`, `focus`) |
| further | 2 · options | For a task: several futures the model predicts, each with its probability (tick length). For ◇: a pole; distance = strength. |
| beyond the arc | 3 · commit | For a future: add it, then keep writing. Release on ring 2 to only add it. |

With the local model, a task's futures are real samples. The server feeds the
model a short cue (`dialogue` → an open quote, `twist` → "But then",
`memory` → "<name> remembered") and samples 3 sentences in one batch, with the
current boxes and vectors applied. Each future's share comes from the model's
own token probabilities (mean log-prob, compared at a common 8-token length).
Sampling starts when you rest on a task for 250 ms. It takes about 10–15 s on
a 4-core CPU, and much less on a GPU. With Claude, the futures and their
percentages are the model's written estimates. In demo mode they are canned.

## What each part does

- **Left rail.** One bar per line. Fill = how strongly that line links to the
  text that comes next (TF-IDF cosine against the last ~45 words, the boxed
  words, and the vector poles). Runs locally in the browser.
- **Pins.** The 4 strongest earlier words that link to the frontier. They are
  underlined, with thin lines to the knob.
- **Attention boxes.** Sent to the model as `<attention>` items to make matter.
- **Steering vectors.** The dial dimensions and poles are **generated live**
  from the story (for example `focus: Mara · the lens`). Each vector goes to
  the model as a direction plus a strength (slight / clear / strong).
- **Scan.** After each passage, a second call finds the sentence that realises
  each vector. A dashed line links the vector label to that sentence.
- **Status bar.** Words/s, time to first token, word count (+new), boxes,
  vectors, pins, sound.

## Real steering (local model engine)

Closed APIs (Claude, GPT, Gemini) do not expose attention or activations, so
with them steering can only go through the prompt. To steer what the model is
actually computing, `server/steer_server.py` runs an **open-weights model**
(default `Qwen/Qwen2.5-1.5B`) and works on its internals:

| UI part | What the server really does | Based on |
|---|---|---|
| Left rail, pins | Reads the model's attention: the row of the position that writes the next token, mean over heads, layers ⅓→end, summed per word. Verified: custom attention = stock attention (max logit diff 5e-5). | attention weights |
| Attention boxes | (1) Adds a bias to the attention logits of boxed tokens in the middle layers (all heads). (2) Adds a push toward the boxed words' own hidden state to the residual stream. | PASTA (Zhang et al., ICLR 2024); activation addition |
| Steering vectors | Builds a direction at layer ≈40% depth: mean activation on pole prompts minus mean on the other poles. Adds `strength × α/10 × median residual norm` to every new token's residual stream. | ActAdd (Turner et al. 2023), CAA (Rimsky et al., ACL 2024) |
| Scan | Clean, unsteered pass over the finished text. Projects each new sentence's mean activation on each direction; z-score vs earlier sentences; z ≥ 1 = realised. | linear probe on the steering direction |

Measured in this repo (CPU, Qwen2.5):

- Tone vectors (1.5B, α=8): somber → "grave… heavy clouds covering the
  sky… silence"; wondrous → "A beam issued from that light!… forests made of
  living flowers". Scan z for somber went from −1.3 (baseline) to +1.9.
- Boxes, attention bias only: attention share on the boxed word rose 2.5–4×,
  but the word rarely appeared in the text (0/4 to 1/4).
- Boxes, plus the residual push: related words appeared in 4/4 continuations
  for "salt" and "lantern" (baseline 0/4 and 1/4), on the 0.5B model.
- Too much total push breaks a small model. The server caps the summed push at
  0.9× the residual norm (`max_push`).
- Speed: about 4.5 tokens/s for 1.5B on a 4-core CPU. A GPU or Apple
  Silicon (MPS) is much faster.

Run it:

```bash
cd server
pip install -r requirements.txt
python steer_server.py                 # MODEL=Qwen/Qwen2.5-0.5B for a faster, weaker model
# open http://localhost:8000/  (the page connects to the local model by itself)
```

Settings: `MODEL`, `PORT`, `THREADS`, `STEER_LAYER`. Request knobs: `alpha`
(vector scale, default 8), `box_bias` (default 2.5), `box_steer` (default 0.4),
`max_push` (default 0.9).

Limits: the dial's axes come from a fixed list plus character names from the
story (a 1.5B base model cannot reliably invent axes). The vectors come from
short template prompts, so some poles steer more clearly than others.

## Engines

- **Local (models on this computer).** Settings → local shows a list of what this computer can
  write with, and marks each one available or not.
  - **Claude Code on this computer.** Run `python3 server/claude_local_server.py` (standard
    library only, no key). It calls the `claude` CLI you are already signed in to. Sonnet, Opus
    and Haiku are listed. Steering goes through the prompt: boxes and vectors are written into
    the request, and the scan is Claude's judgement. The rail uses the page's own estimate.
  - **Ollama models** are listed when Ollama is running (prompt steering; not tested here).
  - **Open-weights model, real steering.** Run `server/steer_server.py` instead. See above.
  - The Claude server listens on 127.0.0.1 only and answers only pages from localhost, the
    Vercel site and the GitHub Pages site (`ALLOW_ORIGINS` adds more).

- **Demo (default).** Offline, rule-based writer. It picks tagged sentences
  that match the active vectors. No key, no network.
- **Claude API.** Settings → Claude API → paste an Anthropic API key.
  - Uses the official `@anthropic-ai/sdk` (v1.8.0), bundled to
    `vendor/anthropic.min.js` with esbuild.
  - Calls go straight from the browser to `api.anthropic.com`
    (`dangerouslyAllowBrowser`). The key is kept in `localStorage`. Use a key
    with a low spend limit, and only on your own computer.
  - Models: `claude-opus-5-5` (default), `claude-sonnet-5-5`, `claude-haiku-5-5`.
    All calls use `effort: "low"` for speed.
  - Opus/Sonnet calls enable the server-side refusal fallback
    (`server-side-fallback-2026-07-01`, `fallbacks: "default"`). If the API
    rejects it, the page turns it off and retries.
  - Axes and scan use structured outputs (`output_config.format` JSON schema).

## Files

- `index.html` – layout and styles
- `app.js` – text model, rendering, rail, gestures, generation loop
- `engine.js` – `ClaudeEngine` (SDK calls and prompts) and `DemoEngine`
- `vendor/anthropic.min.js` – browser bundle of the Anthropic SDK

Rebuild the SDK bundle:

```bash
npm install @anthropic-ai/sdk esbuild
echo 'export { default } from "@anthropic-ai/sdk";' > entry.js
npx esbuild entry.js --bundle --format=esm --minify --platform=browser --outfile=vendor/anthropic.min.js
```
