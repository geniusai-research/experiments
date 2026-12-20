//! Post Steering: a live, steerable writer for LinkedIn posts and Instagram Reel scripts.
//! All Rust, compiled to WebAssembly: Leptos for the panel, a ported stage for the instrument,
//! and the rust-anything-gated core (`post-core`) for every pure step.

mod engine;
mod net;
mod poles;
mod stage;
mod ui;

use wasm_bindgen::prelude::*;

#[wasm_bindgen(start)]
pub fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(ui::App);
    stage::init();
    ui::boot();
}

/// For browser tests: the draft and a few counts, as JSON.
#[wasm_bindgen(js_name = psSnapshot)]
pub fn ps_snapshot() -> String {
    stage::snapshot()
}
