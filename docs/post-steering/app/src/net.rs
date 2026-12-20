//! Small `fetch` helpers for the OpenAI-compatible and local engines.
//! (Claude calls go through the official Anthropic Rust SDK instead.)

use std::cell::Cell;
use std::rc::Rc;

use js_sys::{Reflect, Uint8Array};
use serde_json::Value;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AbortController, Headers, ReadableStreamDefaultReader, Request, RequestInit, Response,
};

fn js_err(e: JsValue) -> String {
    e.as_string()
        .or_else(|| {
            Reflect::get(&e, &"message".into())
                .ok()
                .and_then(|m| m.as_string())
        })
        .unwrap_or_else(|| "network error".into())
}

async fn send(
    url: &str,
    body: &Value,
    headers: &[(&str, String)],
    abort: Option<&AbortController>,
) -> Result<Response, String> {
    let h = Headers::new().map_err(js_err)?;
    h.set("content-type", "application/json").map_err(js_err)?;
    for (k, v) in headers {
        if !v.is_empty() {
            h.set(k, v).map_err(js_err)?;
        }
    }
    let init = RequestInit::new();
    init.set_method("POST");
    init.set_headers(&h);
    init.set_body(&JsValue::from_str(&body.to_string()));
    if let Some(a) = abort {
        init.set_signal(Some(&a.signal()));
    }
    let req = Request::new_with_str_and_init(url, &init).map_err(js_err)?;
    let window = web_sys::window().ok_or("no window")?;
    let resp: Response = JsFuture::from(window.fetch_with_request(&req))
        .await
        .map_err(js_err)?
        .unchecked_into();
    if !resp.ok() {
        let status = resp.status();
        let text = match resp.text() {
            Ok(p) => JsFuture::from(p)
                .await
                .ok()
                .and_then(|t| t.as_string())
                .unwrap_or_default(),
            Err(_) => String::new(),
        };
        let short: String = text.chars().take(300).collect();
        return Err(format!("HTTP {status}: {short}"));
    }
    Ok(resp)
}

pub async fn get_json(url: &str) -> Result<Value, String> {
    let window = web_sys::window().ok_or("no window")?;
    let resp: Response = JsFuture::from(window.fetch_with_str(url))
        .await
        .map_err(js_err)?
        .unchecked_into();
    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let text = JsFuture::from(resp.text().map_err(js_err)?)
        .await
        .map_err(js_err)?;
    serde_json::from_str(&text.as_string().unwrap_or_default()).map_err(|e| e.to_string())
}

pub async fn post_json(
    url: &str,
    body: &Value,
    headers: &[(&str, String)],
) -> Result<Value, String> {
    let resp = send(url, body, headers, None).await?;
    let text = JsFuture::from(resp.text().map_err(js_err)?)
        .await
        .map_err(js_err)?;
    serde_json::from_str(&text.as_string().unwrap_or_default()).map_err(|e| e.to_string())
}

/// POST and read a server-sent event stream. `on_event` gets each event's data; it returns false
/// to stop. `stop` aborts the request from outside.
pub async fn post_sse(
    url: &str,
    body: &Value,
    headers: &[(&str, String)],
    stop: Rc<Cell<bool>>,
    mut on_event: impl FnMut(&str) -> bool,
) -> Result<(), String> {
    let abort = AbortController::new().map_err(js_err)?;
    let resp = send(url, body, headers, Some(&abort)).await?;
    let stream = resp.body().ok_or("empty response")?;
    let reader: ReadableStreamDefaultReader = stream.get_reader().unchecked_into();
    let mut bytes: Vec<u8> = Vec::new();
    let mut buf = String::new();
    loop {
        if stop.get() {
            abort.abort();
            return Ok(());
        }
        let chunk = JsFuture::from(reader.read()).await.map_err(js_err)?;
        let done = Reflect::get(&chunk, &"done".into())
            .ok()
            .and_then(|d| d.as_bool())
            .unwrap_or(true);
        if let Ok(v) = Reflect::get(&chunk, &"value".into())
            && !v.is_undefined()
        {
            bytes.extend(Uint8Array::new(&v).to_vec());
            // decode the longest complete UTF-8 prefix; keep a split character for the next chunk
            let valid = match std::str::from_utf8(&bytes) {
                Ok(_) => bytes.len(),
                Err(e) => e.valid_up_to(),
            };
            buf.push_str(&String::from_utf8_lossy(&bytes[..valid]));
            bytes.drain(..valid);
            let out = post_core::port::api::sse_split_of(&buf);
            buf = out.rest;
            for ev in out.events {
                if !on_event(&ev) || stop.get() {
                    abort.abort();
                    return Ok(());
                }
            }
        }
        if done {
            if !buf.trim().is_empty() {
                let out = post_core::port::api::sse_split_of(&(buf.clone() + "\n\n"));
                for ev in out.events {
                    on_event(&ev);
                }
            }
            return Ok(());
        }
    }
}

/// The first JSON object in a model reply (some models wrap it in prose or a code fence).
pub fn parse_json_reply(text: &str) -> Result<Value, String> {
    if let Ok(v) = serde_json::from_str::<Value>(text.trim()) {
        return Ok(v);
    }
    let (Some(a), Some(b)) = (text.find('{'), text.rfind('}')) else {
        return Err("the model did not return JSON".into());
    };
    serde_json::from_str(&text[a..=b]).map_err(|e| format!("bad JSON from the model: {e}"))
}
