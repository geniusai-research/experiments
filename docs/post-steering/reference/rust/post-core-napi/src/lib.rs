//! JS bindings for `core.ts`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

use napi_derive::napi;

pub mod js;
pub mod port;
pub mod wire;

#[allow(unused_imports)]
use serde_json::Value;

/// mimalloc: faster than the system allocator per call, and batches on all cores do not
/// serialize on it.
#[cfg(feature = "global-allocator")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

pub mod utf16;

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".into())
}

#[allow(dead_code)]
fn run<T>(f: impl FnOnce() -> Result<T, String>) -> napi::Result<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(result) => result.map_err(napi::Error::from_reason),
        Err(payload) => Err(napi::Error::from_reason(format!(
            "Rust panic: {}",
            panic_message(&*payload)
        ))),
    }
}

/// `strengthWord`.
#[napi(js_name = "strengthWord")]
pub fn strength_word(s: f64) -> napi::Result<String> {
    crate::run(move || {
        let out = port::strength_word(s)?;
        Ok(out)
    })
}

/// `clip`.
#[napi(js_name = "clip")]
pub fn clip(t: String, n: f64) -> napi::Result<String> {
    crate::run(move || {
        let out = port::clip(t, n)?;
        Ok(out)
    })
}

/// `wrapText`.
#[napi(js_name = "wrapText")]
pub fn wrap_text(t: String, n: f64) -> napi::Result<Vec<String>> {
    crate::run(move || {
        let out = port::wrap_text(t, n)?;
        Ok(out)
    })
}

/// `platformAxes`.
#[napi(js_name = "platformAxes")]
pub fn platform_axes(platform: String) -> napi::Result<String> {
    crate::run(move || {
        let out = port::platform_axes(platform)?;
        crate::js::to_json(&out)
    })
}

/// `platformTasks`.
#[napi(js_name = "platformTasks")]
pub fn platform_tasks(platform: String) -> napi::Result<Vec<String>> {
    crate::run(move || {
        let out = port::platform_tasks(platform)?;
        Ok(out)
    })
}

/// `taskHint`.
#[napi(js_name = "taskHint")]
pub fn task_hint(task: String) -> napi::Result<String> {
    crate::run(move || {
        let out = port::task_hint(task)?;
        Ok(out)
    })
}

/// `platformName`.
#[napi(js_name = "platformName")]
pub fn platform_name(platform: String) -> napi::Result<String> {
    crate::run(move || {
        let out = port::platform_name(platform)?;
        Ok(out)
    })
}

/// `dialAxes`.
#[napi(js_name = "dialAxes")]
pub fn dial_axes(axes: String) -> napi::Result<String> {
    crate::run(move || {
        let axes = crate::js::from_json(&axes)?;
        let out = port::dial_axes(axes)?;
        crate::js::to_json(&out)
    })
}

/// `tokenize`.
#[napi(js_name = "tokenize")]
pub fn tokenize(text: String) -> napi::Result<String> {
    crate::run(move || {
        let out = port::tokenize(text)?;
        crate::js::to_json(&out)
    })
}

/// `sentenceRanges`.
#[napi(js_name = "sentenceRanges")]
pub fn sentence_ranges(tokens: String) -> napi::Result<String> {
    crate::run(move || {
        let tokens = crate::js::from_json(&tokens)?;
        let out = port::sentence_ranges(tokens)?;
        crate::js::to_json(&out)
    })
}

/// `stem`.
#[napi(js_name = "stem")]
pub fn stem(w: String) -> napi::Result<String> {
    crate::run(move || {
        let out = port::stem(w)?;
        crate::js::to_json(&out)
    })
}

/// `textAttention`.
#[napi(js_name = "textAttention")]
pub fn text_attention(
    tokens: String,
    lines: String,
    boxes: String,
    poles: Vec<String>,
) -> napi::Result<String> {
    crate::run(move || {
        let tokens = crate::js::from_json(&tokens)?;
        let lines = crate::js::from_json(&lines)?;
        let boxes = crate::js::from_json(&boxes)?;
        let out = port::text_attention(tokens, lines, boxes, poles)?;
        crate::js::to_json(&out)
    })
}

