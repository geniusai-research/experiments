//! The brief panel (Leptos): platform, context, LLM drop-down, post checks.

use std::cell::OnceCell;

use leptos::prelude::*;
use post_core::port::api::{self as core, Platform};

use crate::engine::Engine;
use crate::stage;

#[derive(Clone, Copy)]
pub struct Shell {
    pub platform: RwSignal<Platform>,
    pub context: RwSignal<String>,
    pub llm: RwSignal<String>,
    pub anthropic_key: RwSignal<String>,
    pub oa_base: RwSignal<String>,
    pub oa_model: RwSignal<String>,
    pub oa_key: RwSignal<String>,
    pub local_url: RwSignal<String>,
    pub draft: RwSignal<String>,
    pub busy: RwSignal<bool>,
    pub server: RwSignal<String>,
    pub help: RwSignal<bool>,
}

thread_local! {
    static SHELL: OnceCell<Shell> = const { OnceCell::new() };
}

pub fn shell() -> Shell {
    SHELL.with(|s| *s.get().expect("shell is mounted"))
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window().and_then(|w| w.local_storage().ok().flatten())
}

fn load(k: &str, default: &str) -> String {
    storage()
        .and_then(|s| s.get_item(k).ok().flatten())
        .unwrap_or_else(|| default.to_string())
}

fn save(k: &str, v: &str) {
    if let Some(s) = storage() {
        let _ = s.set_item(k, v);
    }
}

pub const MODELS: &[(&str, &str)] = &[
    ("demo", "Demo writer (offline, no key)"),
    ("claude-opus-5-5", "Claude Opus 5.5"),
    ("claude-sonnet-5-5", "Claude Sonnet 5.5"),
    ("claude-haiku-5-5", "Claude Haiku 5.5 (fastest)"),
    ("claude-fable-5-2", "Claude Fable 5.2 (most capable)"),
    ("openai", "OpenAI-compatible API"),
    ("local", "Local open model (real steering)"),
];

const SAMPLE: &str = "Brightdesk is a 9-person design studio run by Nora Patel. In March we replaced our weekly status meeting with a written Friday update: three bullets per person, posted by 4 pm. After 8 weeks, meeting time fell from 6 hours to 1 hour a week. Clients said updates got clearer. One designer said she finally had a full day each week for deep work. The hard part was the first month: people wrote too much.";

impl Shell {
    pub fn engine(&self) -> Engine {
        let llm = self.llm.get_untracked();
        match llm.as_str() {
            "openai" => Engine::OpenAi {
                base: self.oa_base.get_untracked(),
                model: self.oa_model.get_untracked(),
                key: self.oa_key.get_untracked(),
            },
            "local" => Engine::Local {
                url: self.local_url.get_untracked(),
            },
            m if m.starts_with("claude") => Engine::Claude {
                key: self.anthropic_key.get_untracked(),
                model: m.to_string(),
            },
            _ => Engine::Demo,
        }
    }

    pub fn engine_label(&self) -> String {
        match self.engine() {
            Engine::Local { .. } => {
                let s = self.server.get_untracked();
                if s.is_empty() {
                    "local (not connected)".into()
                } else {
                    format!("local · {s} · real steering")
                }
            }
            e => e.label(),
        }
    }
}

fn connect_local() {
    let sh = shell();
    let url = sh.local_url.get_untracked();
    sh.server.set(String::new());
    wasm_bindgen_futures::spawn_local(async move {
        match Engine::health(&url).await {
            Ok(h) => {
                let short = h.model.rsplit('/').next().unwrap_or(&h.model).to_string();
                stage::toast(
                    &format!(
                        "Connected: {} on {}. Steering layer {}.",
                        h.model, h.device, h.steer_layer
                    ),
                    false,
                );
                shell().server.set(short);
                stage::schedule_render();
            }
            Err(e) => stage::toast(
                &format!(
                    "No steering server at {url} ({e}). Start docs/vector-steering/server/steer_server.py."
                ),
                true,
            ),
        }
    });
}

fn engine_changed() {
    stage::reset_steering();
    if shell().llm.get_untracked() == "local" {
        connect_local();
    }
}

fn write_hook() {
    let sh = shell();
    let (eng, p, ctx) = (
        sh.engine(),
        sh.platform.get_untracked(),
        sh.context.get_untracked(),
    );
    stage::stop_generation();
    stage::toast("writing a hook…", false);
    wasm_bindgen_futures::spawn_local(async move {
        match eng.opening(p, &ctx).await {
            Ok(h) => stage::new_draft(&h),
            Err(e) => stage::toast(
                &format!("Model error: {}", e.chars().take(200).collect::<String>()),
                true,
            ),
        }
    });
}

fn copy_draft() {
    let text = shell().draft.get_untracked();
    if let Some(w) = web_sys::window() {
        let _ = w.navigator().clipboard().write_text(&text);
        stage::toast("copied the draft", false);
    }
}

