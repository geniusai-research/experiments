# Post Steering

A live writer for **LinkedIn posts** and **Instagram Reel scripts**. You give it context. The
model writes. You steer it while it writes, with the knob and the dial from
[Realtime LLM Vector Steering](../vector-steering/).

The whole app is **Rust compiled to WebAssembly**. `index.html` only loads it.

## Use it

1. Pick the platform: LinkedIn post or Instagram Reel.
2. Paste the context: notes, an article, a transcript or a few bullets.
3. Pick the LLM in the drop-down:
   - **Demo writer**: offline, no key.
   - **Claude** Opus 5.5, Sonnet 5.5, Haiku 5.5 or Fable 5.2: needs your Anthropic API key.
     Calls go from the page to the API through the official Anthropic Rust SDK.
   - **OpenAI-compatible API**: any `/chat/completions` endpoint that allows browser requests.
   - **Local open model**: real steering inside the model (see below).
4. Drag the knob down to write. An empty draft starts with its hook.

| Gesture | What it does |
| --- | --- |
| Drag the knob **down** | Write until the text reaches your finger |
| Drag the knob **up** onto a word | Rewind to there |
| Drag **sideways**, or press and hold | Open the dial |
| Dial ring 1 | A task (`next`, `hook`, `story`, `insight`, `proof`, `cta`; for Reels `beat`, `visual`, `caption`) or a ◇ steering axis |
| Dial ring 2 | The task's options with their probability, or a pole (distance = strength) |
| Beyond the outer arc | Add the option and keep writing |
| Drag across words | Box them: they get extra attention |
| Keys | `↓`/`space` write · `↑` rewind one line · `esc` stop |

The **post check** panel shows the length against the limit (LinkedIn: 3,000 characters;
Reels: spoken time at 2.5 words per second, against 90 seconds). It also shows the text before
"see more" (or the first 3 seconds), and warnings: a long hook, too many hashtags, a long block.

## How it is built

```
reference/            TypeScript reference core: the source of truth
  core.ts             pure functions: platforms, prompts, post checks, attention, dial, demo writer
  core.guard.ts       input checks, run before both the original and the port
  gen-inputs.ts       realistic inputs for the recording (made-up names and numbers)
  rust/post-core      the Rust port, bridged as WebAssembly (wasm-bindgen)
  rust/post-core-napi the same port.rs, bridged for Node (napi), for the held-out check
app/                  the Rust app (Leptos UI + stage + engines), depends on post-core
pkg/                  the built WebAssembly app (committed for GitHub Pages)
```

### The core is ported and checked with rust-anything

The port follows the `rust-anything` workflow: keep the JavaScript original as the source of
truth, record its behavior, port it, and call the port done only when `rust-anything gate`
passes.

| Check | Result |
| --- | --- |
| Recorded cases (generated edge cases + `inputs.jsonl`) | 10,440 |
| `diff`, WebAssembly crate | 10,440 / 10,440 match |
| `diff`, Node crate | 10,440 / 10,440 match |
| Held-out inputs (Node crate, fresh seed) | about 850 fresh + 1,218 changed inputs match |
| Lines of the original the cases ran | 835 of 838 (99%) |
| `gate` (fmt, clippy `-D warnings`, tests, no `unsafe` in the port, size, panics, ...) | passed, both crates |

Float scores in `textAttention` match within 1e-9, not bit for bit. V8 and Rust's libm round
the last bit of `Math.pow` / `Math.log` differently. The recording says so (`--float-tolerance 1e-9`).

Redo the checks:

```sh
cargo install rust-anything wasm-bindgen-cli --version 0.2.130   # wasm-bindgen must match the crate
rustup target add wasm32-unknown-unknown
cd docs/post-steering/reference
node --experimental-strip-types gen-inputs.ts
rust-anything record rust/post-core --inputs inputs.jsonl --float-tolerance 1e-9
rust-anything build rust/post-core && rust-anything diff rust/post-core && rust-anything gate rust/post-core
```

When you change `core.ts`, change `rust/post-core/src/port/api.rs` the same way, copy it into
`post-core-napi`, record again, and gate both crates.

### The app

- **UI**: Leptos 0.8 (client-side). It draws the brief panel, the LLM drop-down and the post check.
- **Stage**: a Rust port of `../vector-steering/app.js`. It draws the text, the attention rail,
  the knob, the dial and the gestures. Every pure step calls the gated core.
- **Engines** (`app/src/engine.rs`):
  - Claude: the official `anthropic` Rust SDK (0.3) on its browser `fetch` transport.
    It uses effort `low`, JSON-schema output for options, axes and scan, and refusal
    fallbacks on Opus 5.5, Sonnet 5.5 and Fable 5.2. If the API rejects the fallbacks
    beta, the app turns it off for the session.
  - OpenAI-compatible: streamed `/chat/completions`. JSON mode for options, axes and scan.
  - Local: `../vector-steering/server/steer_server.py` (see below).
  - Demo: `demoContinue` / `demoPredict` from the core.

Build:

```sh
cd docs/post-steering/app
cargo build --release --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --out-dir ../pkg target/wasm32-unknown-unknown/release/post_steering.wasm
cd .. && python3 -m http.server 8090   # open http://localhost:8090/
```

## Real steering with a local model

Only the local model is steered inside the model. Claude and OpenAI-compatible APIs give no
access to attention or activations, so for them steering goes through the prompt.

```sh
cd docs/vector-steering/server
pip install -r requirements.txt
MODEL=Qwen/Qwen2.5-1.5B python steer_server.py      # port 8000
```

Then pick **Local open model** in the drop-down.

- **Boxes** add a bias to attention on the boxed words in the middle layers.
- **Steering vectors** come from example sentences for each pole (`app/src/poles.rs`, e.g.
  "bold" vs "warm"). The server averages the model's hidden states over each pole's examples.
  It adds the difference to the residual stream at the steering layer.
- The **rail** shows the model's real attention. The **scan** measures how far each new line
  moved along each vector (z-score against the earlier lines).

The app needed three changes in the server:
- Each vector can carry `examples` per pole.
- There are cues for the post tasks, and `blank_stop: false` (posts have blank lines between beats).
- `/generate` runs in a worker thread. Before, a client that stopped reading early left the
  model lock held, and every later request waited forever.

Test run (Qwen2.5-0.5B, CPU): tone set to "bold" at 91%. The next lines included "I will tell you
straight out: It isn't like that." The scan measured **bold, z = 2.05**.

## Limits

- The `.wasm` is about 3 MB, mostly the Anthropic SDK.
- Browser calls to an API need its CORS support. The Anthropic API allows them with the
  direct-browser-access header, which the SDK sets. The key stays in this browser
  (localStorage): use a key with a low spend limit.
- Small local models (0.5B, 1.5B) drift off-topic. Steering is real, but the writing is weak.