/// `modelAttention`.
#[napi(js_name = "modelAttention")]
pub fn model_attention(
    weights: Vec<f64>,
    tokens: String,
    lines: String,
    boxes: String,
) -> napi::Result<String> {
    crate::run(move || {
        let tokens = crate::js::from_json(&tokens)?;
        let lines = crate::js::from_json(&lines)?;
        let boxes = crate::js::from_json(&boxes)?;
        let out = port::model_attention(weights, tokens, lines, boxes)?;
        crate::js::to_json(&out)
    })
}

/// `dimAngle`.
#[napi(js_name = "dimAngle")]
pub fn dim_angle(i: f64, n: f64) -> napi::Result<f64> {
    crate::run(move || {
        let out = port::dim_angle(i, n)?;
        Ok(out)
    })
}

/// `poleAngle`.
#[napi(js_name = "poleAngle")]
pub fn pole_angle(i: f64, n: f64) -> napi::Result<f64> {
    crate::run(move || {
        let out = port::pole_angle(i, n)?;
        Ok(out)
    })
}

/// `pointerAngle`.
#[napi(js_name = "pointerAngle")]
pub fn pointer_angle(dx: f64, dy: f64) -> napi::Result<f64> {
    crate::run(move || {
        let out = port::pointer_angle(dx, dy)?;
        Ok(out)
    })
}

/// `dialPick`.
#[napi(js_name = "dialPick")]
pub fn dial_pick(a: f64, n: f64, ring: String) -> napi::Result<f64> {
    crate::run(move || {
        let out = port::dial_pick(a, n, ring)?;
        Ok(out)
    })
}

/// `postStats`.
#[napi(js_name = "postStats")]
pub fn post_stats(platform: String, text: String) -> napi::Result<String> {
    crate::run(move || {
        let out = port::post_stats(platform, text)?;
        crate::js::to_json(&out)
    })
}

/// `systemPrompt`.
#[napi(js_name = "systemPrompt")]
pub fn system_prompt(platform: String, kind: String) -> napi::Result<String> {
    crate::run(move || {
        let out = port::system_prompt(platform, kind)?;
        Ok(out)
    })
}

/// `continuePrompt`.
#[napi(js_name = "continuePrompt")]
pub fn continue_prompt(
    platform: String,
    context: String,
    draft: String,
    words: f64,
    boxes: Vec<String>,
    vectors: String,
) -> napi::Result<String> {
    crate::run(move || {
        let vectors = crate::js::from_json(&vectors)?;
        let out = port::continue_prompt(platform, context, draft, words, boxes, vectors)?;
        Ok(out)
    })
}

/// `predictPrompt`.
#[napi(js_name = "predictPrompt")]
pub fn predict_prompt(
    platform: String,
    context: String,
    draft: String,
    task: String,
    boxes: Vec<String>,
    vectors: String,
) -> napi::Result<String> {
    crate::run(move || {
        let vectors = crate::js::from_json(&vectors)?;
        let out = port::predict_prompt(platform, context, draft, task, boxes, vectors)?;
        Ok(out)
    })
}

/// `axesPrompt`.
#[napi(js_name = "axesPrompt")]
pub fn axes_prompt(platform: String, context: String, draft: String) -> napi::Result<String> {
    crate::run(move || {
        let out = port::axes_prompt(platform, context, draft)?;
        Ok(out)
    })
}

/// `scanPrompt`.
#[napi(js_name = "scanPrompt")]
pub fn scan_prompt(lines: Vec<String>, vectors: String) -> napi::Result<String> {
    crate::run(move || {
        let vectors = crate::js::from_json(&vectors)?;
        let out = port::scan_prompt(lines, vectors)?;
        Ok(out)
    })
}

/// `openingPrompt`.
#[napi(js_name = "openingPrompt")]
pub fn opening_prompt(platform: String, context: String) -> napi::Result<String> {
    crate::run(move || {
        let out = port::opening_prompt(platform, context)?;
        Ok(out)
    })
}

