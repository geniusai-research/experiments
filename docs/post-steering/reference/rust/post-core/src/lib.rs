//! JS bindings for `core.ts`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

use wasm_bindgen::prelude::*;

pub mod js;
pub mod port;
pub mod wire;

#[allow(unused_imports)]
use serde_json::Value;
pub mod utf16;

/// `strengthWord`.
fn strength_word_inner(s: f64) -> Result<String, String> {
    let out = port::strength_word(s)?;
    Ok(out)
}

#[wasm_bindgen(js_name = "strengthWord")]
pub fn strength_word(s: f64) -> Result<String, JsError> {
    crate::strength_word_inner(s).map_err(|e| JsError::new(&e))
}

/// `clip`.
fn clip_inner(t: String, n: f64) -> Result<String, String> {
    let out = port::clip(t, n)?;
    Ok(out)
}

#[wasm_bindgen(js_name = "clip")]
pub fn clip(t: String, n: f64) -> Result<String, JsError> {
    crate::clip_inner(t, n).map_err(|e| JsError::new(&e))
}

/// `wrapText`.
fn wrap_text_inner(t: String, n: f64) -> Result<Vec<String>, String> {
    let out = port::wrap_text(t, n)?;
    Ok(out)
}

#[wasm_bindgen(js_name = "wrapText")]
pub fn wrap_text(t: String, n: f64) -> Result<Vec<String>, JsError> {
    crate::wrap_text_inner(t, n).map_err(|e| JsError::new(&e))
}

/// `platformAxes`.
fn platform_axes_inner(platform: String) -> Result<String, String> {
    let out = port::platform_axes(platform)?;
    crate::js::to_json(&out)
}

#[wasm_bindgen(js_name = "platformAxes")]
pub fn platform_axes(platform: String) -> Result<String, JsError> {
    crate::platform_axes_inner(platform).map_err(|e| JsError::new(&e))
}

/// `platformTasks`.
fn platform_tasks_inner(platform: String) -> Result<Vec<String>, String> {
    let out = port::platform_tasks(platform)?;
    Ok(out)
}

#[wasm_bindgen(js_name = "platformTasks")]
pub fn platform_tasks(platform: String) -> Result<Vec<String>, JsError> {
    crate::platform_tasks_inner(platform).map_err(|e| JsError::new(&e))
}

/// `taskHint`.
fn task_hint_inner(task: String) -> Result<String, String> {
    let out = port::task_hint(task)?;
    Ok(out)
}

#[wasm_bindgen(js_name = "taskHint")]
pub fn task_hint(task: String) -> Result<String, JsError> {
    crate::task_hint_inner(task).map_err(|e| JsError::new(&e))
}

/// `platformName`.
fn platform_name_inner(platform: String) -> Result<String, String> {
    let out = port::platform_name(platform)?;
    Ok(out)
}

#[wasm_bindgen(js_name = "platformName")]
pub fn platform_name(platform: String) -> Result<String, JsError> {
    crate::platform_name_inner(platform).map_err(|e| JsError::new(&e))
}

/// `dialAxes`.
fn dial_axes_inner(axes: String) -> Result<String, String> {
    let axes = crate::js::from_json(&axes)?;
    let out = port::dial_axes(axes)?;
    crate::js::to_json(&out)
}

#[wasm_bindgen(js_name = "dialAxes")]
pub fn dial_axes(axes: String) -> Result<String, JsError> {
    crate::dial_axes_inner(axes).map_err(|e| JsError::new(&e))
}

/// `tokenize`.
fn tokenize_inner(text: String) -> Result<String, String> {
    let out = port::tokenize(text)?;
    crate::js::to_json(&out)
}

#[wasm_bindgen(js_name = "tokenize")]
pub fn tokenize(text: String) -> Result<String, JsError> {
    crate::tokenize_inner(text).map_err(|e| JsError::new(&e))
}

/// `sentenceRanges`.
fn sentence_ranges_inner(tokens: String) -> Result<String, String> {
    let tokens = crate::js::from_json(&tokens)?;
    let out = port::sentence_ranges(tokens)?;
    crate::js::to_json(&out)
}

#[wasm_bindgen(js_name = "sentenceRanges")]
pub fn sentence_ranges(tokens: String) -> Result<String, JsError> {
    crate::sentence_ranges_inner(tokens).map_err(|e| JsError::new(&e))
}

/// `stem`.
fn stem_inner(w: String) -> Result<String, String> {
    let out = port::stem(w)?;
    crate::js::to_json(&out)
}

