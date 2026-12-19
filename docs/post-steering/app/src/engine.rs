//! The writing engines behind the LLM drop-down.
//!
//! - Demo: offline, from the gated Rust core (`demo_continue_of`, `demo_predict_of`).
//! - Claude: the official Anthropic Rust SDK, running in the browser through `fetch`.
//! - OpenAI-compatible: any `/chat/completions` endpoint (OpenAI, Groq, Ollama, ...).
//! - Local: `docs/vector-steering/server/steer_server.py`, real steering of an open model.
//!
//! Prompts, prediction clean-up and stream splitting all come from the gated core.

use std::cell::Cell;
use std::rc::Rc;

use anthropic::types::beta::messages::{
    BetaEffortLevel, BetaFallbacksParam, BetaJsonOutputFormat, BetaMessageParam, BetaOutputConfig,
    BetaStopReason, MessageCreateParams,
};
use post_core::port::api::{self as core, Axis, Platform, Pred, PromptKind, Realized, Vector};
use serde_json::{Value, json};

use crate::net;
use crate::poles;

/// A steering vector as the stage keeps it: the core's `Vector` plus an id and the axis poles.
#[derive(Clone, Debug, PartialEq)]
pub struct SVec {
    pub id: u32,
    pub dim: String,
    pub pole: String,
    pub strength: f64,
    pub poles: Vec<String>,
}