/// `normalizePredictions`.
#[napi(js_name = "normalizePredictions")]
pub fn normalize_predictions(preds: String, max: f64) -> napi::Result<String> {
    crate::run(move || {
        let preds = crate::js::from_json(&preds)?;
        let out = port::normalize_predictions(preds, max)?;
        crate::js::to_json(&out)
    })
}

/// `normalizeAxes`.
#[napi(js_name = "normalizeAxes")]
pub fn normalize_axes(axes: String, platform: String) -> napi::Result<String> {
    crate::run(move || {
        let axes = crate::js::from_json(&axes)?;
        let out = port::normalize_axes(axes, platform)?;
        crate::js::to_json(&out)
    })
}

/// `sseSplit`.
#[napi(js_name = "sseSplit")]
pub fn sse_split(buffer: String) -> napi::Result<String> {
    crate::run(move || {
        let out = port::sse_split(buffer)?;
        crate::js::to_json(&out)
    })
}

/// `guessSubject`.
#[napi(js_name = "guessSubject")]
pub fn guess_subject(text: String, fallback: String) -> napi::Result<String> {
    crate::run(move || {
        let out = port::guess_subject(text, fallback)?;
        Ok(out)
    })
}

/// `guessTopic`.
#[napi(js_name = "guessTopic")]
pub fn guess_topic(text: String, fallback: String) -> napi::Result<String> {
    crate::run(move || {
        let out = port::guess_topic(text, fallback)?;
        Ok(out)
    })
}

/// `demoContinue`.
#[napi(js_name = "demoContinue")]
pub fn demo_continue(
    platform: String,
    context: String,
    draft: String,
    words: f64,
    vectors: String,
    boxes: Vec<String>,
    recent: Vec<f64>,
    seed: f64,
) -> napi::Result<String> {
    crate::run(move || {
        let vectors = crate::js::from_json(&vectors)?;
        let out = port::demo_continue(
            platform, context, draft, words, vectors, boxes, recent, seed,
        )?;
        crate::js::to_json(&out)
    })
}

/// `demoPredict`.
#[napi(js_name = "demoPredict")]
pub fn demo_predict(
    platform: String,
    context: String,
    draft: String,
    task: String,
    boxes: Vec<String>,
    seed: f64,
) -> napi::Result<String> {
    crate::run(move || {
        let out = port::demo_predict(platform, context, draft, task, boxes, seed)?;
        crate::js::to_json(&out)
    })
}

/// `demoOpening`.
#[napi(js_name = "demoOpening")]
pub fn demo_opening(platform: String, context: String, seed: f64) -> napi::Result<String> {
    crate::run(move || {
        let out = port::demo_opening(platform, context, seed)?;
        Ok(out)
    })
}

// ---- the binary wire ------------------------------------------------------------------------

type WireBuffers = (
    napi::bindgen_prelude::Uint8Array,
    napi::bindgen_prelude::Uint8Array,
    napi::bindgen_prelude::Uint32Array,
);

thread_local! {
    static WIRE: std::cell::RefCell<Option<WireBuffers>> = const { std::cell::RefCell::new(None) };
    static PENDING: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
    static SCRATCH: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Registers the argument, result and argument-length buffers `index.cjs` uses.
#[napi(js_name = "rustAnythingWireInit")]
pub fn rust_anything_wire_init(
    input: napi::bindgen_prelude::Uint8Array,
    output: napi::bindgen_prelude::Uint8Array,
    mut len: napi::bindgen_prelude::Uint32Array,
) {
    WIRE.with(|w| {
        let mut w = w.borrow_mut();
        if let Some((_, _, old)) = w.as_mut() {
            // SAFETY: the call is synchronous; JS does not touch `wLen` until it returns.
            let old = unsafe { old.as_mut() };
            if let Some(owner) = old.get_mut(1) {
                *owner = 0;
            }
        }
        // SAFETY: the call is synchronous; JS does not touch `wLen` until it returns.
        if let Some(owner) = unsafe { len.as_mut() }.get_mut(1) {
            *owner = 1;
        }
        *w = Some((input, output, len));
    });
}

/// Copies a result that did not fit into the (now larger) result buffer.
#[napi(js_name = "rustAnythingWireFlush")]
pub fn rust_anything_wire_flush() -> f64 {
    let bytes = PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()));
    WIRE.with(|w| {
        let mut w = w.borrow_mut();
        let Some((_, output, _)) = w.as_mut() else {
            return -1.0;
        };
        // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
        let out = unsafe { output.as_mut() };
        let n = bytes.len().min(out.len());
        out[..n].copy_from_slice(&bytes[..n]);
        n as f64
    })
}

