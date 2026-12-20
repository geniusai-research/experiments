//! The Rust port of `core.ts`.
//!
//! The typed API lives in `port/api.rs`; the Rust UI calls it. The functions below take and
//! return JSON values with the names and signatures of the exports of `core.ts`; the generated
//! bindings call them, and `rust-anything diff` checks them against the recording.
//! `core.guard.ts` checks inputs before either side runs, so they only see well-formed input.

#![forbid(unsafe_code)]

pub mod api;

use serde_json::{Value, json};

use crate::js;
use api::*;

// ------------------------------------------------------------------ JSON wire for the bindings

fn bad(what: &str) -> String {
    format!("TypeError: {what}")
}

fn s_of(v: &Value, k: &str) -> Result<String, String> {
    v.get(k)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| bad(&format!("{k} must be a string")))
}

fn n_of(v: &Value, k: &str) -> Result<f64, String> {
    v.get(k)
        .and_then(js::as_number)
        .ok_or_else(|| bad(&format!("{k} must be a number")))
}

fn tokens_in(v: &[Value]) -> Result<Vec<Token>, String> {
    v.iter()
        .map(|t| {
            Ok(Token {
                w: s_of(t, "w")?,
                sp: s_of(t, "sp")?,
            })
        })
        .collect()
}

fn ranges_in(v: &[Value]) -> Result<Vec<Range>, String> {
    v.iter()
        .map(|r| {
            Ok(Range {
                a: n_of(r, "a")?,
                b: n_of(r, "b")?,
            })
        })
        .collect()
}

fn vectors_in(v: &[Value]) -> Result<Vec<Vector>, String> {
    v.iter()
        .map(|x| {
            Ok(Vector {
                dim: s_of(x, "dim")?,
                pole: s_of(x, "pole")?,
                strength: n_of(x, "strength")?,
            })
        })
        .collect()
}

fn axes_in(v: &[Value]) -> Result<Vec<Axis>, String> {
    v.iter()
        .map(|a| {
            let poles = a
                .get("poles")
                .and_then(Value::as_array)
                .ok_or_else(|| bad("poles must be an array"))?;
            let poles = poles
                .iter()
                .map(|p| {
                    p.as_str()
                        .map(str::to_string)
                        .ok_or_else(|| bad("poles must be strings"))
                })
                .collect::<Result<_, _>>()?;
            Ok(Axis {
                name: s_of(a, "name")?,
                poles,
            })
        })
        .collect()
}

fn axis_out(a: &Axis) -> Value {
    json!({ "name": a.name, "poles": a.poles })
}

fn attention_out(a: &Attention) -> Value {
    json!({
        "lineScore": a.line_score.iter().map(|x| js::number(*x)).collect::<Vec<_>>(),
        "pins": a.pins,
    })
}

fn preds_out(p: &[Pred]) -> Vec<Value> {
    p.iter()
        .map(|p| json!({ "text": p.text, "p": js::number(p.p) }))
        .collect()
}

/// Port of `strengthWord`.
pub fn strength_word(s: f64) -> Result<String, String> {
    Ok(strength_word_of(s).to_string())
}

/// Port of `clip`.
pub fn clip(t: String, n: f64) -> Result<String, String> {
    Ok(clip_text(&t, n))
}

/// Port of `wrapText`.
pub fn wrap_text(t: String, n: f64) -> Result<Vec<String>, String> {
    Ok(wrap(&t, n))
}

/// Port of `platformAxes`.
pub fn platform_axes(platform: String) -> Result<Vec<Value>, String> {
    Ok(axes_of(Platform::parse(&platform)?)
        .iter()
        .map(axis_out)
        .collect())
}

/// Port of `platformTasks`.
pub fn platform_tasks(platform: String) -> Result<Vec<String>, String> {
    Ok(tasks_of(Platform::parse(&platform)?))
}

/// Port of `taskHint`.
pub fn task_hint(task: String) -> Result<String, String> {
    Ok(hint_of(&task))
}