#[wasm_bindgen(js_name = "stem")]
pub fn stem(w: String) -> Result<String, JsError> {
    crate::stem_inner(w).map_err(|e| JsError::new(&e))
}

/// `textAttention`.
fn text_attention_inner(
    tokens: String,
    lines: String,
    boxes: String,
    poles: Vec<String>,
) -> Result<String, String> {
    let tokens = crate::js::from_json(&tokens)?;
    let lines = crate::js::from_json(&lines)?;
    let boxes = crate::js::from_json(&boxes)?;
    let out = port::text_attention(tokens, lines, boxes, poles)?;
    crate::js::to_json(&out)
}

#[wasm_bindgen(js_name = "textAttention")]
pub fn text_attention(
    tokens: String,
    lines: String,
    boxes: String,
    poles: Vec<String>,
) -> Result<String, JsError> {
    crate::text_attention_inner(tokens, lines, boxes, poles).map_err(|e| JsError::new(&e))
}

/// `modelAttention`.
fn model_attention_inner(
    weights: Vec<f64>,
    tokens: String,
    lines: String,
    boxes: String,
) -> Result<String, String> {
    let tokens = crate::js::from_json(&tokens)?;
    let lines = crate::js::from_json(&lines)?;
    let boxes = crate::js::from_json(&boxes)?;
    let out = port::model_attention(weights, tokens, lines, boxes)?;
    crate::js::to_json(&out)
}

#[wasm_bindgen(js_name = "modelAttention")]
pub fn model_attention(
    weights: Vec<f64>,
    tokens: String,
    lines: String,
    boxes: String,
) -> Result<String, JsError> {
    crate::model_attention_inner(weights, tokens, lines, boxes).map_err(|e| JsError::new(&e))
}

/// `dimAngle`.
fn dim_angle_inner(i: f64, n: f64) -> Result<f64, String> {
    let out = port::dim_angle(i, n)?;
    Ok(out)
}

#[wasm_bindgen(js_name = "dimAngle")]
pub fn dim_angle(i: f64, n: f64) -> Result<f64, JsError> {
    crate::dim_angle_inner(i, n).map_err(|e| JsError::new(&e))
}

/// `poleAngle`.
fn pole_angle_inner(i: f64, n: f64) -> Result<f64, String> {
    let out = port::pole_angle(i, n)?;
    Ok(out)
}

#[wasm_bindgen(js_name = "poleAngle")]
pub fn pole_angle(i: f64, n: f64) -> Result<f64, JsError> {
    crate::pole_angle_inner(i, n).map_err(|e| JsError::new(&e))
}

/// `pointerAngle`.
fn pointer_angle_inner(dx: f64, dy: f64) -> Result<f64, String> {
    let out = port::pointer_angle(dx, dy)?;
    Ok(out)
}

#[wasm_bindgen(js_name = "pointerAngle")]
pub fn pointer_angle(dx: f64, dy: f64) -> Result<f64, JsError> {
    crate::pointer_angle_inner(dx, dy).map_err(|e| JsError::new(&e))
}

/// `dialPick`.
fn dial_pick_inner(a: f64, n: f64, ring: String) -> Result<f64, String> {
    let out = port::dial_pick(a, n, ring)?;
    Ok(out)
}

#[wasm_bindgen(js_name = "dialPick")]
pub fn dial_pick(a: f64, n: f64, ring: String) -> Result<f64, JsError> {
    crate::dial_pick_inner(a, n, ring).map_err(|e| JsError::new(&e))
}

/// `postStats`.
fn post_stats_inner(platform: String, text: String) -> Result<String, String> {
    let out = port::post_stats(platform, text)?;
    crate::js::to_json(&out)
}

#[wasm_bindgen(js_name = "postStats")]
pub fn post_stats(platform: String, text: String) -> Result<String, JsError> {
    crate::post_stats_inner(platform, text).map_err(|e| JsError::new(&e))
}

/// `systemPrompt`.
fn system_prompt_inner(platform: String, kind: String) -> Result<String, String> {
    let out = port::system_prompt(platform, kind)?;
    Ok(out)
}

#[wasm_bindgen(js_name = "systemPrompt")]
pub fn system_prompt(platform: String, kind: String) -> Result<String, JsError> {
    crate::system_prompt_inner(platform, kind).map_err(|e| JsError::new(&e))
}

/// `continuePrompt`.
fn continue_prompt_inner(
    platform: String,
    context: String,
    draft: String,
    words: f64,
    boxes: Vec<String>,
    vectors: String,
) -> Result<String, String> {
    let vectors = crate::js::from_json(&vectors)?;
    let out = port::continue_prompt(platform, context, draft, words, boxes, vectors)?;
    Ok(out)
}