/// Reads the argument bytes (`wLen[0]` of them), runs `f`, and writes its result; a negative
/// return is the size of a result that did not fit, kept for `rustAnythingWireFlush`.
fn wire_io(
    f: impl FnOnce(&mut wire::Reader, &mut wire::Writer) -> Result<(), String>,
) -> napi::Result<f64> {
    WIRE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some((input, output, len)) = guard.as_mut() else {
            return Err(napi::Error::from_reason(
                "rust-anything: the wire buffers are not registered",
            ));
        };
        let len = (len.first().copied().unwrap_or(0) as usize).min(input.len());
        let mut w = wire::Writer(SCRATCH.with(|s| std::mem::take(&mut *s.borrow_mut())));
        w.0.clear();
        let result = run(|| f(&mut wire::Reader::new(&input[..len]), &mut w));
        let keep = |w: wire::Writer| SCRATCH.with(|s| *s.borrow_mut() = w.0);
        match result {
            // A result of another shape than the TS type: JS runs the call through JSON.
            Err(e) if e.reason.starts_with(wire::MISMATCH) => {
                keep(w);
                return Ok(f64::NAN);
            }
            Err(e) => {
                keep(w);
                let mut m = wire::Writer::default();
                m.string16(&e.reason);
                // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
                let out = unsafe { output.as_mut() };
                if m.0.len() > out.len() {
                    return Err(e);
                }
                out[..m.0.len()].copy_from_slice(&m.0);
                return Ok(f64::INFINITY);
            }
            Ok(()) => {}
        }
        // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
        let out = unsafe { output.as_mut() };
        let n = w.0.len();
        if n > out.len() {
            PENDING.with(|p| *p.borrow_mut() = w.0);
            return Ok(-(n as f64));
        }
        out[..n].copy_from_slice(&w.0);
        keep(w);
        Ok(n as f64)
    })
}

/// `strengthWord` over the binary wire.
#[napi(js_name = "strengthWordWire")]
pub fn strength_word_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let s: f64 = r.f64()?;
        let out = &port::strength_word(s)?;
        w.string16(out);
        Ok(())
    })
}

/// `clip` over the binary wire.
#[napi(js_name = "clipWire")]
pub fn clip_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let t: String = r.string16()?;
        let n: f64 = r.f64()?;
        let out = &port::clip(t, n)?;
        w.string16(out);
        Ok(())
    })
}

/// `wrapText` over the binary wire.
#[napi(js_name = "wrapTextWire")]
pub fn wrap_text_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let t: String = r.string16()?;
        let n: f64 = r.f64()?;
        let out = &port::wrap_text(t, n)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            w.string16(x0);
        }
        Ok(())
    })
}

static S_PLATFORM_AXES_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("name", wire::Schema::Str16),
    ("poles", wire::Schema::List(&wire::Schema::Str16)),
]));

/// `platformAxes` over the binary wire.
#[napi(js_name = "platformAxesWire")]
pub fn platform_axes_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let platform: String = r.string16()?;
        let out = &port::platform_axes(platform)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_PLATFORM_AXES_OUT.inner())?;
        }
        Ok(())
    })
}

/// `platformTasks` over the binary wire.
#[napi(js_name = "platformTasksWire")]
pub fn platform_tasks_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let platform: String = r.string16()?;
        let out = &port::platform_tasks(platform)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            w.string16(x0);
        }
        Ok(())
    })
}