/// Port of `platformName`.
pub fn platform_name(platform: String) -> Result<String, String> {
    Ok(name_of(Platform::parse(&platform)?).to_string())
}

/// Port of `dialAxes`.
pub fn dial_axes(axes: Vec<Value>) -> Result<Vec<Value>, String> {
    Ok(dial_axes_of(&axes_in(&axes)?)
        .iter()
        .map(axis_out)
        .collect())
}

/// Port of `tokenize`.
pub fn tokenize(text: String) -> Result<Vec<Value>, String> {
    Ok(tokenize_text(&text)
        .into_iter()
        .map(|t| json!({ "w": t.w, "sp": t.sp }))
        .collect())
}

/// Port of `sentenceRanges`.
pub fn sentence_ranges(tokens: Vec<Value>) -> Result<Vec<Value>, String> {
    Ok(sentences_of(&tokens_in(&tokens)?)
        .iter()
        .map(|r| json!({ "a": js::number(r.a), "b": js::number(r.b) }))
        .collect())
}

/// Port of `stem`: a string, or `null` for a stop word or a word too short to count.
pub fn stem(w: String) -> Result<Value, String> {
    Ok(stem_word(&w).map_or(Value::Null, Value::String))
}

/// Port of `textAttention`.
pub fn text_attention(
    tokens: Vec<Value>,
    lines: Vec<Value>,
    boxes: Vec<Value>,
    poles: Vec<String>,
) -> Result<Value, String> {
    Ok(attention_out(&text_attention_of(
        &tokens_in(&tokens)?,
        &ranges_in(&lines)?,
        &ranges_in(&boxes)?,
        &poles,
    )))
}

/// Port of `modelAttention`.
pub fn model_attention(
    weights: Vec<f64>,
    tokens: Vec<Value>,
    lines: Vec<Value>,
    boxes: Vec<Value>,
) -> Result<Value, String> {
    Ok(attention_out(&model_attention_of(
        &weights,
        &tokens_in(&tokens)?,
        &ranges_in(&lines)?,
        &ranges_in(&boxes)?,
    )))
}

/// Port of `dimAngle`.
pub fn dim_angle(i: f64, n: f64) -> Result<f64, String> {
    Ok(dim_angle_of(i, n))
}

/// Port of `poleAngle`.
pub fn pole_angle(i: f64, n: f64) -> Result<f64, String> {
    Ok(pole_angle_of(i, n))
}

/// Port of `pointerAngle`.
pub fn pointer_angle(dx: f64, dy: f64) -> Result<f64, String> {
    Ok(pointer_angle_of(dx, dy))
}

/// Port of `dialPick`.
pub fn dial_pick(a: f64, n: f64, ring: String) -> Result<f64, String> {
    Ok(dial_pick_of(a, n, ring == "dim"))
}

/// Port of `postStats`.
pub fn post_stats(platform: String, text: String) -> Result<Value, String> {
    let s = stats_of(Platform::parse(&platform)?, &text);
    Ok(json!({
        "chars": s.chars, "words": s.words, "lines": s.lines, "seconds": js::number(s.seconds),
        "hashtags": s.hashtags, "hook": s.hook, "limit": s.limit, "over": s.over, "warnings": s.warnings,
    }))
}

/// Port of `systemPrompt`.
pub fn system_prompt(platform: String, kind: String) -> Result<String, String> {
    Ok(system_prompt_of(
        Platform::parse(&platform)?,
        PromptKind::parse(&kind)?,
    ))
}

/// Port of `continuePrompt`.
pub fn continue_prompt(
    platform: String,
    context: String,
    draft: String,
    words: f64,
    boxes: Vec<String>,
    vectors: Vec<Value>,
) -> Result<String, String> {
    Ok(continue_prompt_of(
        Platform::parse(&platform)?,
        &context,
        &draft,
        words,
        &boxes,
        &vectors_in(&vectors)?,
    ))
}