#[wasm_bindgen(js_name = "continuePrompt")]
pub fn continue_prompt(
    platform: String,
    context: String,
    draft: String,
    words: f64,
    boxes: Vec<String>,
    vectors: String,
) -> Result<String, JsError> {
    crate::continue_prompt_inner(platform, context, draft, words, boxes, vectors)
        .map_err(|e| JsError::new(&e))
}

/// `predictPrompt`.
fn predict_prompt_inner(
    platform: String,
    context: String,
    draft: String,
    task: String,
    boxes: Vec<String>,
    vectors: String,
) -> Result<String, String> {
    let vectors = crate::js::from_json(&vectors)?;
    let out = port::predict_prompt(platform, context, draft, task, boxes, vectors)?;
    Ok(out)
}

#[wasm_bindgen(js_name = "predictPrompt")]
pub fn predict_prompt(
    platform: String,
    context: String,
    draft: String,
    task: String,
    boxes: Vec<String>,
    vectors: String,
) -> Result<String, JsError> {
    crate::predict_prompt_inner(platform, context, draft, task, boxes, vectors)
        .map_err(|e| JsError::new(&e))
}

/// `axesPrompt`.
fn axes_prompt_inner(platform: String, context: String, draft: String) -> Result<String, String> {
    let out = port::axes_prompt(platform, context, draft)?;
    Ok(out)
}

#[wasm_bindgen(js_name = "axesPrompt")]
pub fn axes_prompt(platform: String, context: String, draft: String) -> Result<String, JsError> {
    crate::axes_prompt_inner(platform, context, draft).map_err(|e| JsError::new(&e))
}

/// `scanPrompt`.
fn scan_prompt_inner(lines: Vec<String>, vectors: String) -> Result<String, String> {
    let vectors = crate::js::from_json(&vectors)?;
    let out = port::scan_prompt(lines, vectors)?;
    Ok(out)
}

#[wasm_bindgen(js_name = "scanPrompt")]
pub fn scan_prompt(lines: Vec<String>, vectors: String) -> Result<String, JsError> {
    crate::scan_prompt_inner(lines, vectors).map_err(|e| JsError::new(&e))
}

/// `openingPrompt`.
fn opening_prompt_inner(platform: String, context: String) -> Result<String, String> {
    let out = port::opening_prompt(platform, context)?;
    Ok(out)
}

#[wasm_bindgen(js_name = "openingPrompt")]
pub fn opening_prompt(platform: String, context: String) -> Result<String, JsError> {
    crate::opening_prompt_inner(platform, context).map_err(|e| JsError::new(&e))
}

/// `normalizePredictions`.
fn normalize_predictions_inner(preds: String, max: f64) -> Result<String, String> {
    let preds = crate::js::from_json(&preds)?;
    let out = port::normalize_predictions(preds, max)?;
    crate::js::to_json(&out)
}

#[wasm_bindgen(js_name = "normalizePredictions")]
pub fn normalize_predictions(preds: String, max: f64) -> Result<String, JsError> {
    crate::normalize_predictions_inner(preds, max).map_err(|e| JsError::new(&e))
}

/// `normalizeAxes`.
fn normalize_axes_inner(axes: String, platform: String) -> Result<String, String> {
    let axes = crate::js::from_json(&axes)?;
    let out = port::normalize_axes(axes, platform)?;
    crate::js::to_json(&out)
}

#[wasm_bindgen(js_name = "normalizeAxes")]
pub fn normalize_axes(axes: String, platform: String) -> Result<String, JsError> {
    crate::normalize_axes_inner(axes, platform).map_err(|e| JsError::new(&e))
}

/// `sseSplit`.
fn sse_split_inner(buffer: String) -> Result<String, String> {
    let out = port::sse_split(buffer)?;
    crate::js::to_json(&out)
}

#[wasm_bindgen(js_name = "sseSplit")]
pub fn sse_split(buffer: String) -> Result<String, JsError> {
    crate::sse_split_inner(buffer).map_err(|e| JsError::new(&e))
}

/// `guessSubject`.
fn guess_subject_inner(text: String, fallback: String) -> Result<String, String> {
    let out = port::guess_subject(text, fallback)?;
    Ok(out)
}

#[wasm_bindgen(js_name = "guessSubject")]
pub fn guess_subject(text: String, fallback: String) -> Result<String, JsError> {
    crate::guess_subject_inner(text, fallback).map_err(|e| JsError::new(&e))
}