/// `taskHint` over the binary wire.
#[napi(js_name = "taskHintWire")]
pub fn task_hint_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let task: String = r.string16()?;
        let out = &port::task_hint(task)?;
        w.string16(out);
        Ok(())
    })
}

/// `platformName` over the binary wire.
#[napi(js_name = "platformNameWire")]
pub fn platform_name_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let platform: String = r.string16()?;
        let out = &port::platform_name(platform)?;
        w.string16(out);
        Ok(())
    })
}

static S_DIAL_AXES_0: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("name", wire::Schema::Str16),
    ("poles", wire::Schema::List(&wire::Schema::Str16)),
]));
static S_DIAL_AXES_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("name", wire::Schema::Str16),
    ("poles", wire::Schema::List(&wire::Schema::Str16)),
]));

/// `dialAxes` over the binary wire.
#[napi(js_name = "dialAxesWire")]
pub fn dial_axes_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let axes: Vec<serde_json::Value> =
            r.list(|r| wire::read_value(r, S_DIAL_AXES_0.inner()))?;
        let out = &port::dial_axes(axes)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_DIAL_AXES_OUT.inner())?;
        }
        Ok(())
    })
}

static S_TOKENIZE_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("w", wire::Schema::Str16),
    ("sp", wire::Schema::Str16),
]));

/// `tokenize` over the binary wire.
#[napi(js_name = "tokenizeWire")]
pub fn tokenize_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let text: String = r.string16()?;
        let out = &port::tokenize(text)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_TOKENIZE_OUT.inner())?;
        }
        Ok(())
    })
}

static S_SENTENCE_RANGES_0: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("w", wire::Schema::Str16),
    ("sp", wire::Schema::Str16),
]));
static S_SENTENCE_RANGES_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("a", wire::Schema::Num),
    ("b", wire::Schema::Num),
]));

/// `sentenceRanges` over the binary wire.
#[napi(js_name = "sentenceRangesWire")]
pub fn sentence_ranges_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let tokens: Vec<serde_json::Value> =
            r.list(|r| wire::read_value(r, S_SENTENCE_RANGES_0.inner()))?;
        let out = &port::sentence_ranges(tokens)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_SENTENCE_RANGES_OUT.inner())?;
        }
        Ok(())
    })
}

static S_STEM_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Str16);

/// `stem` over the binary wire.
#[napi(js_name = "stemWire")]
pub fn stem_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let w_: String = r.string16()?;
        let out = &port::stem(w_)?;
        wire::write_value(w, out, &S_STEM_OUT)?;
        Ok(())
    })
}

static S_TEXT_ATTENTION_0: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("w", wire::Schema::Str16),
    ("sp", wire::Schema::Str16),
]));
static S_TEXT_ATTENTION_1: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("a", wire::Schema::Num),
    ("b", wire::Schema::Num),
]));
static S_TEXT_ATTENTION_2: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("a", wire::Schema::Num),
    ("b", wire::Schema::Num),
]));
static S_TEXT_ATTENTION_OUT: wire::Schema = wire::Schema::Obj(&[
    ("lineScore", wire::Schema::List(&wire::Schema::Num)),
    ("pins", wire::Schema::List(&wire::Schema::Num)),
]);

/// `textAttention` over the binary wire.
#[napi(js_name = "textAttentionWire")]
pub fn text_attention_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let tokens: Vec<serde_json::Value> =
            r.list(|r| wire::read_value(r, S_TEXT_ATTENTION_0.inner()))?;
        let lines: Vec<serde_json::Value> =
            r.list(|r| wire::read_value(r, S_TEXT_ATTENTION_1.inner()))?;
        let boxes: Vec<serde_json::Value> =
            r.list(|r| wire::read_value(r, S_TEXT_ATTENTION_2.inner()))?;
        let poles: Vec<String> = r.list(|r| r.string16())?;
        let out = &port::text_attention(tokens, lines, boxes, poles)?;
        wire::write_value(w, out, &S_TEXT_ATTENTION_OUT)?;
        Ok(())
    })
}