/// Port of `predictPrompt`.
pub fn predict_prompt(
    platform: String,
    context: String,
    draft: String,
    task: String,
    boxes: Vec<String>,
    vectors: Vec<Value>,
) -> Result<String, String> {
    Ok(predict_prompt_of(
        Platform::parse(&platform)?,
        &context,
        &draft,
        &task,
        &boxes,
        &vectors_in(&vectors)?,
    ))
}

/// Port of `axesPrompt`.
pub fn axes_prompt(platform: String, context: String, draft: String) -> Result<String, String> {
    Ok(axes_prompt_of(
        Platform::parse(&platform)?,
        &context,
        &draft,
    ))
}

/// Port of `scanPrompt`.
pub fn scan_prompt(lines: Vec<String>, vectors: Vec<Value>) -> Result<String, String> {
    Ok(scan_prompt_of(&lines, &vectors_in(&vectors)?))
}

/// Port of `openingPrompt`.
pub fn opening_prompt(platform: String, context: String) -> Result<String, String> {
    Ok(opening_prompt_of(Platform::parse(&platform)?, &context))
}

/// Port of `normalizePredictions`.
pub fn normalize_predictions(preds: Vec<Value>, max: f64) -> Result<Vec<Value>, String> {
    let preds: Vec<Pred> = preds
        .iter()
        .map(|p| {
            Ok(Pred {
                text: s_of(p, "text")?,
                p: n_of(p, "p")?,
            })
        })
        .collect::<Result<_, String>>()?;
    Ok(preds_out(&normalize_preds(&preds, max)))
}

/// Port of `normalizeAxes`.
pub fn normalize_axes(axes: Vec<Value>, platform: String) -> Result<Vec<Value>, String> {
    Ok(
        normalize_axes_of(&axes_in(&axes)?, Platform::parse(&platform)?)
            .iter()
            .map(axis_out)
            .collect(),
    )
}

/// Port of `sseSplit`.
pub fn sse_split(buffer: String) -> Result<Value, String> {
    let o = sse_split_of(&buffer);
    Ok(json!({ "events": o.events, "rest": o.rest }))
}

/// Port of `guessSubject`.
pub fn guess_subject(text: String, fallback: String) -> Result<String, String> {
    Ok(guess_subject_of(&text, &fallback))
}

/// Port of `guessTopic`.
pub fn guess_topic(text: String, fallback: String) -> Result<String, String> {
    Ok(guess_topic_of(&text, &fallback))
}

/// Port of `demoContinue`.
pub fn demo_continue(
    platform: String,
    context: String,
    draft: String,
    words: f64,
    vectors: Vec<Value>,
    boxes: Vec<String>,
    recent: Vec<f64>,
    seed: f64,
) -> Result<Value, String> {
    let o = demo_continue_of(
        Platform::parse(&platform)?,
        &context,
        &draft,
        words,
        &vectors_in(&vectors)?,
        &boxes,
        &recent,
        seed,
    );
    Ok(json!({
        "text": o.text,
        "realized": o.realized.iter().map(|r| json!({ "vec": r.vec, "sentence": r.sentence })).collect::<Vec<_>>(),
        "recent": o.recent.iter().map(|x| js::number(*x)).collect::<Vec<_>>(),
    }))
}

/// Port of `demoPredict`.
pub fn demo_predict(
    platform: String,
    context: String,
    draft: String,
    task: String,
    boxes: Vec<String>,
    seed: f64,
) -> Result<Vec<Value>, String> {
    Ok(preds_out(&demo_predict_of(
        Platform::parse(&platform)?,
        &context,
        &draft,
        &task,
        &boxes,
        seed,
    )))
}

/// Port of `demoOpening`.
pub fn demo_opening(platform: String, context: String, seed: f64) -> Result<String, String> {
    Ok(demo_opening_of(Platform::parse(&platform)?, &context, seed))
}