/// `guessTopic`.
fn guess_topic_inner(text: String, fallback: String) -> Result<String, String> {
    let out = port::guess_topic(text, fallback)?;
    Ok(out)
}

#[wasm_bindgen(js_name = "guessTopic")]
pub fn guess_topic(text: String, fallback: String) -> Result<String, JsError> {
    crate::guess_topic_inner(text, fallback).map_err(|e| JsError::new(&e))
}

/// `demoContinue`.
fn demo_continue_inner(
    platform: String,
    context: String,
    draft: String,
    words: f64,
    vectors: String,
    boxes: Vec<String>,
    recent: Vec<f64>,
    seed: f64,
) -> Result<String, String> {
    let vectors = crate::js::from_json(&vectors)?;
    let out = port::demo_continue(
        platform, context, draft, words, vectors, boxes, recent, seed,
    )?;
    crate::js::to_json(&out)
}

#[wasm_bindgen(js_name = "demoContinue")]
pub fn demo_continue(
    platform: String,
    context: String,
    draft: String,
    words: f64,
    vectors: String,
    boxes: Vec<String>,
    recent: Vec<f64>,
    seed: f64,
) -> Result<String, JsError> {
    crate::demo_continue_inner(
        platform, context, draft, words, vectors, boxes, recent, seed,
    )
    .map_err(|e| JsError::new(&e))
}

/// `demoPredict`.
fn demo_predict_inner(
    platform: String,
    context: String,
    draft: String,
    task: String,
    boxes: Vec<String>,
    seed: f64,
) -> Result<String, String> {
    let out = port::demo_predict(platform, context, draft, task, boxes, seed)?;
    crate::js::to_json(&out)
}

#[wasm_bindgen(js_name = "demoPredict")]
pub fn demo_predict(
    platform: String,
    context: String,
    draft: String,
    task: String,
    boxes: Vec<String>,
    seed: f64,
) -> Result<String, JsError> {
    crate::demo_predict_inner(platform, context, draft, task, boxes, seed)
        .map_err(|e| JsError::new(&e))
}

/// `demoOpening`.
fn demo_opening_inner(platform: String, context: String, seed: f64) -> Result<String, String> {
    let out = port::demo_opening(platform, context, seed)?;
    Ok(out)
}

#[wasm_bindgen(js_name = "demoOpening")]
pub fn demo_opening(platform: String, context: String, seed: f64) -> Result<String, JsError> {
    crate::demo_opening_inner(platform, context, seed).map_err(|e| JsError::new(&e))
}

// ---- the binary wire ------------------------------------------------------------------------

thread_local! {
    static WIRE_IN: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
    static WIRE_OUT: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// This module's memory, where `index.cjs` reads and writes the wire buffers.
#[wasm_bindgen(js_name = "rustAnythingWireMemory")]
pub fn rust_anything_wire_memory() -> JsValue {
    wasm_bindgen::memory()
}

/// The address of an argument buffer of `len` bytes.
#[wasm_bindgen(js_name = "rustAnythingWireIn")]
pub fn rust_anything_wire_in(len: u32) -> u32 {
    WIRE_IN.with(|b| {
        let mut b = b.borrow_mut();
        b.resize(len as usize, 0);
        b.as_mut_ptr() as usize as u32
    })
}

/// The address of the last result.
#[wasm_bindgen(js_name = "rustAnythingWireOut")]
pub fn rust_anything_wire_out() -> u32 {
    WIRE_OUT.with(|b| b.borrow().as_ptr() as usize as u32)
}

/// Reads `len` argument bytes, runs `f`, and keeps its result for `rustAnythingWireOut`.
fn wire_io(
    len: u32,
    f: impl FnOnce(&mut wire::Reader, &mut wire::Writer) -> Result<(), String>,
) -> Result<u32, JsError> {
    let input = WIRE_IN.with(|b| std::mem::take(&mut *b.borrow_mut()));
    let mut w = wire::Writer::default();
    let result = f(
        &mut wire::Reader::new(&input[..(len as usize).min(input.len())]),
        &mut w,
    );
    WIRE_IN.with(|b| *b.borrow_mut() = input);
    match result {
        // A result of another shape than the TS type: JS runs the call through JSON.
        Err(e) if e.starts_with(wire::MISMATCH) => return Ok(u32::MAX),
        other => other.map_err(|e| JsError::new(&e))?,
    }
    let n = w.0.len();
    WIRE_OUT.with(|b| *b.borrow_mut() = w.0);
    Ok(u32::try_from(n).unwrap_or(u32::MAX))
}

static S_PLATFORM_AXES_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("name", wire::Schema::Str16),
    ("poles", wire::Schema::List(&wire::Schema::Str16)),
]));