static S_MODEL_ATTENTION_1: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("w", wire::Schema::Str16),
    ("sp", wire::Schema::Str16),
]));
static S_MODEL_ATTENTION_2: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("a", wire::Schema::Num),
    ("b", wire::Schema::Num),
]));
static S_MODEL_ATTENTION_3: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("a", wire::Schema::Num),
    ("b", wire::Schema::Num),
]));
static S_MODEL_ATTENTION_OUT: wire::Schema = wire::Schema::Obj(&[
    ("lineScore", wire::Schema::List(&wire::Schema::Num)),
    ("pins", wire::Schema::List(&wire::Schema::Num)),
]);

/// `modelAttention` over the binary wire.
#[napi(js_name = "modelAttentionWire")]
pub fn model_attention_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let weights: Vec<f64> = r.list(|r| r.f64())?;
        let tokens: Vec<serde_json::Value> =
            r.list(|r| wire::read_value(r, S_MODEL_ATTENTION_1.inner()))?;
        let lines: Vec<serde_json::Value> =
            r.list(|r| wire::read_value(r, S_MODEL_ATTENTION_2.inner()))?;
        let boxes: Vec<serde_json::Value> =
            r.list(|r| wire::read_value(r, S_MODEL_ATTENTION_3.inner()))?;
        let out = &port::model_attention(weights, tokens, lines, boxes)?;
        wire::write_value(w, out, &S_MODEL_ATTENTION_OUT)?;
        Ok(())
    })
}

/// `dimAngle` over the binary wire.
#[napi(js_name = "dimAngleWire")]
pub fn dim_angle_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let i: f64 = r.f64()?;
        let n: f64 = r.f64()?;
        let out = &port::dim_angle(i, n)?;
        w.f64(*out);
        Ok(())
    })
}

/// `poleAngle` over the binary wire.
#[napi(js_name = "poleAngleWire")]
pub fn pole_angle_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let i: f64 = r.f64()?;
        let n: f64 = r.f64()?;
        let out = &port::pole_angle(i, n)?;
        w.f64(*out);
        Ok(())
    })
}

/// `pointerAngle` over the binary wire.
#[napi(js_name = "pointerAngleWire")]
pub fn pointer_angle_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let dx: f64 = r.f64()?;
        let dy: f64 = r.f64()?;
        let out = &port::pointer_angle(dx, dy)?;
        w.f64(*out);
        Ok(())
    })
}

/// `dialPick` over the binary wire.
#[napi(js_name = "dialPickWire")]
pub fn dial_pick_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let a: f64 = r.f64()?;
        let n: f64 = r.f64()?;
        let ring: String = r.string16()?;
        let out = &port::dial_pick(a, n, ring)?;
        w.f64(*out);
        Ok(())
    })
}

static S_POST_STATS_OUT: wire::Schema = wire::Schema::Obj(&[
    ("chars", wire::Schema::Num),
    ("words", wire::Schema::Num),
    ("lines", wire::Schema::Num),
    ("seconds", wire::Schema::Num),
    ("hashtags", wire::Schema::Num),
    ("hook", wire::Schema::Str16),
    ("limit", wire::Schema::Num),
    ("over", wire::Schema::Bool),
    ("warnings", wire::Schema::List(&wire::Schema::Str16)),
]);

/// `postStats` over the binary wire.
#[napi(js_name = "postStatsWire")]
pub fn post_stats_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let platform: String = r.string16()?;
        let text: String = r.string16()?;
        let out = &port::post_stats(platform, text)?;
        wire::write_value(w, out, &S_POST_STATS_OUT)?;
        Ok(())
    })
}

/// `systemPrompt` over the binary wire.
#[napi(js_name = "systemPromptWire")]
pub fn system_prompt_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let platform: String = r.string16()?;
        let kind: String = r.string16()?;
        let out = &port::system_prompt(platform, kind)?;
        w.string16(out);
        Ok(())
    })
}