#[component]
pub fn App() -> impl IntoView {
    let platform = if load("ps.platform", "linkedin") == "reel" {
        Platform::Reel
    } else {
        Platform::Linkedin
    };
    let sh = Shell {
        platform: RwSignal::new(platform),
        context: RwSignal::new(load("ps.context", SAMPLE)),
        llm: RwSignal::new(load("ps.llm", "demo")),
        anthropic_key: RwSignal::new(load("ps.anthropicKey", "")),
        oa_base: RwSignal::new(load("ps.oaBase", "https://api.openai.com/v1")),
        oa_model: RwSignal::new(load("ps.oaModel", "")),
        oa_key: RwSignal::new(load("ps.oaKey", "")),
        local_url: RwSignal::new(load("ps.localUrl", "http://localhost:8000")),
        draft: RwSignal::new(String::new()),
        busy: RwSignal::new(false),
        server: RwSignal::new(String::new()),
        help: RwSignal::new(load("ps.seenHelp", "") != "1"),
    };
    SHELL.with(|s| {
        let _ = s.set(sh);
    });
    save("ps.seenHelp", "1");

    let stats = Memo::new(move |_| core::stats_of(sh.platform.get(), &sh.draft.get()));
    let set_platform = move |p: Platform| {
        if sh.platform.get_untracked() != p {
            sh.platform.set(p);
            save("ps.platform", p.id());
            stage::reset_steering();
        }
    };
    let field = move |sig: RwSignal<String>, key: &'static str| {
        move |ev: leptos::ev::Event| {
            let v = event_target_value(&ev);
            save(key, &v);
            sig.set(v);
            // a new key, URL or model: fetch steering axes again from the new endpoint
            if key != "ps.context" {
                stage::reset_steering();
            }
        }
    };

    view! {
        <div id="top">
            <span class="title">"POST STEERING"</span>
            <span class="mode">{move || format!("· {} · {}", core::name_of(sh.platform.get()), { let _ = sh.llm.get(); let _ = sh.server.get(); sh.engine_label() })}</span>
            <button id="btnWrite" on:click=move |_| stage::write_button()>{move || if sh.busy.get() { "stop" } else { "write ↓" }}</button>
            <button on:click=move |_| copy_draft()>"copy"</button>
            <button on:click=move |_| sh.help.set(true)>"?"</button>
        </div>

        <aside id="brief">
            <h3>"1 · Platform"</h3>
            <div class="seg">
                <button class:on=move || sh.platform.get() == Platform::Linkedin on:click=move |_| set_platform(Platform::Linkedin)>"LinkedIn post"</button>
                <button class:on=move || sh.platform.get() == Platform::Reel on:click=move |_| set_platform(Platform::Reel)>"Instagram Reel"</button>
            </div>

            <h3>"2 · Context"</h3>
            <textarea id="ctx" rows="8" placeholder="Paste notes, an article, a transcript, or a few bullet points. The writer stays true to this."
                prop:value=move || sh.context.get() on:input=field(sh.context, "ps.context")></textarea>

            <h3>"3 · LLM"</h3>
            <select id="llm" prop:value=move || sh.llm.get() on:change=move |ev| {
                let v = event_target_value(&ev);
                save("ps.llm", &v);
                sh.llm.set(v);
                engine_changed();
            }>
                {MODELS.iter().map(|(id, name)| view! { <option value=*id selected=move || sh.llm.get() == *id>{*name}</option> }).collect_view()}
            </select>
            <Show when=move || sh.llm.get().starts_with("claude")>
                <label>"Anthropic API key"</label>
                <input type="password" autocomplete="off" placeholder="sk-ant-…" prop:value=move || sh.anthropic_key.get() on:change=field(sh.anthropic_key, "ps.anthropicKey")/>
                <p class="note">"Calls go from this page to api.anthropic.com through the official Anthropic Rust SDK (WebAssembly). The key stays in this browser. Use a key with a low spend limit."</p>
            </Show>
            <Show when=move || sh.llm.get() == "openai">
                <label>"Base URL"</label>
                <input placeholder="https://api.openai.com/v1" prop:value=move || sh.oa_base.get() on:change=field(sh.oa_base, "ps.oaBase")/>
                <label>"Model"</label>
                <input placeholder="model name, e.g. llama3.1" prop:value=move || sh.oa_model.get() on:change=field(sh.oa_model, "ps.oaModel")/>
                <label>"API key (empty for a local server)"</label>
                <input type="password" autocomplete="off" prop:value=move || sh.oa_key.get() on:change=field(sh.oa_key, "ps.oaKey")/>
                <p class="note">"Any /chat/completions endpoint that allows browser requests (CORS): OpenAI, Groq, OpenRouter, Ollama, LM Studio…"</p>
            </Show>
            <Show when=move || sh.llm.get() == "local">
                <label>"Steering server"</label>
                <input placeholder="http://localhost:8000" prop:value=move || sh.local_url.get() on:change=move |ev| {
                    let v = event_target_value(&ev);
                    save("ps.localUrl", &v);
                    sh.local_url.set(v);
                    connect_local();
                }/>
                <p class="note">{move || if sh.server.get().is_empty() {
                    "Run docs/vector-steering/server/steer_server.py. It steers the model's attention and activations directly.".to_string()
                } else {
                    format!("connected · {}", sh.server.get())
                }}</p>
            </Show>

            <div class="row">
                <button on:click=move |_| write_hook()>"write the hook"</button>
                <button on:click=move |_| stage::new_draft("")>"clear draft"</button>
            </div>

            <h3>"Post check"</h3>
            <div class="checks">
                {move || {
                    let s = stats.get();
                    let reel = sh.platform.get() == Platform::Reel;
                    let (val, lim, unit) = if reel { (s.seconds, s.limit as f64, "s") } else { (s.chars as f64, s.limit as f64, " chars") };
                    let pct = (val / lim * 100.0).min(100.0);
                    view! {
                        <div class="meter"><div class="fill" class:over=s.over style:width=format!("{pct:.0}%")></div></div>
                        <div class="kv"><span>{if reel { "spoken" } else { "length" }}</span><b>{format!("{val}{unit} / {lim}{unit}")}</b></div>
                        <div class="kv"><span>"words"</span><b>{s.words}</b></div>
                        <div class="kv"><span>{if reel { "spoken time" } else { "read time" }}</span><b>{format!("~{}s", s.seconds)}</b></div>
                        <div class="kv"><span>"hashtags"</span><b>{s.hashtags}</b></div>
                        <div class="hook"><span>{if reel { "first 3 seconds" } else { "before \"see more\"" }}</span><p>{if s.hook.is_empty() { "—".to_string() } else { s.hook.clone() }}</p></div>
                        <ul class="warn">{s.warnings.iter().map(|w| view! { <li>{w.clone()}</li> }).collect_view()}</ul>
                    }
                }}
            </div>
        </aside>

        <div id="stage">
            <div id="lnum"></div>
            <div id="rail"></div>
            <div id="ticks"></div>
            <div id="text"></div>
            <svg id="ov"></svg>
            <div id="labels"></div>
            <div id="knob" title="drag down: write · drag up: rewind · drag sideways or hold: steer"></div>
        </div>

        <div id="status"></div>
        <div id="toast"></div>

        <div class="modal" class:open=move || sh.help.get() on:pointerdown=move |ev| {
            use wasm_bindgen::JsCast;
            if ev.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()).is_some_and(|t| t.class_list().contains("modal")) { sh.help.set(false); }
        }>
            <div class="card">
                <h2>"POST STEERING"</h2>
                <p>"A live writer for LinkedIn posts and Instagram Reel scripts. The model writes. You steer it while it writes."</p>
                <ul>
                    <li><span class="hot">"Brief"</span>" (left): pick the platform, paste your context, pick the LLM."</li>
                    <li><span class="hot">"Knob"</span>" (the dot at the end of the draft)"
                        <ul>
                            <li>"Drag "<b>"down"</b>": the model writes until the text reaches your finger. An empty draft starts with its hook."</li>
                            <li>"Drag "<b>"up"</b>" onto a word: rewind to there. Write again for a fresh take."</li>
                            <li>"Drag "<b>"sideways"</b>" (or press and hold still): open the dial. "<b>"Ring 1"</b>": a task (next, hook, story, proof, cta… or beat, visual, caption for Reels) or a ◇ steering dimension. "<b>"Ring 2"</b>": the task's options with their probability, or a pole where distance = strength. "<b>"Beyond"</b>": add the option and keep writing."</li>
                            <li>"Tap: write a few more lines. Tap while writing: stop."</li>
                        </ul>
                    </li>
                    <li><span class="hot">"Left rail"</span>": how strongly each line connects to what comes next. Underlined words are the strongest links."</li>
                    <li><span class="hot">"Attention boxes"</span>": drag across words to box them; drag a box to move it; double-click to remove."</li>
                    <li><span class="hot">"Vectors"</span>" show on the right. After each passage, a scan links each vector to the line that realises it. Click a vector to remove it."</li>
                    <li>"Keys: "<kbd>"↓"</kbd>" / "<kbd>"space"</kbd>" write · "<kbd>"↑"</kbd>" rewind one line · "<kbd>"esc"</kbd>" stop."</li>
                </ul>
                <p>"LLMs: demo (offline), Claude (official Anthropic Rust SDK), any OpenAI-compatible API (prompt steering), or a local open model with real steering of its attention and activations."</p>
                <p class="note">"Built in Rust: the core is ported from a TypeScript reference and checked case by case with rust-anything; the UI is Leptos; everything runs as WebAssembly."</p>
                <div class="row"><button on:click=move |_| sh.help.set(false)>"start"</button></div>
            </div>
        </div>
    }
}

/// After mount: connect to the local server if it is the selected LLM.
pub fn boot() {
    if shell().llm.get_untracked() == "local" {
        connect_local();
    }
}