impl SVec {
    pub fn core(&self) -> Vector {
        Vector {
            dim: self.dim.clone(),
            pole: self.pole.clone(),
            strength: self.strength,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Engine {
    Demo,
    Claude {
        key: String,
        model: String,
    },
    OpenAi {
        base: String,
        model: String,
        key: String,
    },
    Local {
        url: String,
    },
}

pub struct ContReq {
    pub platform: Platform,
    pub context: String,
    pub draft: String,
    pub words: f64,
    pub boxes: Vec<String>,
    pub box_ranges: Vec<(usize, usize)>,
    pub vectors: Vec<SVec>,
    pub recent: Vec<f64>,
    pub seed: f64,
}

#[derive(Default)]
pub struct ContOut {
    pub refusal: bool,
    pub realized: Vec<Realized>,
    pub recent: Vec<f64>,
}

pub struct ScanMatch {
    pub vector: usize,
    pub sentence: usize,
    pub confidence: f64,
    pub z: Option<f64>,
}

pub struct Health {
    pub model: String,
    pub device: String,
    pub steer_layer: i64,
}

thread_local! {
    /// Set when the API refused the refusal-fallback beta; it stays off for the session.
    static NO_FALLBACK: Cell<bool> = const { Cell::new(false) };
}

async fn sleep(ms: u32) {
    gloo_timers::future::TimeoutFuture::new(ms).await;
}

fn rand() -> f64 {
    js_sys::Math::random()
}

impl Engine {
    pub fn label(&self) -> String {
        match self {
            Self::Demo => "demo writer (offline)".into(),
            Self::Claude { model, .. } => format!("{model} · prompt steering"),
            Self::OpenAi { model, .. } => format!(
                "{} · prompt steering",
                if model.is_empty() {
                    "OpenAI-compatible"
                } else {
                    model
                }
            ),
            Self::Local { .. } => "local model · real steering".into(),
        }
    }

    pub fn is_local(&self) -> bool {
        matches!(self, Self::Local { .. })
    }

    pub fn is_demo(&self) -> bool {
        matches!(self, Self::Demo)
    }

    // ---------------------------------------------------------------- continue

    pub async fn continue_draft(
        &self,
        req: &ContReq,
        stop: Rc<Cell<bool>>,
        mut on_text: impl FnMut(&str),
        mut on_attn: impl FnMut(Vec<f64>),
    ) -> Result<ContOut, String> {
        match self {
            Self::Demo => {
                let vectors: Vec<Vector> = req.vectors.iter().map(SVec::core).collect();
                let out = core::demo_continue_of(
                    req.platform,
                    &req.context,
                    &req.draft,
                    req.words,
                    &vectors,
                    &req.boxes,
                    &req.recent,
                    req.seed,
                );
                sleep(140 + (rand() * 160.0) as u32).await;
                for piece in pieces(&out.text) {
                    if stop.get() {
                        break;
                    }
                    on_text(&piece);
                    sleep(22 + (rand() * 34.0) as u32).await;
                }
                Ok(ContOut {
                    refusal: false,
                    realized: out.realized,
                    recent: out.recent,
                })
            }
            Self::Claude { key, model } => {
                let vectors: Vec<Vector> = req.vectors.iter().map(SVec::core).collect();
                let system = core::system_prompt_of(req.platform, PromptKind::Continue);
                let user = core::continue_prompt_of(
                    req.platform,
                    &req.context,
                    &req.draft,
                    req.words,
                    &req.boxes,
                    &vectors,
                );
                let refusal = claude_stream(key, model, &system, &user, stop, &mut on_text).await?;
                Ok(ContOut {
                    refusal,
                    ..Default::default()
                })
            }
            Self::OpenAi { base, model, key } => {
                let vectors: Vec<Vector> = req.vectors.iter().map(SVec::core).collect();
                let system = core::system_prompt_of(req.platform, PromptKind::Continue);
                let user = core::continue_prompt_of(
                    req.platform,
                    &req.context,
                    &req.draft,
                    req.words,
                    &req.boxes,
                    &vectors,
                );
                let body = json!({
                    "model": model, "stream": true, "max_tokens": 1024, "temperature": 0.8,
                    "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}],
                });
                let mut done = false;
                net::post_sse(
                    &oa_url(base),
                    &body,
                    &[("authorization", bearer(key))],
                    stop,
                    |ev| {
                        if ev.trim() == "[DONE]" {
                            done = true;
                            return false;
                        }
                        if let Ok(v) = serde_json::from_str::<Value>(ev)
                            && let Some(t) = v
                                .pointer("/choices/0/delta/content")
                                .and_then(Value::as_str)
                        {
                            on_text(t);
                        }
                        true
                    },
                )
                .await?;
                let _ = done;
                Ok(ContOut::default())
            }
            Self::Local { url } => {
                let (story, off) = local_story(req.platform, &req.context, &req.draft);
                let body = json!({
                    "story": story,
                    "words": req.words.round().clamp(5.0, 200.0) as i64,
                    "boxes": req.box_ranges.iter().map(|(a, b)| [a + off, b + off]).collect::<Vec<_>>(),
                    "vectors": local_vectors(req.platform, &req.context, &req.vectors),
                    "blank_stop": false,
                });
                net::post_sse(
                    &format!("{}/generate", url.trim_end_matches('/')),
                    &body,
                    &[],
                    stop,
                    |ev| {
                        if let Ok(v) = serde_json::from_str::<Value>(ev) {
                            match v.get("t").and_then(Value::as_str) {
                                Some("text") => {
                                    if let Some(s) = v.get("s").and_then(Value::as_str) {
                                        on_text(s);
                                    }
                                }
                                Some("attn") => {
                                    if let Some(w) = v.get("w").and_then(Value::as_array) {
                                        on_attn(
                                            w.iter()
                                                .skip(off)
                                                .map(|x| x.as_f64().unwrap_or(0.0))
                                                .collect(),
                                        );
                                    }
                                }
                                _ => {}
                            }
                        }
                        true
                    },
                )
                .await?;
                Ok(ContOut::default())
            }
        }
    }

    // ---------------------------------------------------------------- predict

    #[expect(
        clippy::too_many_arguments,
        reason = "one call site; a struct would only rename the fields"
    )]
    pub async fn predict(
        &self,
        platform: Platform,
        context: &str,
        draft: &str,
        task: &str,
        boxes: &[String],
        box_ranges: &[(usize, usize)],
        vectors: &[SVec],
    ) -> Result<Vec<Pred>, String> {
        let cv: Vec<Vector> = vectors.iter().map(SVec::core).collect();
        match self {
            Self::Demo => {
                sleep(350).await;
                Ok(core::demo_predict_of(
                    platform,
                    context,
                    draft,
                    task,
                    boxes,
                    (rand() * 1e9).floor(),
                ))
            }
            Self::Claude { key, model } => {
                let user = core::predict_prompt_of(platform, context, draft, task, boxes, &cv);
                let out = claude_json(
                    key,
                    model,
                    &core::system_prompt_of(platform, PromptKind::Predict),
                    &user,
                    predict_schema(),
                )
                .await?;
                Ok(core::normalize_preds(&preds_from(&out), 4.0))
            }
            Self::OpenAi { base, model, key } => {
                let user = core::predict_prompt_of(platform, context, draft, task, boxes, &cv);
                let out = oa_json(
                    base,
                    model,
                    key,
                    &core::system_prompt_of(platform, PromptKind::Predict),
                    &user,
                    predict_schema(),
                )
                .await?;
                Ok(core::normalize_preds(&preds_from(&out), 4.0))
            }
            Self::Local { url } => {
                let (story, off) = local_story(platform, context, draft);
                let body = json!({
                    "story": story, "task": task, "n": 3,
                    "boxes": box_ranges.iter().map(|(a, b)| [a + off, b + off]).collect::<Vec<_>>(),
                    "vectors": local_vectors(platform, context, vectors),
                });
                let out = net::post_json(
                    &format!("{}/predict", url.trim_end_matches('/')),
                    &body,
                    &[],
                )
                .await?;
                Ok(core::normalize_preds(&preds_from(&out), 4.0))
            }
        }
    }

    // ---------------------------------------------------------------- axes

    pub async fn axes(
        &self,
        platform: Platform,
        context: &str,
        draft: &str,
    ) -> Result<Vec<Axis>, String> {
        let user = core::axes_prompt_of(platform, context, draft);
        let system = core::system_prompt_of(platform, PromptKind::Axes);
        let out = match self {
            // the local model steers with example sentences, which exist for the fixed axes only
            Self::Demo | Self::Local { .. } => return Ok(core::axes_of(platform)),
            Self::Claude { key, model } => {
                claude_json(key, model, &system, &user, axes_schema()).await?
            }
            Self::OpenAi { base, model, key } => {
                oa_json(base, model, key, &system, &user, axes_schema()).await?
            }
        };
        let axes: Vec<Axis> = out
            .get("axes")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|x| {
                        Some(Axis {
                            name: x.get("name")?.as_str()?.to_string(),
                            poles: x
                                .get("poles")?
                                .as_array()?
                                .iter()
                                .filter_map(|p| p.as_str().map(str::to_string))
                                .collect(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(core::normalize_axes_of(&axes, platform))
    }

    // ---------------------------------------------------------------- scan

    /// Which new line realises which vector. `new_ranges` and `base_ranges` are word ranges in the
    /// draft (the local engine compares activations against the earlier lines).
    #[expect(
        clippy::too_many_arguments,
        reason = "one call site; a struct would only rename the fields"
    )]
    pub async fn scan(
        &self,
        platform: Platform,
        context: &str,
        draft: &str,
        lines: &[String],
        new_ranges: &[(usize, usize)],
        base_ranges: &[(usize, usize)],
        vectors: &[SVec],
    ) -> Result<Vec<ScanMatch>, String> {
        let cv: Vec<Vector> = vectors.iter().map(SVec::core).collect();
        let out = match self {
            Self::Demo => return Ok(Vec::new()),
            Self::Claude { key, model } => {
                let user = core::scan_prompt_of(lines, &cv);
                claude_json(
                    key,
                    model,
                    &core::system_prompt_of(platform, PromptKind::Scan),
                    &user,
                    scan_schema(),
                )
                .await?
            }
            Self::OpenAi { base, model, key } => {
                let user = core::scan_prompt_of(lines, &cv);
                oa_json(
                    base,
                    model,
                    key,
                    &core::system_prompt_of(platform, PromptKind::Scan),
                    &user,
                    scan_schema(),
                )
                .await?
            }
            Self::Local { url } => {
                let (story, off) = local_story(platform, context, draft);
                let shift = |r: &[(usize, usize)]| {
                    r.iter()
                        .map(|(a, b)| [a + off, b + off])
                        .collect::<Vec<_>>()
                };
                let body = json!({
                    "story": story, "new": shift(new_ranges), "base": shift(base_ranges),
                    "vectors": local_vectors(platform, context, vectors),
                });
                net::post_json(&format!("{}/scan", url.trim_end_matches('/')), &body, &[]).await?
            }
        };
        Ok(out
            .get("matches")
            .and_then(Value::as_array)
            .map(|m| {
                m.iter()
                    .filter_map(|x| {
                        Some(ScanMatch {
                            vector: x.get("vector")?.as_u64()? as usize,
                            sentence: x.get("sentence")?.as_u64()? as usize,
                            confidence: x.get("confidence").and_then(Value::as_f64).unwrap_or(0.0),
                            z: x.get("z").and_then(Value::as_f64),
                        })
                    })
                    .filter(|m| m.vector < vectors.len() && m.sentence < lines.len())
                    .collect()
            })
            .unwrap_or_default())
    }

    // ---------------------------------------------------------------- opening hook

    pub async fn opening(&self, platform: Platform, context: &str) -> Result<String, String> {
        let system = core::system_prompt_of(platform, PromptKind::Opening);
        let user = core::opening_prompt_of(platform, context);
        let text = match self {
            Self::Demo => {
                sleep(200).await;
                core::demo_opening_of(platform, context, (rand() * 1e9).floor())
            }
            Self::Claude { key, model } => {
                let mut s = String::new();
                claude_stream(
                    key,
                    model,
                    &system,
                    &user,
                    Rc::new(Cell::new(false)),
                    &mut |t: &str| s.push_str(t),
                )
                .await?;
                s
            }
            Self::OpenAi { base, model, key } => {
                let body = json!({
                    "model": model, "max_tokens": 200, "temperature": 0.8,
                    "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}],
                });
                let out =
                    net::post_json(&oa_url(base), &body, &[("authorization", bearer(key))]).await?;
                out.pointer("/choices/0/message/content")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string()
            }
            Self::Local { .. } => {
                let req = ContReq {
                    platform,
                    context: context.to_string(),
                    draft: String::new(),
                    words: 18.0,
                    boxes: vec![],
                    box_ranges: vec![],
                    vectors: vec![],
                    recent: vec![],
                    seed: 0.0,
                };
                let mut s = String::new();
                self.continue_draft(&req, Rc::new(Cell::new(false)), |t| s.push_str(t), |_| {})
                    .await?;
                // a small base model can open with markup or a stray symbol: take the first real line
                s.lines()
                    .map(|l| {
                        l.trim()
                            .trim_start_matches(['>', '#', '*', '-', '"', ' '])
                            .trim()
                    })
                    .find(|l| l.split_whitespace().count() >= 3)
                    .unwrap_or_default()
                    .to_string()
            }
        };
        Ok(text.trim().trim_matches('"').trim().to_string())
    }

    // ---------------------------------------------------------------- local only

    /// Real attention from the local model, per draft word.
    pub async fn analyze(
        &self,
        platform: Platform,
        context: &str,
        draft: &str,
        box_ranges: &[(usize, usize)],
    ) -> Result<Option<Vec<f64>>, String> {
        let Self::Local { url } = self else {
            return Ok(None);
        };
        let (story, off) = local_story(platform, context, draft);
        let body = json!({ "story": story, "boxes": box_ranges.iter().map(|(a, b)| [a + off, b + off]).collect::<Vec<_>>() });
        let out = net::post_json(
            &format!("{}/analyze", url.trim_end_matches('/')),
            &body,
            &[],
        )
        .await?;
        Ok(out.get("w").and_then(Value::as_array).map(|w| {
            w.iter()
                .skip(off)
                .map(|x| x.as_f64().unwrap_or(0.0))
                .collect()
        }))
    }

    pub async fn health(url: &str) -> Result<Health, String> {
        let v = net::get_json(&format!("{}/health", url.trim_end_matches('/'))).await?;
        if v.get("steer").and_then(Value::as_bool) != Some(true) {
            return Err("not a steering server".into());
        }
        Ok(Health {
            model: v
                .get("model")
                .and_then(Value::as_str)
                .unwrap_or("?")
                .to_string(),
            device: v
                .get("device")
                .and_then(Value::as_str)
                .unwrap_or("?")
                .to_string(),
            steer_layer: v.get("steer_layer").and_then(Value::as_i64).unwrap_or(-1),
        })
    }
}

/// Split text into stream pieces: leading whitespace plus one word.
fn pieces(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_word = false;
    for c in text.chars() {
        if c.is_whitespace() {
            if in_word {
                out.push(std::mem::take(&mut cur));
                in_word = false;
            }
        } else {
            in_word = true;
        }
        cur.push(c);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn preds_from(out: &Value) -> Vec<Pred> {
    out.get("predictions")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|p| {
                    Some(Pred {
                        text: p.get("text")?.as_str()?.to_string(),
                        p: p.get("p").and_then(Value::as_f64).unwrap_or(0.0),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

// ---------------------------------------------------------------- Claude (official SDK)

fn claude_client(key: &str) -> Result<anthropic::Client, String> {
    anthropic::Client::builder()
        .api_key(key)
        .dangerously_allow_browser(true)
        .build()
        .map_err(|e| e.to_string())
}

/// Refusal fallback is on by default for the models that support it; it turns off for the session
/// if the API rejects the beta.
fn use_fallback(model: &str) -> bool {
    !NO_FALLBACK.with(Cell::get)
        && matches!(
            model,
            "claude-opus-5-5" | "claude-sonnet-5-5" | "claude-fable-5-2"
        )
}

fn claude_params(
    model: &str,
    system: &str,
    user: &str,
    format: Option<Value>,
) -> MessageCreateParams {
    let mut cfg = BetaOutputConfig::new().effort(BetaEffortLevel::Low);
    if let Some(schema) = format {
        cfg = cfg.format(BetaJsonOutputFormat::new(schema));
    }
    let mut p = MessageCreateParams::new(
        model.to_string(),
        [BetaMessageParam::user(user.to_string())],
        4096,
    )
    .system(system.to_string())
    .output_config(cfg);
    if use_fallback(model) {
        p = p
            .add_beta("server-side-fallback-2026-07-01")
            .fallbacks(BetaFallbacksParam::Default);
    }
    p
}

fn is_fallback_rejection(e: &str) -> bool {
    e.contains("400") && e.to_lowercase().contains("fallback")
}

async fn claude_stream(
    key: &str,
    model: &str,
    system: &str,
    user: &str,
    stop: Rc<Cell<bool>>,
    on_text: &mut dyn FnMut(&str),
) -> Result<bool, String> {
    let client = claude_client(key)?;
    for attempt in 0..2 {
        let params = claude_params(model, system, user, None);
        let mut stream = match client
            .beta()
            .messages()
            .create_stream(params)
            .accumulate()
            .await
        {
            Ok(s) => s,
            Err(e) => {
                let e = e.to_string();
                if attempt == 0 && use_fallback(model) && is_fallback_rejection(&e) {
                    NO_FALLBACK.with(|f| f.set(true));
                    continue;
                }
                return Err(e);
            }
        };
        let mut refusal = false;
        loop {
            if stop.get() {
                return Ok(false); // dropping the stream aborts the request
            }
            match stream.try_next().await.map_err(|e| e.to_string())? {
                Some(ev) => {
                    if let Some(t) = ev.text_delta() {
                        on_text(t);
                    }
                }
                None => break,
            }
        }
        if let Ok(msg) = stream.final_message().await {
            refusal = matches!(msg.stop_reason, Some(BetaStopReason::Refusal));
        }
        return Ok(refusal);
    }
    Err("the request failed".into())
}

async fn claude_json(
    key: &str,
    model: &str,
    system: &str,
    user: &str,
    schema: Value,
) -> Result<Value, String> {
    let client = claude_client(key)?;
    for attempt in 0..2 {
        let params = claude_params(model, system, user, Some(schema.clone()));
        match client.beta().messages().create(params).await {
            Ok(msg) => {
                if matches!(msg.stop_reason, Some(BetaStopReason::Refusal)) {
                    return Err("the model declined this request".into());
                }
                return net::parse_json_reply(&msg.text());
            }
            Err(e) => {
                let e = e.to_string();
                if attempt == 0 && use_fallback(model) && is_fallback_rejection(&e) {
                    NO_FALLBACK.with(|f| f.set(true));
                    continue;
                }
                return Err(e);
            }
        }
    }
    Err("the request failed".into())
}

// ---------------------------------------------------------------- OpenAI-compatible

fn oa_url(base: &str) -> String {
    let b = base.trim().trim_end_matches('/');
    let b = if b.is_empty() {
        "https://api.openai.com/v1"
    } else {
        b
    };
    format!("{b}/chat/completions")
}

fn bearer(key: &str) -> String {
    if key.trim().is_empty() {
        String::new()
    } else {
        format!("Bearer {}", key.trim())
    }
}

async fn oa_json(
    base: &str,
    model: &str,
    key: &str,
    system: &str,
    user: &str,
    schema: Value,
) -> Result<Value, String> {
    let system = format!(
        "{system}\n\nReply with one JSON object only, matching this JSON schema:\n{schema}"
    );
    let body = json!({
        "model": model, "temperature": 0.7, "response_format": {"type": "json_object"},
        "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}],
    });
    let out = net::post_json(&oa_url(base), &body, &[("authorization", bearer(key))]).await?;
    let text = out
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .ok_or("empty reply")?;
    net::parse_json_reply(text)
}

// ---------------------------------------------------------------- local steering server

/// The text the local base model continues: the notes, then the post so far. Returns the story
/// and how many words come before the draft (to shift word ranges and attention).
fn local_story(platform: Platform, context: &str, draft: &str) -> (String, usize) {
    let ctx: String = {
        let c = context.trim();
        let cs: Vec<char> = c.chars().collect();
        if cs.len() > 1500 {
            cs[cs.len() - 1500..].iter().collect()
        } else {
            c.to_string()
        }
    };
    let name = core::name_of(platform);
    let style = match platform {
        Platform::Linkedin => "short lines, plain words, one idea per line",
        Platform::Reel => "a spoken script, one short beat per line",
    };
    let header = if ctx.is_empty() {
        format!("{name} ({style}):\n\n")
    } else {
        format!("Notes:\n{ctx}\n\n{name} written from these notes ({style}):\n\n")
    };
    let off = core::tokenize_text(&header).len();
    (header + draft, off)
}

fn local_vectors(platform: Platform, context: &str, vectors: &[SVec]) -> Vec<Value> {
    let subject = core::guess_subject_of(context, "the founder");
    vectors
        .iter()
        .map(|v| {
            json!({
                "dim": v.dim, "pole": v.pole, "poles": v.poles, "strength": v.strength,
                "examples": poles::examples(platform, &v.dim, &v.poles, &subject),
            })
        })
        .collect()
}

// ---------------------------------------------------------------- JSON schemas

fn predict_schema() -> Value {
    json!({
        "type": "object",
        "properties": { "predictions": { "type": "array", "items": {
            "type": "object",
            "properties": { "text": {"type": "string"}, "p": {"type": "number"} },
            "required": ["text", "p"], "additionalProperties": false } } },
        "required": ["predictions"], "additionalProperties": false
    })
}

fn axes_schema() -> Value {
    json!({
        "type": "object",
        "properties": { "axes": { "type": "array", "items": {
            "type": "object",
            "properties": { "name": {"type": "string"}, "poles": {"type": "array", "items": {"type": "string"}} },
            "required": ["name", "poles"], "additionalProperties": false } } },
        "required": ["axes"], "additionalProperties": false
    })
}

fn scan_schema() -> Value {
    json!({
        "type": "object",
        "properties": { "matches": { "type": "array", "items": {
            "type": "object",
            "properties": { "vector": {"type": "integer"}, "sentence": {"type": "integer"}, "confidence": {"type": "number"} },
            "required": ["vector", "sentence", "confidence"], "additionalProperties": false } } },
        "required": ["matches"], "additionalProperties": false
    })
}