/// `platformAxes` over the binary wire.
#[wasm_bindgen(js_name = "platformAxesWire")]
pub fn platform_axes_wire(len: u32) -> Result<u32, JsError> {
    wire_io(len, |r, w| {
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

static S_DIAL_AXES_0: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("name", wire::Schema::Str16),
    ("poles", wire::Schema::List(&wire::Schema::Str16)),
]));
static S_DIAL_AXES_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("name", wire::Schema::Str16),
    ("poles", wire::Schema::List(&wire::Schema::Str16)),
]));

/// `dialAxes` over the binary wire.
#[wasm_bindgen(js_name = "dialAxesWire")]
pub fn dial_axes_wire(len: u32) -> Result<u32, JsError> {
    wire_io(len, |r, w| {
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
#[wasm_bindgen(js_name = "tokenizeWire")]
pub fn tokenize_wire(len: u32) -> Result<u32, JsError> {
    wire_io(len, |r, w| {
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
#[wasm_bindgen(js_name = "sentenceRangesWire")]
pub fn sentence_ranges_wire(len: u32) -> Result<u32, JsError> {
    wire_io(len, |r, w| {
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
#[wasm_bindgen(js_name = "stemWire")]
pub fn stem_wire(len: u32) -> Result<u32, JsError> {
    wire_io(len, |r, w| {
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
#[wasm_bindgen(js_name = "textAttentionWire")]
pub fn text_attention_wire(len: u32) -> Result<u32, JsError> {
    wire_io(len, |r, w| {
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
#[wasm_bindgen(js_name = "modelAttentionWire")]
pub fn model_attention_wire(len: u32) -> Result<u32, JsError> {
    wire_io(len, |r, w| {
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
#[wasm_bindgen(js_name = "postStatsWire")]
pub fn post_stats_wire(len: u32) -> Result<u32, JsError> {
    wire_io(len, |r, w| {
        let platform: String = r.string16()?;
        let text: String = r.string16()?;
        let out = &port::post_stats(platform, text)?;
        wire::write_value(w, out, &S_POST_STATS_OUT)?;
        Ok(())
    })
}

static S_CONTINUE_PROMPT_5: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("dim", wire::Schema::Str16),
    ("pole", wire::Schema::Str16),
    ("strength", wire::Schema::Num),
]));

/// `continuePrompt` over the binary wire.
#[wasm_bindgen(js_name = "continuePromptWire")]
pub fn continue_prompt_wire(len: u32) -> Result<u32, JsError> {
    wire_io(len, |r, w| {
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
#[wasm_bindgen(js_name = "predictPromptWire")]
pub fn predict_prompt_wire(len: u32) -> Result<u32, JsError> {
    wire_io(len, |r, w| {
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

static S_SCAN_PROMPT_1: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("dim", wire::Schema::Str16),
    ("pole", wire::Schema::Str16),
    ("strength", wire::Schema::Num),
]));

/// `scanPrompt` over the binary wire.
#[wasm_bindgen(js_name = "scanPromptWire")]
pub fn scan_prompt_wire(len: u32) -> Result<u32, JsError> {
    wire_io(len, |r, w| {
        let lines: Vec<String> = r.list(|r| r.string16())?;
        let vectors: Vec<serde_json::Value> =
            r.list(|r| wire::read_value(r, S_SCAN_PROMPT_1.inner()))?;
        let out = &port::scan_prompt(lines, vectors)?;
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
#[wasm_bindgen(js_name = "normalizePredictionsWire")]
pub fn normalize_predictions_wire(len: u32) -> Result<u32, JsError> {
    wire_io(len, |r, w| {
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
#[wasm_bindgen(js_name = "normalizeAxesWire")]
pub fn normalize_axes_wire(len: u32) -> Result<u32, JsError> {
    wire_io(len, |r, w| {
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
#[wasm_bindgen(js_name = "sseSplitWire")]
pub fn sse_split_wire(len: u32) -> Result<u32, JsError> {
    wire_io(len, |r, w| {
        let buffer: String = r.string16()?;
        let out = &port::sse_split(buffer)?;
        wire::write_value(w, out, &S_SSE_SPLIT_OUT)?;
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
#[wasm_bindgen(js_name = "demoContinueWire")]
pub fn demo_continue_wire(len: u32) -> Result<u32, JsError> {
    wire_io(len, |r, w| {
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
#[wasm_bindgen(js_name = "demoPredictWire")]
pub fn demo_predict_wire(len: u32) -> Result<u32, JsError> {
    wire_io(len, |r, w| {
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