static S_CONTINUE_PROMPT_5: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("dim", wire::Schema::Str16),
    ("pole", wire::Schema::Str16),
    ("strength", wire::Schema::Num),
]));

/// `continuePrompt` over the binary wire.
#[napi(js_name = "continuePromptWire")]
pub fn continue_prompt_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let platform: String = r.string16()?;
        let context: String = r.string16()?;
        let draft: String = r.string16()?;
        let words: f64 = r.f64()?;
        let boxes: Vec<String> = r.list(|r| r.string16())?;
        let vectors: Vec<serde_json::Value> =
            r.list(|r| wire::read_value(r, S_CONTINUE_PROMPT_5.inner()))?;
        let out = &port::continue_prompt(platform, context, draft, words, boxes, vectors)?;
        w.string16(out);
        Ok(())
    })
}

static S_PREDICT_PROMPT_5: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("dim", wire::Schema::Str16),
    ("pole", wire::Schema::Str16),
    ("strength", wire::Schema::Num),
]));

/// `predictPrompt` over the binary wire.
#[napi(js_name = "predictPromptWire")]
pub fn predict_prompt_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let platform: String = r.string16()?;
        let context: String = r.string16()?;
        let draft: String = r.string16()?;
        let task: String = r.string16()?;
        let boxes: Vec<String> = r.list(|r| r.string16())?;
        let vectors: Vec<serde_json::Value> =
            r.list(|r| wire::read_value(r, S_PREDICT_PROMPT_5.inner()))?;
        let out = &port::predict_prompt(platform, context, draft, task, boxes, vectors)?;
        w.string16(out);
        Ok(())
    })
}

/// `axesPrompt` over the binary wire.
#[napi(js_name = "axesPromptWire")]
pub fn axes_prompt_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let platform: String = r.string16()?;
        let context: String = r.string16()?;
        let draft: String = r.string16()?;
        let out = &port::axes_prompt(platform, context, draft)?;
        w.string16(out);
        Ok(())
    })
}

static S_SCAN_PROMPT_1: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("dim", wire::Schema::Str16),
    ("pole", wire::Schema::Str16),
    ("strength", wire::Schema::Num),
]));

/// `scanPrompt` over the binary wire.
#[napi(js_name = "scanPromptWire")]
pub fn scan_prompt_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let lines: Vec<String> = r.list(|r| r.string16())?;
        let vectors: Vec<serde_json::Value> =
            r.list(|r| wire::read_value(r, S_SCAN_PROMPT_1.inner()))?;
        let out = &port::scan_prompt(lines, vectors)?;
        w.string16(out);
        Ok(())
    })
}

/// `openingPrompt` over the binary wire.
#[napi(js_name = "openingPromptWire")]
pub fn opening_prompt_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let platform: String = r.string16()?;
        let context: String = r.string16()?;
        let out = &port::opening_prompt(platform, context)?;
        w.string16(out);
        Ok(())
    })
}

static S_NORMALIZE_PREDICTIONS_0: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("text", wire::Schema::Str16),
    ("p", wire::Schema::Num),
]));
static S_NORMALIZE_PREDICTIONS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("text", wire::Schema::Str16),
    ("p", wire::Schema::Num),
]));

/// `normalizePredictions` over the binary wire.
#[napi(js_name = "normalizePredictionsWire")]
pub fn normalize_predictions_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let preds: Vec<serde_json::Value> =
            r.list(|r| wire::read_value(r, S_NORMALIZE_PREDICTIONS_0.inner()))?;
        let max: f64 = r.f64()?;
        let out = &port::normalize_predictions(preds, max)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_NORMALIZE_PREDICTIONS_OUT.inner())?;
        }
        Ok(())
    })
}

static S_NORMALIZE_AXES_0: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("name", wire::Schema::Str16),
    ("poles", wire::Schema::List(&wire::Schema::Str16)),
]));
static S_NORMALIZE_AXES_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("name", wire::Schema::Str16),
    ("poles", wire::Schema::List(&wire::Schema::Str16)),
]));

/// `normalizeAxes` over the binary wire.
#[napi(js_name = "normalizeAxesWire")]
pub fn normalize_axes_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let axes: Vec<serde_json::Value> =
            r.list(|r| wire::read_value(r, S_NORMALIZE_AXES_0.inner()))?;
        let platform: String = r.string16()?;
        let out = &port::normalize_axes(axes, platform)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_NORMALIZE_AXES_OUT.inner())?;
        }
        Ok(())
    })
}

static S_SSE_SPLIT_OUT: wire::Schema = wire::Schema::Obj(&[
    ("events", wire::Schema::List(&wire::Schema::Str16)),
    ("rest", wire::Schema::Str16),
]);

/// `sseSplit` over the binary wire.
#[napi(js_name = "sseSplitWire")]
pub fn sse_split_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let buffer: String = r.string16()?;
        let out = &port::sse_split(buffer)?;
        wire::write_value(w, out, &S_SSE_SPLIT_OUT)?;
        Ok(())
    })
}

/// `guessSubject` over the binary wire.
#[napi(js_name = "guessSubjectWire")]
pub fn guess_subject_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let text: String = r.string16()?;
        let fallback: String = r.string16()?;
        let out = &port::guess_subject(text, fallback)?;
        w.string16(out);
        Ok(())
    })
}

/// `guessTopic` over the binary wire.
#[napi(js_name = "guessTopicWire")]
pub fn guess_topic_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let text: String = r.string16()?;
        let fallback: String = r.string16()?;
        let out = &port::guess_topic(text, fallback)?;
        w.string16(out);
        Ok(())
    })
}

static S_DEMO_CONTINUE_4: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("dim", wire::Schema::Str16),
    ("pole", wire::Schema::Str16),
    ("strength", wire::Schema::Num),
]));
static S_DEMO_CONTINUE_OUT: wire::Schema = wire::Schema::Obj(&[
    ("text", wire::Schema::Str16),
    (
        "realized",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("vec", wire::Schema::Num),
            ("sentence", wire::Schema::Num),
        ])),
    ),
    ("recent", wire::Schema::List(&wire::Schema::Num)),
]);

/// `demoContinue` over the binary wire.
#[napi(js_name = "demoContinueWire")]
pub fn demo_continue_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let platform: String = r.string16()?;
        let context: String = r.string16()?;
        let draft: String = r.string16()?;
        let words: f64 = r.f64()?;
        let vectors: Vec<serde_json::Value> =
            r.list(|r| wire::read_value(r, S_DEMO_CONTINUE_4.inner()))?;
        let boxes: Vec<String> = r.list(|r| r.string16())?;
        let recent: Vec<f64> = r.list(|r| r.f64())?;
        let seed: f64 = r.f64()?;
        let out = &port::demo_continue(
            platform, context, draft, words, vectors, boxes, recent, seed,
        )?;
        wire::write_value(w, out, &S_DEMO_CONTINUE_OUT)?;
        Ok(())
    })
}

static S_DEMO_PREDICT_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("text", wire::Schema::Str16),
    ("p", wire::Schema::Num),
]));

/// `demoPredict` over the binary wire.
#[napi(js_name = "demoPredictWire")]
pub fn demo_predict_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let platform: String = r.string16()?;
        let context: String = r.string16()?;
        let draft: String = r.string16()?;
        let task: String = r.string16()?;
        let boxes: Vec<String> = r.list(|r| r.string16())?;
        let seed: f64 = r.f64()?;
        let out = &port::demo_predict(platform, context, draft, task, boxes, seed)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_DEMO_PREDICT_OUT.inner())?;
        }
        Ok(())
    })
}

/// `demoOpening` over the binary wire.
#[napi(js_name = "demoOpeningWire")]
pub fn demo_opening_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let platform: String = r.string16()?;
        let context: String = r.string16()?;
        let seed: f64 = r.f64()?;
        let out = &port::demo_opening(platform, context, seed)?;
        w.string16(out);
        Ok(())
    })
}
