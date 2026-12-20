//! The writing stage: the draft, the attention rail, the knob and the steering dial.
//! A Rust port of `docs/vector-steering/app.js`, using the gated core for every pure step
//! (tokenizing, attention, dial geometry, prompts, demo writer).

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::f64::consts::PI;
use std::rc::Rc;

use gloo_timers::callback::Timeout;
use leptos::prelude::{GetUntracked, Set};
use post_core::port::api::{self as core, Attention, Axis, Platform, Pred, Range, Token};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{Element, HtmlElement, KeyboardEvent, PointerEvent};

use crate::engine::{ContReq, Engine, SVec};
use crate::ui::shell;

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Default)]
struct R {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

#[derive(Clone, Copy)]
struct Line {
    top: f64,
    h: f64,
    a: usize,
    b: usize,
}

#[derive(Clone)]
struct BoxR {
    id: u32,
    a: usize,
    b: usize,
}

#[derive(Clone)]
struct Real {
    vid: u32,
    a: usize,
    b: usize,
}

#[derive(Clone, PartialEq)]
enum Item {
    Predict(String),
    Steer(Axis),
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Knob,
    Scrub,
    Steer,
    Select,
    Move,
}

struct Gesture {
    kind: Kind,
    sx: f64,
    sy: f64,
    cx: f64,
    cy: f64,
    px: f64,
    py: f64,
    hold: Option<Timeout>,
    dwell: Option<Timeout>,
    pull: bool,
    stage: u8,
    hover: i64,
    item: Option<Item>,
    entry: Option<String>,
    pick: i64,
    go: bool,
    pole: usize,
    strength: f64,
    // boxes
    a: usize,
    b: usize,
    box_id: u32,
    grab: usize,
    moved: bool,
}

impl Gesture {
    fn new(kind: Kind) -> Self {
        Self {
            kind,
            sx: 0.0,
            sy: 0.0,
            cx: 0.0,
            cy: 0.0,
            px: 0.0,
            py: 0.0,
            hold: None,
            dwell: None,
            pull: false,
            stage: 0,
            hover: -1,
            item: None,
            entry: None,
            pick: -1,
            go: false,
            pole: 0,
            strength: 0.0,
            a: 0,
            b: 0,
            box_id: 0,
            grab: 0,
            moved: false,
        }
    }
}

struct Gen {
    stop: Rc<Cell<bool>>,
    chunk: Rc<Cell<bool>>,
    target_y: f64,
    t0: f64,
    words: usize,
    user_stopped: bool,
}

struct PredEntry {
    loading: bool,
    preds: Vec<Pred>,
    error: bool,
    t0: f64,
}

#[derive(Default)]
struct Stats {
    wps: f64,
    latency: f64,
    added: usize,
}

#[derive(Default)]
struct Stage {
    text: String,
    tokens: Vec<Token>,
    sentences: Vec<(usize, usize)>,
    rects: Vec<R>,
    lines: Vec<Line>,
    line_score: Vec<f64>,
    pins: Vec<usize>,
    boxes: Vec<BoxR>,
    vectors: Vec<SVec>,
    realized: Vec<Real>,
    axes: Option<Vec<Axis>>,
    axes_at: i64,
    axes_loading: bool,
    rendered: usize,
    born: Vec<f64>,
    ghost_after: Option<usize>,
    gesture: Option<Gesture>,
    writing: Option<Gen>,
    stats: Stats,
    next_id: u32,
    knob: (f64, f64),
    hover_vec: Option<u32>,
    model_attn: Option<Vec<f64>>,
    preds: HashMap<String, PredEntry>,
    r1: f64,
    ra: f64,
    demo_recent: Vec<f64>,
    labels: HashMap<u32, (f64, f64)>,
    raf: bool,
    attn_timer: Option<Timeout>,
    dial_timer: Option<gloo_timers::callback::Interval>,
    toast_timer: Option<Timeout>,
    seed: f64,
}

struct Els {
    stage: HtmlElement,
    text: HtmlElement,
    rail: Element,
    lnum: Element,
    ticks: Element,
    ov: Element,
    knob: HtmlElement,
    labels: Element,
    status: Element,
    toast: HtmlElement,
}

thread_local! {
    static ST: RefCell<Stage> = RefCell::new(Stage { r1: 112.0, ra: 210.0, axes_at: -1, next_id: 1, ..Default::default() });
    static EL: OnceCell<Els> = const { OnceCell::new() };
}

fn with<T>(f: impl FnOnce(&mut Stage) -> T) -> T {
    ST.with(|s| f(&mut s.borrow_mut()))
}

fn els<T>(f: impl FnOnce(&Els) -> T) -> T {
    EL.with(|e| f(e.get().expect("stage elements")))
}

fn now() -> f64 {
    web_sys::window()
        .and_then(|w| w.performance())
        .map_or(0.0, |p| p.now())
}

fn by_id(id: &str) -> Element {
    web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(id))
        .unwrap_or_else(|| panic!("#{id} missing"))
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn engine() -> Engine {
    shell().engine()
}

fn platform() -> Platform {
    shell().platform.get_untracked()
}

fn context() -> String {
    shell().context.get_untracked()
}

fn ends_sentence(text: &str) -> bool {
    let t = text
        .trim_end()
        .trim_end_matches(['"', '\'', '”', '’', ')', ']']);
    t.ends_with(['.', '!', '?', '…'])
}

// ------------------------------------------------------------------ text model

impl Stage {
    fn tokenize(&mut self) {
        self.tokens = core::tokenize_text(&self.text);
        self.sentences = core::sentences_of(&self.tokens)
            .iter()
            .map(|r| (r.a as usize, r.b as usize))
            .collect();
    }

    fn token_text(&self, a: usize, b: usize) -> String {
        self.tokens[a..=b.min(self.tokens.len() - 1)]
            .iter()
            .enumerate()
            .map(|(k, t)| {
                if a + k < b {
                    format!("{}{}", t.w, t.sp)
                } else {
                    t.w.clone()
                }
            })
            .collect()
    }

    /// Keep tokens `0..=i`.
    fn truncate_after(&mut self, i: Option<usize>) {
        match i {
            None => self.text.clear(),
            Some(i) => {
                let keep: String = self.tokens[..=i]
                    .iter()
                    .enumerate()
                    .map(|(k, t)| {
                        if k < i {
                            format!("{}{}", t.w, t.sp)
                        } else {
                            t.w.clone()
                        }
                    })
                    .collect();
                // keep leading whitespace the tokenizer skipped (none in practice)
                self.text = keep;
            }
        }
        self.tokenize();
        let n = self.tokens.len();
        self.boxes.retain(|b| b.b < n);
        self.realized.retain(|r| r.b < n);
        self.rendered = self.rendered.min(n);
        self.born.truncate(n);
        if let Some(m) = &mut self.model_attn {
            m.truncate(n);
        }
    }

    fn line_h(&self) -> f64 {
        self.lines.first().map_or(22.75, |l| l.h)
    }

    fn end_pos(&self, i: Option<usize>) -> (f64, f64) {
        let i = i.map(|i| i.min(self.rects.len().saturating_sub(1)));
        match i.and_then(|i| self.rects.get(i)) {
            Some(r) if !self.rects.is_empty() => (r.x + r.w + 8.0, r.y + r.h / 2.0),
            _ => els(|e| {
                let tr = e.text.get_bounding_client_rect();
                let sr = e.stage.get_bounding_client_rect();
                (tr.left() - sr.left() + 4.0, tr.top() - sr.top() + 11.0)
            }),
        }
    }

    fn last(&self) -> Option<usize> {
        self.tokens.len().checked_sub(1)
    }

    fn need_more(&self) -> bool {
        match &self.writing {
            None => false,
            Some(g) => self.end_pos(self.last()).1 < g.target_y - self.line_h() * 0.5,
        }
    }

    fn box_ranges(&self) -> Vec<(usize, usize)> {
        self.boxes.iter().map(|b| (b.a, b.b)).collect()
    }

    fn box_texts(&self) -> Vec<String> {
        self.boxes
            .iter()
            .filter(|b| b.b < self.tokens.len())
            .map(|b| self.token_text(b.a, b.b))
            .collect()
    }

    fn dial_items(&self) -> Vec<Item> {
        let p = platform();
        let axes = self.axes.clone().unwrap_or_else(|| core::axes_of(p));
        let mut out: Vec<Item> = core::tasks_of(p).into_iter().map(Item::Predict).collect();
        out.extend(core::dial_axes_of(&axes).into_iter().map(Item::Steer));
        out
    }

    fn pred_key(&self, task: &str) -> String {
        let bx: Vec<String> = self
            .boxes
            .iter()
            .map(|b| format!("{}-{}", b.a, b.b))
            .collect();
        let vs: Vec<String> = self
            .vectors
            .iter()
            .map(|v| format!("{}{:.2}", v.pole, v.strength))
            .collect();
        format!(
            "{task}|{}|{}|{}|{}",
            platform().id(),
            self.text.len(),
            bx.join(","),
            vs.join(",")
        )
    }
}

// ------------------------------------------------------------------ render

pub fn schedule_render() {
    let go = with(|s| {
        if s.raf {
            false
        } else {
            s.raf = true;
            true
        }
    });
    if !go {
        return;
    }
    let cb = Closure::once_into_js(move || {
        with(|s| s.raf = false);
        render();
    });
    if let Some(w) = web_sys::window() {
        let _ = w.request_animation_frame(cb.unchecked_ref());
    }
}

pub fn render() {
    with(|s| {
        s.tokenize();
        let n = s.tokens.len();
        let mut boxed = vec![false; n];
        let (mut bx_a, mut bx_b) = (vec![false; n], vec![false; n]);
        for b in &s.boxes {
            if b.a < n {
                boxed[b.a..=b.b.min(n - 1)]
                    .iter_mut()
                    .for_each(|x| *x = true);
            }
            if b.a < n {
                bx_a[b.a] = true;
            }
            if b.b < n {
                bx_b[b.b] = true;
            }
        }
        let mut real: Vec<Option<u32>> = vec![None; n];
        for r in &s.realized {
            if r.a < n {
                real[r.a..=r.b.min(n - 1)]
                    .iter_mut()
                    .for_each(|x| *x = Some(r.vid));
            }
        }
        let sel = s
            .gesture
            .as_ref()
            .filter(|g| g.kind == Kind::Select)
            .map(|g| (g.a.min(g.b), g.a.max(g.b)));
        let t = now();
        s.born.resize(n, t);
        let mut html = String::with_capacity(n * 40);
        for (i, tok) in s.tokens.iter().enumerate() {
            if i >= s.rendered {
                s.born[i] = t;
            }
            let age = t - s.born[i];
            let mut c = String::from("w");
            let mut style = String::new();
            if age < 450.0 {
                c.push_str(" in");
                style = format!(" style=\"animation-delay:-{}ms\"", age.round());
            }
            if s.ghost_after.is_some_and(|g| i > g) {
                c.push_str(" ghost");
            }
            if boxed[i] {
                c.push_str(" bx");
            }
            if bx_a[i] {
                c.push_str(" bx-a");
            }
            if bx_b[i] {
                c.push_str(" bx-b");
            }
            if sel.is_some_and(|(a, b)| i >= a && i <= b) {
                c.push_str(" sel");
            }
            if let Some(v) = real[i] {
                c.push_str(" real");
                if s.hover_vec == Some(v) {
                    c.push_str(" hl");
                }
            }
            html.push_str(&format!(
                "<span class=\"{c}\" data-i=\"{i}\"{style}>{}</span>{}",
                esc(&tok.w),
                esc(&tok.sp)
            ));
        }
        els(|e| e.text.set_inner_html(&html));
        s.rendered = n;
        measure(s);
        compute_attention(s);
        els(|e| {
            if let Ok(spans) = e.text.query_selector_all(".w") {
                for &i in &s.pins {
                    if let Some(el) = spans
                        .get(i as u32)
                        .and_then(|x| x.dyn_into::<Element>().ok())
                    {
                        let _ = el.class_list().add_1("pin");
                    }
                }
            }
        });
        draw_rail(s);
        place_knob(s);
        place_labels(s);
        draw_overlay(s);
        update_status(s);
    });
    let (text, busy) = with(|s| (s.text.clone(), s.writing.is_some()));
    let sh = shell();
    if sh.draft.get_untracked() != text {
        sh.draft.set(text);
    }
    if sh.busy.get_untracked() != busy {
        sh.busy.set(busy);
    }
}

fn measure(s: &mut Stage) {
    els(|e| {
        let sr = e.stage.get_bounding_client_rect();
        s.rects.clear();
        s.lines.clear();
        if let Ok(spans) = e.text.query_selector_all(".w") {
            for i in 0..spans.length() {
                let Some(el) = spans.get(i).and_then(|x| x.dyn_into::<Element>().ok()) else {
                    continue;
                };
                let r = el.get_bounding_client_rect();
                let y = r.top() - sr.top();
                s.rects.push(R {
                    x: r.left() - sr.left(),
                    y,
                    w: r.width(),
                    h: r.height(),
                });
                let i = i as usize;
                match s.lines.last_mut() {
                    Some(l) if (y - l.top).abs() <= 4.0 => l.b = i,
                    _ => s.lines.push(Line {
                        top: y,
                        h: r.height(),
                        a: i,
                        b: i,
                    }),
                }
            }
        }
        let _ =
            e.ov.set_attribute("width", &e.stage.scroll_width().to_string());
        let _ =
            e.ov.set_attribute("height", &e.stage.scroll_height().to_string());
    });
}

fn compute_attention(s: &mut Stage) {
    let lines: Vec<Range> = s
        .lines
        .iter()
        .map(|l| Range {
            a: l.a as f64,
            b: l.b as f64,
        })
        .collect();
    let boxes: Vec<Range> = s
        .boxes
        .iter()
        .map(|b| Range {
            a: b.a as f64,
            b: b.b as f64,
        })
        .collect();
    let att: Attention = match (&s.model_attn, engine().is_local()) {
        (Some(w), true) => core::model_attention_of(w, &s.tokens, &lines, &boxes),
        _ => {
            let poles: Vec<String> = s.vectors.iter().map(|v| v.pole.clone()).collect();
            core::text_attention_of(&s.tokens, &lines, &boxes, &poles)
        }
    };
    s.line_score = att.line_score;
    s.pins = att.pins;
}

fn line_of(s: &Stage, i: usize) -> Option<usize> {
    s.lines.iter().position(|l| i >= l.a && i <= l.b)
}

fn draw_rail(s: &Stage) {
    let mut boxed_lines = Vec::new();
    let mut pin_lines = Vec::new();
    for b in &s.boxes {
        for i in b.a..=b.b {
            if let Some(l) = line_of(s, i) {
                boxed_lines.push(l);
            }
        }
    }
    for &i in &s.pins {
        if let Some(l) = line_of(s, i) {
            pin_lines.push(l);
        }
    }
    let (mut rail, mut nums, mut ticks) = (String::new(), String::new(), String::new());
    for (k, l) in s.lines.iter().enumerate() {
        let filled = (s.line_score.get(k).copied().unwrap_or(0.0) * 10.0).round() as i64;
        let top = l.top + l.h / 2.0 - 5.0;
        let mut cells = String::new();
        for c in 0..10 {
            let on = c >= 10 - filled;
            let cls = if on {
                if boxed_lines.contains(&k) && c >= 7 {
                    "on box"
                } else {
                    "on"
                }
            } else {
                ""
            };
            cells.push_str(&format!("<i class=\"{cls}\"></i>"));
        }
        if pin_lines.contains(&k) || boxed_lines.contains(&k) {
            cells.push_str("<span class=\"pm\"></span>");
        }
        rail.push_str(&format!(
            "<div class=\"rl\" style=\"top:{top:.1}px\">{cells}</div>"
        ));
        if (k + 1) % 5 == 0 || k == 0 {
            nums.push_str(&format!(
                "<div class=\"ln\" style=\"top:{:.1}px\">{}</div>",
                l.top,
                k + 1
            ));
        }
    }
    for r in &s.realized {
        if let (Some(a), Some(b)) = (s.rects.get(r.a), s.rects.get(r.b)) {
            ticks.push_str(&format!(
                "<div class=\"tk\" style=\"top:{:.1}px;height:{:.1}px\"></div>",
                a.y + 3.0,
                b.y + b.h - a.y - 6.0
            ));
        }
    }
    els(|e| {
        e.rail.set_inner_html(&rail);
        e.lnum.set_inner_html(&nums);
        e.ticks.set_inner_html(&ticks);
    });
}

fn place_knob(s: &mut Stage) {
    let pulling = s
        .gesture
        .as_ref()
        .is_some_and(|g| g.kind == Kind::Scrub && g.pull);
    s.knob = if pulling {
        s.end_pos(s.last())
    } else {
        s.end_pos(s.ghost_after.or(s.last()))
    };
    els(|e| {
        let st = e.knob.style();
        let _ = st.set_property("left", &format!("{}px", s.knob.0));
        let _ = st.set_property("top", &format!("{}px", s.knob.1));
    });
}

// ------------------------------------------------------------------ overlay (svg)

fn pt(cx: f64, cy: f64, r: f64, a: f64) -> (f64, f64) {
    (cx + r * a.cos(), cy + r * a.sin())
}

fn arc(cx: f64, cy: f64, r: f64, a1: f64, a2: f64) -> String {
    let (x1, y1) = pt(cx, cy, r, a1);
    let (x2, y2) = pt(cx, cy, r, a2);
    let large = i32::from((a2 - a1).abs() > PI);
    let sweep = i32::from(a2 > a1);
    format!("M{x1:.1},{y1:.1} A{r},{r} 0 {large} {sweep} {x2:.1},{y2:.1}")
}

fn tag(x: f64, y: f64, label: &str, hot: bool, anchor: &str) -> String {
    if !hot {
        return format!(
            "<text x=\"{x:.1}\" y=\"{y:.1}\" text-anchor=\"{anchor}\" dominant-baseline=\"middle\">{}</text>",
            esc(label)
        );
    }
    let w = label.chars().count() as f64 * 6.4 + 10.0;
    let bx = match anchor {
        "middle" => x - w / 2.0,
        "end" => x - w,
        _ => x,
    };
    format!(
        "<rect x=\"{bx:.1}\" y=\"{:.1}\" width=\"{w:.1}\" height=\"16\" fill=\"#ff5a3c\"/><text class=\"hot\" x=\"{:.1}\" y=\"{y:.1}\" text-anchor=\"middle\" dominant-baseline=\"middle\">{}</text>",
        y - 8.0,
        bx + w / 2.0,
        esc(label)
    )
}

fn anchor_for(ang: f64) -> &'static str {
    if ang.cos() < -0.3 {
        "end"
    } else if ang.cos() > 0.3 {
        "start"
    } else {
        "middle"
    }
}

fn knob_svg(x: f64, y: f64, active: bool) -> String {
    let mut s = format!(
        "<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"7\" fill=\"#050505\" stroke=\"{}\" stroke-width=\"1\"/>",
        if active { "#ff5a3c" } else { "#9a9a9a" }
    );
    for (dx, dy) in [
        (-2.5, -2.5),
        (2.5, -2.5),
        (-2.5, 2.5),
        (2.5, 2.5),
        (0.0, 0.0),
    ] {
        s.push_str(&format!(
            "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"0.9\" fill=\"#bbb\"/>",
            x + dx,
            y + dy
        ));
    }
    s
}

fn draw_overlay(s: &Stage) {
    let (w, h) = els(|e| {
        (
            e.stage.scroll_width() as f64,
            e.stage.scroll_height() as f64,
        )
    });
    let (x, y) = s.knob;
    let mut o = String::new();
    o.push_str(&format!("<line x1=\"0\" y1=\"{y:.1}\" x2=\"{w}\" y2=\"{y:.1}\" stroke=\"rgba(255,60,40,.22)\" stroke-width=\".6\"/>"));
    o.push_str(&format!("<line x1=\"{x:.1}\" y1=\"0\" x2=\"{x:.1}\" y2=\"{h}\" stroke=\"rgba(255,60,40,.22)\" stroke-width=\".6\"/>"));
    for &i in &s.pins {
        if let Some(r) = s.rects.get(i) {
            o.push_str(&format!(
                "<line x1=\"{x:.1}\" y1=\"{y:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"rgba(200,200,200,.28)\" stroke-width=\".7\"/>",
                r.x + r.w / 2.0,
                r.y + r.h - 2.0
            ));
        }
    }
    for b in &s.boxes {
        if let (Some(r), Some(r2)) = (s.rects.get(b.a), s.rects.get(b.b)) {
            o.push_str(&format!(
                "<line x1=\"{x:.1}\" y1=\"{y:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"rgba(255,90,60,.55)\" stroke-width=\".8\"/>",
                (r.x + r2.x + r2.w) / 2.0,
                r.y + r.h - 2.0
            ));
        }
    }
    for r in &s.realized {
        let (Some(end), Some(&(lx, ly))) = (s.rects.get(r.b), s.labels.get(&r.vid)) else {
            continue;
        };
        let hot = s.hover_vec == Some(r.vid);
        o.push_str(&format!(
            "<path d=\"M{:.1},{ly:.1} C{:.1},{ly:.1} {:.1},{:.1} {:.1},{:.1}\" fill=\"none\" stroke=\"{}\" stroke-dasharray=\"2 3\" stroke-width=\".8\"/>",
            lx - 4.0,
            lx - 60.0,
            end.x + end.w + 40.0,
            end.y + end.h / 2.0,
            end.x + end.w + 2.0,
            end.y + end.h / 2.0,
            if hot { "#ff5a3c" } else { "rgba(200,200,200,.35)" }
        ));
    }
    if let Some(g) = &s.gesture {
        if g.kind == Kind::Scrub && g.pull {
            o.push_str(&format!("<line x1=\"{x:.1}\" y1=\"{y:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"#ff5a3c\" stroke-dasharray=\"3 3\" stroke-width=\".8\"/>", g.px, g.py));
            o.push_str(&format!(
                "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"3\" fill=\"#ff5a3c\"/>",
                g.px, g.py
            ));
            let lines = ((g.py - y) / s.line_h()).round().max(0.0);
            o.push_str(&format!(
                "<text x=\"{:.1}\" y=\"{:.1}\" dominant-baseline=\"middle\">+{lines} lines</text>",
                g.px + 10.0,
                g.py
            ));
        }
        if g.kind == Kind::Steer {
            o.push_str(&steer_svg(s, g));
        }
    }
    let active = s.writing.is_some()
        || s.gesture
            .as_ref()
            .is_some_and(|g| matches!(g.kind, Kind::Scrub | Kind::Steer));
    o.push_str(&knob_svg(x, y, active));
    els(|e| e.ov.set_inner_html(&o));
}

fn predict_svg(s: &Stage, g: &Gesture, task: &str) -> String {
    let (cx, cy, ra, r1) = (g.cx, g.cy, s.ra, s.r1);
    let mut o = format!(
        "<text x=\"{cx:.1}\" y=\"{:.1}\" text-anchor=\"middle\" style=\"font-size:10px;fill:#ff5a3c\">{}</text>",
        cy + r1 * 0.55,
        esc(task)
    );
    let entry = g.entry.as_ref().and_then(|k| s.preds.get(k));
    let ready = entry.is_some_and(|e| !e.loading && !e.preds.is_empty());
    if !ready {
        o.push_str(&format!(
            "<path d=\"{}\" fill=\"none\" stroke=\"#444\" stroke-dasharray=\"2 4\"/>",
            arc(cx, cy, ra, PI * 0.12, PI * 0.88)
        ));
        let msg = match entry {
            Some(e) if e.error => "prediction failed".to_string(),
            Some(e) if !e.loading => "no options came back".to_string(),
            Some(e) => format!(
                "the model is writing options… {:.0}s",
                (now() - e.t0) / 1000.0
            ),
            None => "the model is writing options…".to_string(),
        };
        o.push_str(&format!(
            "<text class=\"big\" x=\"{cx:.1}\" y=\"{:.1}\" text-anchor=\"middle\">{}</text>",
            cy + ra + 30.0,
            esc(&msg)
        ));
        return o;
    }
    let preds = &entry.map(|e| e.preds.clone()).unwrap_or_default();
    let n = preds.len() as f64;
    o.push_str(&format!(
        "<path d=\"{}\" fill=\"none\" stroke=\"#9a9a9a\"/>",
        arc(
            cx,
            cy,
            ra,
            core::pole_angle_of(n - 1.0, n) - 0.06,
            core::pole_angle_of(0.0, n) + 0.06
        )
    ));
    o.push_str(&format!(
        "<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-dasharray=\"3 4\"/>",
        arc(cx, cy, ra + 46.0, PI * 0.1, PI * 0.9),
        if g.go { "#ff5a3c" } else { "#333" }
    ));
    o.push_str(&format!(
        "<text x=\"{cx:.1}\" y=\"{:.1}\" text-anchor=\"middle\" style=\"font-size:9.5px;fill:{}\">{}</text>",
        cy + ra + 58.0,
        if g.go { "#ff5a3c" } else { "#555" },
        if g.go { "▸ add + keep writing" } else { "further out: add + keep writing" }
    ));
    for (i, p) in preds.iter().enumerate() {
        let ang = core::pole_angle_of(i as f64, n);
        let len = 4.0 + 18.0 * p.p.max(0.0).sqrt();
        let (x1, y1) = pt(cx, cy, ra - len / 2.0, ang);
        let (x2, y2) = pt(cx, cy, ra + len / 2.0, ang);
        let hot = g.pick == i as i64;
        o.push_str(&format!(
            "<line x1=\"{x1:.1}\" y1=\"{y1:.1}\" x2=\"{x2:.1}\" y2=\"{y2:.1}\" stroke=\"{}\" stroke-width=\"2\"/>",
            if hot { "#ff5a3c" } else { "#bbb" }
        ));
        let (lx, ly) = pt(cx, cy, ra + 22.0, ang);
        o.push_str(&tag(
            lx,
            ly,
            &format!(
                "{} {}%",
                core::clip_text(&p.text, 22.0),
                (p.p * 100.0).round()
            ),
            hot,
            anchor_for(ang),
        ));
    }
    o.push_str(&format!("<line x1=\"{cx:.1}\" y1=\"{cy:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"#ddd\" stroke-width=\".8\"/>", g.px, g.py));
    o.push_str(&format!(
        "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"5\" fill=\"#ff5a3c\"/>",
        g.px, g.py
    ));
    if g.pick >= 0
        && let Some(sel) = preds.get(g.pick as usize)
    {
        let lines: Vec<String> = core::wrap(&sel.text, 64.0).into_iter().take(3).collect();
        for (k, l) in lines.iter().enumerate() {
            o.push_str(&format!(
                "<text class=\"big\" x=\"{cx:.1}\" y=\"{:.1}\" text-anchor=\"middle\">{}</text>",
                cy + ra + 82.0 + k as f64 * 16.0,
                esc(l)
            ));
        }
        let e = engine();
        let src = if e.is_local() {
            "model probability"
        } else if e.is_demo() {
            "demo"
        } else {
            "model's estimate"
        };
        let what = if task == "hook" {
            "replace the hook"
        } else {
            "add it"
        };
        o.push_str(&format!(
            "<text x=\"{cx:.1}\" y=\"{:.1}\" text-anchor=\"middle\" style=\"font-size:9.5px;fill:#666\">{}% {src} · release: {what}{}</text>",
            cy + ra + 86.0 + lines.len() as f64 * 16.0,
            (sel.p * 100.0).round(),
            if g.go { " and keep writing" } else { " · drag further: + keep writing" }
        ));
    }
    o
}

fn steer_svg(s: &Stage, g: &Gesture) -> String {
    let (cx, cy, r1, ra) = (g.cx, g.cy, s.r1, s.ra);
    let list = s.dial_items();
    let mut o = String::new();
    if g.stage == 1 {
        let n = list.len() as f64;
        o.push_str(&format!(
            "<path d=\"{}\" fill=\"none\" stroke=\"#777\" stroke-dasharray=\"2 3\"/>",
            arc(
                cx,
                cy,
                r1,
                core::dim_angle_of(n - 1.0, n),
                core::dim_angle_of(0.0, n)
            )
        ));
        for (i, it) in list.iter().enumerate() {
            let ang = core::dim_angle_of(i as f64, n);
            let (ax, ay) = pt(cx, cy, r1 - 5.0, ang);
            let (bx, by) = pt(cx, cy, r1 + 5.0, ang);
            o.push_str(&format!("<line x1=\"{ax:.1}\" y1=\"{ay:.1}\" x2=\"{bx:.1}\" y2=\"{by:.1}\" stroke=\"#aaa\"/>"));
            let (lx, ly) = pt(cx, cy, r1 + 30.0, ang);
            let label = match it {
                Item::Predict(t) => t.clone(),
                Item::Steer(a) => format!("◇ {}", a.name),
            };
            o.push_str(&tag(lx, ly, &label, g.hover == i as i64, "middle"));
        }
        o.push_str(&format!("<line x1=\"{cx:.1}\" y1=\"{cy:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"#aaa\" stroke-dasharray=\"2 3\" stroke-width=\".8\"/>", g.px, g.py));
        o.push_str(&format!(
            "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"4\" fill=\"#ff5a3c\"/>",
            g.px, g.py
        ));
        let cap = match (g.hover >= 0).then(|| list.get(g.hover as usize)).flatten() {
            None if s.axes_loading => "reading the post…".to_string(),
            None => "pick a task · drag further for its options".to_string(),
            Some(Item::Predict(t)) => format!("{t}: {}", core::hint_of(t)),
            Some(Item::Steer(a)) => format!("{}: {}", a.name, a.poles.join(" · ")),
        };
        o.push_str(&format!(
            "<text class=\"big\" x=\"{cx:.1}\" y=\"{:.1}\" text-anchor=\"middle\">{}</text>",
            cy + r1 + 64.0,
            esc(&cap)
        ));
        return o;
    }
    match &g.item {
        Some(Item::Predict(task)) => o.push_str(&predict_svg(s, g, task)),
        Some(Item::Steer(ax)) => {
            let n = ax.poles.len() as f64;
            let a0 = core::pole_angle_of(n - 1.0, n) - 0.08;
            let a1 = core::pole_angle_of(0.0, n) + 0.08;
            for f in [0.25, 0.5, 0.75] {
                o.push_str(&format!(
                    "<path d=\"{}\" fill=\"none\" stroke=\"#2c2c2c\"/>",
                    arc(cx, cy, ra * f, PI * 0.62, PI * 0.9)
                ));
                let (tx, ty) = pt(cx, cy, ra * f, PI * 0.62);
                o.push_str(&format!(
                    "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" style=\"font-size:9px;fill:#555\">{}</text>",
                    tx - 8.0,
                    ty - 6.0,
                    f * 100.0
                ));
            }
            o.push_str(&format!(
                "<path d=\"{}\" fill=\"none\" stroke=\"#9a9a9a\" stroke-width=\"1\"/>",
                arc(cx, cy, ra, a0, a1)
            ));
            for a in [a0, a1] {
                let (x1, y1) = pt(cx, cy, ra - 6.0, a);
                let (x2, y2) = pt(cx, cy, ra + 6.0, a);
                o.push_str(&format!("<line x1=\"{x1:.1}\" y1=\"{y1:.1}\" x2=\"{x2:.1}\" y2=\"{y2:.1}\" stroke=\"#9a9a9a\"/>"));
            }
            let pa = core::pole_angle_of(g.pole as f64, n);
            if (pa - PI / 2.0).abs() > 0.01 {
                o.push_str(&format!(
                    "<path d=\"{}\" fill=\"none\" stroke=\"#ff5a3c\" stroke-width=\"2.5\"/>",
                    arc(cx, cy, ra, pa.min(PI / 2.0), pa.max(PI / 2.0))
                ));
            }
            for (i, p) in ax.poles.iter().enumerate() {
                let ang = core::pole_angle_of(i as f64, n);
                let (x1, y1) = pt(cx, cy, ra - 5.0, ang);
                let (x2, y2) = pt(cx, cy, ra + 5.0, ang);
                o.push_str(&format!("<line x1=\"{x1:.1}\" y1=\"{y1:.1}\" x2=\"{x2:.1}\" y2=\"{y2:.1}\" stroke=\"#bbb\"/>"));
                let (lx, ly) = pt(cx, cy, ra + 26.0, ang);
                o.push_str(&tag(lx, ly, p, g.pole == i, anchor_for(ang)));
            }
            o.push_str(&format!("<line x1=\"{cx:.1}\" y1=\"{cy:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"#ddd\" stroke-width=\".8\"/>", g.px, g.py));
            o.push_str(&format!(
                "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"5\" fill=\"#ff5a3c\"/>",
                g.px, g.py
            ));
            o.push_str(&format!(
                "<text class=\"big\" x=\"{cx:.1}\" y=\"{:.1}\" text-anchor=\"middle\">{}: <tspan fill=\"#ff5a3c\">{}</tspan> {}%</text>",
                cy + ra + 50.0,
                esc(&ax.name),
                esc(ax.poles.get(g.pole).map_or("", String::as_str)),
                (g.strength * 100.0).round()
            ));
        }
        None => {}
    }
    o
}

// ------------------------------------------------------------------ vector labels

fn place_labels(s: &mut Stage) {
    let (lx, base_y) = els(|e| {
        let tr = e.text.get_bounding_client_rect();
        let sr = e.stage.get_bounding_client_rect();
        let iw = web_sys::window()
            .and_then(|w| w.inner_width().ok())
            .and_then(|v| v.as_f64())
            .unwrap_or(1200.0);
        (
            (tr.right() - sr.left() + 34.0).min(iw - sr.left() - 190.0),
            s.knob.1,
        )
    });
    let nv = s.vectors.len();
    let mut items: Vec<(u32, f64)> = s
        .vectors
        .iter()
        .enumerate()
        .map(|(k, v)| {
            let r = s.realized.iter().rev().find(|r| r.vid == v.id);
            let y = match r.and_then(|r| s.rects.get(r.b)) {
                Some(rc) => rc.y + rc.h / 2.0,
                None => base_y - 20.0 - 24.0 * (nv - 1 - k) as f64,
            };
            (v.id, y)
        })
        .collect();
    items.sort_by(|a, b| a.1.total_cmp(&b.1));
    for k in 1..items.len() {
        if items[k].1 < items[k - 1].1 + 24.0 {
            items[k].1 = items[k - 1].1 + 24.0;
        }
    }
    s.labels.clear();
    let mut html = String::new();
    for (id, y) in items {
        let Some(v) = s.vectors.iter().find(|v| v.id == id) else {
            continue;
        };
        s.labels.insert(id, (lx, y));
        let deg = (v.strength * 360.0).round();
        html.push_str(&format!(
            "<div class=\"lab\" data-v=\"{id}\" style=\"left:{lx:.1}px;top:{y:.1}px\"><span class=\"dot\" style=\"background:conic-gradient(#ff5a3c {deg}deg,#2a2a2a {deg}deg)\"></span>{}: {} <span class=\"pct\">{}%</span><span class=\"x\">×</span></div>",
            esc(&v.dim),
            esc(&v.pole),
            (v.strength * 100.0).round()
        ));
    }
    els(|e| e.labels.set_inner_html(&html));
}

// ------------------------------------------------------------------ status, toast

fn update_status(s: &Stage) {
    let busy = s.writing.is_some();
    let e = engine();
    let attn = if e.is_local() && s.model_attn.is_some() {
        "model"
    } else {
        "est."
    };
    let label = if busy {
        "<b style='color:#ff5a3c'>writing</b>".to_string()
    } else {
        esc(&shell().engine_label())
    };
    let html = format!(
        "<span>» <b>{}</b> w/s</span><span>▾ <b>{}</b></span><span>¶ <b>{}</b>{}</span><span>box <b>{}</b></span><span>steer <b>{}</b></span><span>pin <b>{}</b></span><span>attn <b>{attn}</b></span><span>{label}</span>",
        if s.stats.wps > 0.0 {
            format!("{:.1}", s.stats.wps)
        } else {
            "–".into()
        },
        if s.stats.latency > 0.0 {
            format!("{}ms", s.stats.latency.round())
        } else {
            "–".into()
        },
        s.tokens.len(),
        if s.stats.added > 0 {
            format!("+{}", s.stats.added)
        } else {
            String::new()
        },
        s.boxes.len(),
        s.vectors.len(),
        s.pins.len(),
    );
    els(|el| el.status.set_inner_html(&html));
}

pub fn toast(msg: &str, err: bool) {
    els(|e| {
        e.toast.set_text_content(Some(msg));
        let _ = e.toast.set_attribute("class", if err { "err" } else { "" });
        let _ = e.toast.style().set_property("display", "block");
    });
    let t = Timeout::new(if err { 6000 } else { 3200 }, || {
        els(|e| {
            let _ = e.toast.style().set_property("display", "none");
        });
    });
    with(|s| s.toast_timer = Some(t));
}

fn api_error(e: &str) {
    let msg = if e.contains("401")
        || e.to_lowercase().contains("authentication")
        || e.to_lowercase().contains("api key")
    {
        "The API key was refused. Check it in the LLM settings.".to_string()
    } else if e.to_lowercase().contains("failed to fetch")
        || e.to_lowercase().contains("networkerror")
    {
        "Could not reach the model. Check the URL, the server, or CORS.".to_string()
    } else {
        format!("Model error: {}", e.chars().take(220).collect::<String>())
    };
    toast(&msg, true);
}

// ------------------------------------------------------------------ generation

pub fn start_generation(target_y: f64) {
    let started = with(|s| {
        if let Some(g) = &mut s.writing {
            g.target_y = g.target_y.max(target_y);
            return false;
        }
        s.writing = Some(Gen {
            stop: Rc::new(Cell::new(false)),
            chunk: Rc::new(Cell::new(false)),
            target_y,
            t0: now(),
            words: 0,
            user_stopped: false,
        });
        s.stats.added = 0;
        true
    });
    if started {
        schedule_render();
        wasm_bindgen_futures::spawn_local(gen_loop());
    }
}

pub fn stop_generation() {
    with(|s| {
        if let Some(g) = &mut s.writing {
            g.user_stopped = true;
            g.stop.set(true);
            g.chunk.set(true);
        }
    });
}

fn write_more() {
    let y = with(|s| s.end_pos(s.last()).1 + s.line_h() * 4.0);
    start_generation(y);
}

async fn gen_loop() {
    let eng = engine();
    let (plat, ctx) = (platform(), context());
    let (stop, start_word) = with(|s| {
        (
            s.writing
                .as_ref()
                .map(|g| g.stop.clone())
                .unwrap_or_default(),
            s.tokens.len(),
        )
    });
    // An empty draft starts with its hook.
    if with(|s| s.text.trim().is_empty()) && !stop.get() {
        match eng.opening(plat, &ctx).await {
            Ok(h) if !h.is_empty() => {
                with(|s| {
                    s.text = h;
                    s.tokenize();
                    s.rendered = 0;
                });
                render();
            }
            Ok(_) => {}
            Err(e) => {
                api_error(&e);
                with(|s| s.writing = None);
                render();
                return;
            }
        }
    }
    let mut realized_demo: Vec<Real> = Vec::new();
    loop {
        if stop.get() {
            break;
        }
        let (need, pulling) = with(|s| (s.need_more(), s.gesture.as_ref().is_some_and(|g| g.pull)));
        if !need {
            if pulling {
                gloo_timers::future::TimeoutFuture::new(80).await;
                continue;
            }
            break;
        }
        let chunk = Rc::new(Cell::new(false));
        let req = with(|s| {
            if let Some(g) = &mut s.writing {
                g.chunk = chunk.clone();
            }
            let lines_left = ((s.writing.as_ref().map_or(0.0, |g| g.target_y)
                - s.end_pos(s.last()).1)
                / s.line_h())
            .max(1.0);
            let words = (lines_left * 10.0 + 10.0).round().clamp(25.0, 180.0);
            let trimmed = s.text.trim_end().to_string();
            s.text = trimmed;
            s.seed += 1.0;
            ContReq {
                platform: plat,
                context: ctx.clone(),
                draft: s.text.clone(),
                words,
                boxes: s.box_texts(),
                box_ranges: s.box_ranges(),
                vectors: s.vectors.clone(),
                recent: s.demo_recent.clone(),
                seed: s.seed * 7919.0 + now().floor(),
            }
        });
        let chunk_start = with(|s| s.tokens.len());
        let t0 = now();
        let mut got_first = false;
        let chunk2 = chunk.clone();
        let res = eng
            .continue_draft(
                &req,
                chunk.clone(),
                |piece: &str| {
                    if chunk2.get() {
                        return;
                    }
                    let stop_now = with(|s| {
                        let mut piece = piece.to_string();
                        if !got_first {
                            got_first = true;
                            s.stats.latency = now() - t0;
                            if s.text.is_empty() {
                                piece = piece.trim_start().to_string();
                            } else if !s.text.ends_with(char::is_whitespace)
                                && piece.starts_with(|c: char| {
                                    c.is_ascii_alphanumeric() || "\"“'(#".contains(c)
                                })
                            {
                                piece = format!(" {piece}");
                            }
                        }
                        let before = s.tokens.len();
                        s.text.push_str(&piece);
                        s.tokenize();
                        let added = s.tokens.len().saturating_sub(before);
                        if let Some(g) = &mut s.writing {
                            g.words += added;
                            s.stats.added = s.tokens.len().saturating_sub(start_word);
                            s.stats.wps = g.words as f64 / ((now() - g.t0) / 1000.0).max(0.2);
                        }
                        let past =
                            s.end_pos(s.last()).1 - s.writing.as_ref().map_or(0.0, |g| g.target_y);
                        !s.need_more() && (ends_sentence(&s.text) || past > s.line_h() * 4.0)
                    });
                    schedule_render();
                    follow_knob();
                    if stop_now {
                        chunk2.set(true);
                    }
                },
                |w: Vec<f64>| {
                    with(|s| s.model_attn = Some(w));
                    schedule_render();
                },
            )
            .await;
        match res {
            Ok(out) => {
                with(|s| {
                    if eng.is_demo() {
                        s.demo_recent = out.recent.clone();
                        let sents: Vec<(usize, usize)> = s
                            .sentences
                            .iter()
                            .copied()
                            .filter(|(_, b)| *b >= chunk_start)
                            .collect();
                        for r in &out.realized {
                            if let (Some(&(a, b)), Some(v)) =
                                (sents.get(r.sentence), req.vectors.get(r.vec))
                            {
                                realized_demo.push(Real {
                                    vid: v.id,
                                    a: a.max(chunk_start),
                                    b,
                                });
                            }
                        }
                    }
                });
                if out.refusal {
                    toast("The model declined to continue this draft.", true);
                    break;
                }
            }
            Err(e) => {
                api_error(&e);
                break;
            }
        }
        // a chunk that produced nothing would loop forever
        if with(|s| s.tokens.len()) == chunk_start {
            break;
        }
    }
    let had_vectors = with(|s| {
        let user_stopped = s.writing.as_ref().is_some_and(|g| g.user_stopped);
        // An automatic stop can cut a line short: drop the fragment if the passage has a full line.
        if let Some(&(a, _)) = s.sentences.last()
            && !user_stopped
            && a > start_word
            && !ends_sentence(&s.text)
            && !s.text.ends_with('\n')
        {
            s.truncate_after(Some(a - 1));
        }
        s.text = s.text.trim_end().to_string();
        s.writing = None;
        !s.vectors.is_empty() && s.tokens.len() > start_word
    });
    render();
    if had_vectors {
        run_scan(start_word, realized_demo).await;
    }
    prefetch_axes(false);
    refresh_attention();
}

fn follow_knob() {
    if with(|s| s.gesture.is_some()) {
        return; // never scroll under a held pointer: it would move the pull target
    }
    let ky = with(|s| s.end_pos(s.last()).1) + els(|e| e.stage.get_bounding_client_rect().top());
    if let Some(w) = web_sys::window() {
        let ih = w
            .inner_height()
            .ok()
            .and_then(|v| v.as_f64())
            .unwrap_or(800.0);
        if ky > ih - 220.0 {
            w.scroll_by_with_x_and_y(0.0, ky - (ih - 220.0));
        }
    }
}

async fn run_scan(start_word: usize, demo: Vec<Real>) {
    let (new_sents, base_sents, lines, vectors, draft) = with(|s| {
        let new: Vec<(usize, usize)> = s
            .sentences
            .iter()
            .filter(|(_, b)| *b >= start_word)
            .map(|&(a, b)| (a.max(start_word), b))
            .collect();
        let base: Vec<(usize, usize)> = s
            .sentences
            .iter()
            .copied()
            .filter(|(_, b)| *b < start_word)
            .collect();
        let base = base[base.len().saturating_sub(12)..].to_vec();
        let lines: Vec<String> = new.iter().map(|&(a, b)| s.token_text(a, b)).collect();
        (new, base, lines, s.vectors.clone(), s.text.clone())
    });
    if new_sents.is_empty() {
        return;
    }
    let eng = engine();
    let mut found: Vec<Real> = Vec::new();
    let mut zs: Vec<String> = Vec::new();
    if eng.is_demo() {
        for v in &vectors {
            if let Some(r) = demo.iter().rev().find(|r| r.vid == v.id) {
                found.push(r.clone());
            }
        }
    } else {
        match eng
            .scan(
                platform(),
                &context(),
                &draft,
                &lines,
                &new_sents,
                &base_sents,
                &vectors,
            )
            .await
        {
            Ok(ms) => {
                for m in ms {
                    let ok = if eng.is_local() {
                        m.z.unwrap_or(0.0) >= 1.0
                    } else {
                        m.confidence >= 0.35
                    };
                    if let (true, Some(&(a, b)), Some(v)) =
                        (ok, new_sents.get(m.sentence), vectors.get(m.vector))
                    {
                        found.push(Real { vid: v.id, a, b });
                        if let Some(z) = m.z {
                            zs.push(format!("{} z={z:.2}", v.pole));
                        }
                    }
                }
            }
            Err(e) => {
                api_error(&e);
                return;
            }
        }
    }
    let nv = vectors.len();
    let changed = with(|s| {
        if s.tokens.len() < start_word || s.text != draft {
            return false; // rewound or edited meanwhile
        }
        s.realized.retain(|r| !found.iter().any(|f| f.vid == r.vid));
        let n = s.tokens.len();
        s.realized.extend(found.iter().filter(|f| f.b < n).cloned());
        true
    });
    if !changed {
        return;
    }
    if !found.is_empty() {
        let extra = if zs.is_empty() {
            String::new()
        } else {
            format!(" · {}", zs.join(", "))
        };
        toast(
            &format!(
                "scan: {} of {nv} vector{} realised{extra}",
                found.len(),
                if nv > 1 { "s" } else { "" }
            ),
            false,
        );
    } else if eng.is_local() {
        toast(
            "scan: no line moved clearly along the vectors (z < 1)",
            false,
        );
    }
    schedule_render();
}

pub fn prefetch_axes(force: bool) {
    let go = with(|s| {
        if s.axes_loading
            || (!force && s.axes.is_some() && (s.tokens.len() as i64 - s.axes_at).abs() < 40)
        {
            return false;
        }
        s.axes_loading = true;
        true
    });
    if !go {
        return;
    }
    wasm_bindgen_futures::spawn_local(async move {
        let draft = with(|s| s.text.clone());
        let res = engine().axes(platform(), &context(), &draft).await;
        with(|s| {
            s.axes_loading = false;
            match res {
                Ok(a) => {
                    s.axes = Some(a);
                    s.axes_at = s.tokens.len() as i64;
                }
                Err(_) => s.axes = Some(core::axes_of(platform())),
            }
            if s.gesture.as_ref().is_some_and(|g| g.kind == Kind::Steer) {
                draw_overlay(s);
            }
        });
    });
}

fn fetch_preds(task: &str) -> String {
    let (key, start, req) = with(|s| {
        let key = s.pred_key(task);
        if s.preds.contains_key(&key) {
            return (key, false, None);
        }
        s.preds.insert(
            key.clone(),
            PredEntry {
                loading: true,
                preds: vec![],
                error: false,
                t0: now(),
            },
        );
        let req = (
            s.text.trim_end().to_string(),
            s.box_texts(),
            s.box_ranges(),
            s.vectors.clone(),
        );
        (key, true, Some(req))
    });
    if start && let Some((draft, boxes, ranges, vectors)) = req {
        let (k, task) = (key.clone(), task.to_string());
        wasm_bindgen_futures::spawn_local(async move {
            let res = engine()
                .predict(
                    platform(),
                    &context(),
                    &draft,
                    &task,
                    &boxes,
                    &ranges,
                    &vectors,
                )
                .await;
            let err = res.as_ref().err().cloned();
            with(|s| {
                if let Some(e) = s.preds.get_mut(&k) {
                    e.loading = false;
                    match res {
                        Ok(p) => e.preds = p.into_iter().take(5).collect(),
                        Err(_) => e.error = true,
                    }
                }
                if s.gesture.as_ref().is_some_and(|g| g.kind == Kind::Steer) {
                    draw_overlay(s);
                }
            });
            if let Some(e) = err {
                api_error(&e);
            }
        });
    }
    key
}

pub fn refresh_attention() {
    if !engine().is_local() || with(|s| s.writing.is_some()) {
        return;
    }
    let t = Timeout::new(150, || {
        wasm_bindgen_futures::spawn_local(async {
            let (draft, ranges) = with(|s| (s.text.trim_end().to_string(), s.box_ranges()));
            match engine()
                .analyze(platform(), &context(), &draft, &ranges)
                .await
            {
                Ok(Some(w)) => {
                    with(|s| s.model_attn = Some(w));
                    schedule_render();
                }
                Ok(None) => {}
                Err(e) => api_error(&e),
            }
        });
    });
    with(|s| s.attn_timer = Some(t));
}

// ------------------------------------------------------------------ actions from the shell

/// Start a new draft: the given text (may be empty), no boxes, no vectors.
pub fn new_draft(text: &str) {
    stop_generation();
    with(|s| {
        s.text = text.trim().to_string();
        s.boxes.clear();
        s.vectors.clear();
        s.realized.clear();
        s.axes = None;
        s.axes_at = -1;
        s.stats = Stats::default();
        s.rendered = 0;
        s.born.clear();
        s.model_attn = None;
        s.preds.clear();
        s.demo_recent.clear();
    });
    render();
    refresh_attention();
    prefetch_axes(true);
}

/// The platform or the engine changed: steering axes and predictions no longer apply.
pub fn reset_steering() {
    stop_generation();
    with(|s| {
        s.vectors.clear();
        s.realized.clear();
        s.axes = None;
        s.preds.clear();
        s.model_attn = None;
    });
    schedule_render();
    prefetch_axes(true);
    refresh_attention();
}

pub fn write_button() {
    if with(|s| s.writing.is_some()) {
        stop_generation();
    } else {
        write_more();
    }
}

// ------------------------------------------------------------------ pointer helpers

fn stage_point(ev: &PointerEvent) -> (f64, f64) {
    let sr = els(|e| e.stage.get_bounding_client_rect());
    (
        ev.client_x() as f64 - sr.left(),
        ev.client_y() as f64 - sr.top(),
    )
}

fn token_at(s: &Stage, p: (f64, f64)) -> Option<usize> {
    let first = s.lines.first()?;
    let l = s
        .lines
        .iter()
        .find(|l| p.1 >= l.top - 2.0 && p.1 <= l.top + l.h + 2.0)
        .copied()
        .unwrap_or(if p.1 < first.top {
            *first
        } else {
            *s.lines.last()?
        });
    let mut best = l.a;
    let mut bd = f64::INFINITY;
    for i in l.a..=l.b {
        let Some(r) = s.rects.get(i) else { continue };
        let d = if p.0 < r.x {
            r.x - p.0
        } else if p.0 > r.x + r.w {
            p.0 - r.x - r.w
        } else {
            0.0
        };
        if d < bd {
            bd = d;
            best = i;
        }
    }
    Some(best)
}

// ------------------------------------------------------------------ knob gestures

fn knob_down(ev: PointerEvent) {
    ev.prevent_default();
    els(|e| {
        let _ = e.knob.set_pointer_capture(ev.pointer_id());
    });
    let p = stage_point(&ev);
    let hold = Timeout::new(450, || {
        if with(|s| s.gesture.as_ref().is_some_and(|g| g.kind == Kind::Knob)) {
            begin_steer();
        }
    });
    with(|s| {
        let mut g = Gesture::new(Kind::Knob);
        (g.sx, g.sy, g.px, g.py) = (p.0, p.1, p.0, p.1);
        (g.cx, g.cy) = s.knob;
        g.hold = Some(hold);
        s.gesture = Some(g);
    });
    prefetch_axes(false);
}

fn begin_steer() {
    let was_writing = with(|s| s.writing.is_some());
    if was_writing {
        stop_generation();
    }
    let iw = web_sys::window()
        .and_then(|w| w.inner_width().ok())
        .and_then(|v| v.as_f64())
        .unwrap_or(1200.0);
    let timer = gloo_timers::callback::Interval::new(500, || {
        with(|s| {
            if s.gesture.as_ref().is_some_and(|g| g.kind == Kind::Steer) {
                draw_overlay(s);
            }
        });
    });
    with(|s| {
        s.ra = 210.0_f64.min(iw * 0.38);
        s.r1 = 112.0_f64.min(s.ra * 0.53);
        s.dial_timer = Some(timer);
        if let Some(g) = &mut s.gesture {
            g.hold = None;
            g.kind = Kind::Steer;
            g.stage = 1;
            g.hover = -1;
        }
        draw_overlay(s);
    });
}

fn knob_move(ev: PointerEvent) {
    let p = stage_point(&ev);
    let kind = with(|s| {
        let g = s.gesture.as_mut()?;
        g.px = p.0;
        g.py = p.1;
        let (dx, dy) = (p.0 - g.sx, p.1 - g.sy);
        if g.kind == Kind::Knob && dx.hypot(dy) > 8.0 {
            g.hold = None;
            if dx.abs() > dy.abs() * 1.2 {
                return Some(Kind::Steer);
            }
            g.kind = Kind::Scrub;
        }
        Some(g.kind)
    });
    match kind {
        Some(Kind::Steer) => {
            if with(|s| s.gesture.as_ref().is_some_and(|g| g.stage == 0)) {
                begin_steer();
            }
            steer_move(p);
        }
        Some(Kind::Scrub) => scrub_move(p),
        _ => {}
    }
}

fn scrub_move(p: (f64, f64)) {
    let pull = with(|s| {
        let end_y = s.end_pos(s.last()).1;
        if p.1 > end_y + s.line_h() * 0.8 {
            s.ghost_after = None;
            if let Some(g) = &mut s.gesture {
                g.pull = true;
            }
            if let Some(g) = &mut s.writing {
                g.target_y = p.1;
            }
            true
        } else {
            if let Some(g) = &mut s.gesture {
                g.pull = false;
            }
            let i = token_at(s, p);
            s.ghost_after = match (i, s.last()) {
                (Some(i), Some(last)) if i < last => Some(i),
                _ => None,
            };
            false
        }
    });
    if pull {
        start_generation(p.1);
    } else {
        stop_generation();
    }
    schedule_render();
}

fn steer_move(p: (f64, f64)) {
    let mut want_preds: Option<String> = None;
    let mut dwell_task: Option<String> = None;
    with(|s| {
        let list = s.dial_items();
        let (r1, ra) = (s.r1, s.ra);
        let Some(g) = s.gesture.as_mut() else { return };
        let (dx, dy) = (p.0 - g.cx, p.1 - g.cy);
        let d = dx.hypot(dy);
        let a = core::pointer_angle_of(dx, dy);
        if g.stage == 1 {
            let best = if d > 24.0 {
                core::dial_pick_of(a, list.len() as f64, true) as i64
            } else {
                -1
            };
            if best != g.hover {
                g.hover = best;
                g.dwell = None;
                if best >= 0
                    && let Some(Item::Predict(t)) = list.get(best as usize)
                {
                    dwell_task = Some(t.clone());
                }
            }
            if d > r1 + 22.0 && g.hover >= 0 {
                g.stage = 2;
                g.item = list.get(g.hover as usize).cloned();
                if let Some(Item::Predict(t)) = &g.item {
                    want_preds = Some(t.clone());
                }
            }
        }
        if g.stage == 2 {
            match g.item.clone() {
                Some(Item::Predict(_)) => {
                    let n = g
                        .entry
                        .as_ref()
                        .and_then(|k| s.preds.get(k))
                        .map_or(0, |e| e.preds.len());
                    g.pick = core::dial_pick_of(a, n as f64, false) as i64;
                    g.go = d > ra + 40.0;
                }
                Some(Item::Steer(ax)) => {
                    g.pole = core::dial_pick_of(a, ax.poles.len() as f64, false).max(0.0) as usize;
                    g.strength = (d / ra).clamp(0.05, 1.0);
                }
                None => {}
            }
        }
    });
    if let Some(task) = dwell_task {
        // start sampling once the pointer rests on a task (not for every task it passes over)
        let t = Timeout::new(250, move || {
            fetch_preds(&task);
        });
        with(|s| {
            if let Some(g) = &mut s.gesture {
                g.dwell = Some(t);
            }
        });
    }
    if let Some(task) = want_preds {
        let key = fetch_preds(&task);
        with(|s| {
            if let Some(g) = &mut s.gesture {
                g.entry = Some(key);
            }
        });
    }
    with(|s| draw_overlay(s));
}

fn knob_up(_ev: PointerEvent) {
    let Some(g) = with(|s| {
        s.dial_timer = None;
        s.gesture.take()
    }) else {
        return;
    };
    match g.kind {
        Kind::Knob => write_button(),
        Kind::Scrub => {
            let ghost = with(|s| s.ghost_after.take());
            if let Some(i) = ghost {
                stop_generation();
                with(|s| {
                    s.truncate_after(Some(i));
                    s.stats.added = 0;
                    s.preds.clear();
                });
                refresh_attention();
            } else if g.pull {
                with(|s| {
                    if let Some(wr) = &mut s.writing {
                        wr.target_y = g.py;
                    }
                });
            }
        }
        Kind::Steer => {
            let far = (g.px - g.cx).hypot(g.py - g.cy);
            match (&g.item, g.stage) {
                (Some(Item::Predict(task)), 2) => {
                    // the options may have arrived after the pointer stopped: pick from where it is now
                    let a = core::pointer_angle_of(g.px - g.cx, g.py - g.cy);
                    let preds = with(|s| {
                        g.entry
                            .as_ref()
                            .and_then(|k| s.preds.get(k))
                            .map(|e| e.preds.clone())
                            .unwrap_or_default()
                    });
                    let pick = if g.pick >= 0 {
                        g.pick
                    } else {
                        core::dial_pick_of(a, preds.len() as f64, false) as i64
                    };
                    let sel = if pick >= 0 {
                        preds.get(pick as usize).cloned()
                    } else {
                        None
                    };
                    if let (Some(sel), true) = (sel, far > with(|s| s.r1)) {
                        add_prediction(task, &sel);
                        if g.go {
                            render();
                            write_more();
                            return;
                        }
                    }
                }
                (Some(Item::Steer(ax)), 2) if far > 18.0 => {
                    with(|s| {
                        s.vectors.retain(|v| v.dim != ax.name);
                        let ids: Vec<u32> = s.vectors.iter().map(|v| v.id).collect();
                        s.realized.retain(|r| ids.contains(&r.vid));
                        let id = s.next_id;
                        s.next_id += 1;
                        s.vectors.push(SVec {
                            id,
                            dim: ax.name.clone(),
                            pole: ax.poles.get(g.pole).cloned().unwrap_or_default(),
                            strength: g.strength,
                            poles: ax.poles.clone(),
                        });
                        s.preds.clear();
                    });
                }
                _ => {}
            }
        }
        _ => {}
    }
    render();
}

fn add_prediction(task: &str, sel: &Pred) {
    let piece = sel.text.trim().to_string();
    with(|s| {
        if task == "hook" {
            // a new hook replaces the first line
            let rest = s
                .text
                .find('\n')
                .map(|i| s.text[i..].to_string())
                .unwrap_or_default();
            s.text = format!("{piece}{rest}");
            s.rendered = 0;
        } else {
            let t = s.text.trim_end().to_string();
            let sep = if t.is_empty() || piece.starts_with([',', '.', ';', ':', '!', '?']) {
                ""
            } else if platform() == Platform::Reel || piece.starts_with('[') {
                "\n"
            } else {
                " "
            };
            s.text = format!("{t}{sep}{piece}");
        }
        s.tokenize();
        s.stats.added = 0;
        s.preds.clear();
    });
    toast(
        &format!("added an option ({}%)", (sel.p * 100.0).round()),
        false,
    );
    refresh_attention();
}

fn cancel_gesture() {
    with(|s| {
        s.gesture = None;
        s.ghost_after = None;
        s.dial_timer = None;
    });
    render();
}

// ------------------------------------------------------------------ attention boxes

fn word_index(ev: &PointerEvent) -> Option<usize> {
    let t: Element = ev.target()?.dyn_into().ok()?;
    let w = t.closest(".w").ok()??;
    w.get_attribute("data-i")?.parse().ok()
}

fn text_down(ev: PointerEvent) {
    let Some(i) = word_index(&ev) else { return };
    if with(|s| s.writing.is_some()) {
        return;
    }
    ev.prevent_default();
    els(|e| {
        let _ = e.text.set_pointer_capture(ev.pointer_id());
    });
    with(|s| {
        let g = match s.boxes.iter().find(|b| i >= b.a && i <= b.b) {
            Some(b) => {
                let mut g = Gesture::new(Kind::Move);
                g.box_id = b.id;
                g.grab = i - b.a;
                g
            }
            None => {
                let mut g = Gesture::new(Kind::Select);
                g.a = i;
                g.b = i;
                g
            }
        };
        s.gesture = Some(g);
    });
    schedule_render();
}

fn text_move(ev: PointerEvent) {
    let p = stage_point(&ev);
    let changed = with(|s| {
        let Some(kind) = s.gesture.as_ref().map(|g| g.kind) else {
            return false;
        };
        if !matches!(kind, Kind::Select | Kind::Move) {
            return false;
        }
        let Some(i) = token_at(s, p) else {
            return false;
        };
        let n = s.tokens.len();
        let g = s.gesture.as_mut().expect("gesture");
        if kind == Kind::Select {
            if i != g.b {
                g.b = i;
                return true;
            }
            return false;
        }
        let (id, grab) = (g.box_id, g.grab);
        let Some(b) = s.boxes.iter_mut().find(|b| b.id == id) else {
            return false;
        };
        let len = b.b - b.a;
        let a = (i as i64 - grab as i64).clamp(0, (n - 1 - len) as i64) as usize;
        if a != b.a {
            b.a = a;
            b.b = a + len;
            if let Some(g) = &mut s.gesture {
                g.moved = true;
            }
            return true;
        }
        false
    });
    if changed {
        schedule_render();
    }
}

fn text_up(_ev: PointerEvent) {
    let Some(g) = with(|s| {
        s.gesture
            .take_if(|g| matches!(g.kind, Kind::Select | Kind::Move))
    }) else {
        return;
    };
    let mut refresh = g.moved;
    if g.kind == Kind::Select {
        let (a, b) = (g.a.min(g.b), g.a.max(g.b));
        if b - a <= 8 {
            with(|s| {
                s.boxes.retain(|x| x.b < a || x.a > b);
                let id = s.next_id;
                s.next_id += 1;
                s.boxes.push(BoxR { id, a, b });
                if s.boxes.len() > 6 {
                    s.boxes.remove(0);
                }
                s.preds.clear();
            });
            refresh = true;
        } else {
            toast("Box up to 9 words at a time.", false);
        }
    }
    render();
    if refresh {
        refresh_attention();
    }
}

fn remove_box_at(i: usize) -> bool {
    let removed = with(|s| {
        let n = s.boxes.len();
        s.boxes.retain(|b| !(i >= b.a && i <= b.b));
        s.preds.clear();
        s.boxes.len() != n
    });
    if removed {
        render();
        refresh_attention();
    }
    removed
}

// ------------------------------------------------------------------ keyboard

fn key_down(ev: KeyboardEvent) {
    // typing in the brief or the settings must not steer the stage
    if let Some(t) = ev.target().and_then(|t| t.dyn_into::<Element>().ok()) {
        let tag = t.tag_name().to_lowercase();
        if matches!(tag.as_str(), "input" | "textarea" | "select") {
            return;
        }
    }
    match ev.key().as_str() {
        "ArrowDown" | " " => {
            ev.prevent_default();
            write_more();
        }
        "ArrowUp" => {
            ev.prevent_default();
            stop_generation();
            with(|s| {
                let n = s.sentences.len();
                if n >= 2 {
                    let prev = s.sentences[n - 2].1;
                    s.truncate_after(Some(prev));
                    s.stats.added = 0;
                } else if n == 1 {
                    s.truncate_after(None);
                }
                s.preds.clear();
            });
            render();
        }
        "Escape" => {
            cancel_gesture();
            stop_generation();
        }
        _ => {}
    }
}

// ------------------------------------------------------------------ wiring

fn listen<E: JsCast + wasm_bindgen::convert::FromWasmAbi + 'static>(
    target: &web_sys::EventTarget,
    name: &str,
    f: impl FnMut(E) + 'static,
) {
    let c = Closure::<dyn FnMut(E)>::new(f);
    let _ = target.add_event_listener_with_callback(name, c.as_ref().unchecked_ref());
    c.forget();
}

pub fn init() {
    let html = |id: &str| by_id(id).dyn_into::<HtmlElement>().expect("html element");
    EL.with(|e| {
        let _ = e.set(Els {
            stage: html("stage"),
            text: html("text"),
            rail: by_id("rail"),
            lnum: by_id("lnum"),
            ticks: by_id("ticks"),
            ov: by_id("ov"),
            knob: html("knob"),
            labels: by_id("labels"),
            status: by_id("status"),
            toast: html("toast"),
        });
    });
    let knob: web_sys::EventTarget = els(|e| e.knob.clone().into());
    listen(&knob, "pointerdown", knob_down);
    listen(&knob, "pointermove", knob_move);
    listen(&knob, "pointerup", knob_up);
    listen(&knob, "pointercancel", |_: PointerEvent| cancel_gesture());
    let text: web_sys::EventTarget = els(|e| e.text.clone().into());
    listen(&text, "pointerdown", text_down);
    listen(&text, "pointermove", text_move);
    listen(&text, "pointerup", text_up);
    listen(&text, "dblclick", |ev: web_sys::MouseEvent| {
        if let Some(i) = ev
            .target()
            .and_then(|t| t.dyn_into::<Element>().ok())
            .and_then(|t| t.closest(".w").ok().flatten())
            .and_then(|w| w.get_attribute("data-i"))
            .and_then(|i| i.parse().ok())
        {
            remove_box_at(i);
        }
    });
    listen(&text, "contextmenu", |ev: web_sys::MouseEvent| {
        if let Some(i) = ev
            .target()
            .and_then(|t| t.dyn_into::<Element>().ok())
            .and_then(|t| t.closest(".w").ok().flatten())
            .and_then(|w| w.get_attribute("data-i"))
            .and_then(|i| i.parse::<usize>().ok())
            && with(|s| s.boxes.iter().any(|b| i >= b.a && i <= b.b))
        {
            ev.prevent_default();
            remove_box_at(i);
        }
    });
    let labels: web_sys::EventTarget = els(|e| e.labels.clone().into());
    let lab_id = |ev: &web_sys::MouseEvent| -> Option<u32> {
        let t: Element = ev.target()?.dyn_into().ok()?;
        t.closest(".lab")
            .ok()??
            .get_attribute("data-v")?
            .parse()
            .ok()
    };
    listen(&labels, "click", move |ev: web_sys::MouseEvent| {
        if let Some(id) = lab_id(&ev) {
            with(|s| {
                s.vectors.retain(|v| v.id != id);
                s.realized.retain(|r| r.vid != id);
                s.hover_vec = None;
                s.preds.clear();
            });
            render();
        }
    });
    listen(&labels, "mouseover", move |ev: web_sys::MouseEvent| {
        let id = lab_id(&ev);
        if with(|s| std::mem::replace(&mut s.hover_vec, id)) != id {
            schedule_render();
        }
    });
    listen(&labels, "mouseout", |_: web_sys::MouseEvent| {
        if with(|s| s.hover_vec.take()).is_some() {
            schedule_render();
        }
    });
    if let Some(w) = web_sys::window() {
        let wt: web_sys::EventTarget = w.into();
        listen(&wt, "keydown", key_down);
        listen(&wt, "resize", |_: web_sys::Event| schedule_render());
    }
    render();
    prefetch_axes(true);
}

/// Debug hook for tests: the current draft and counts.
pub fn snapshot() -> String {
    with(|s| {
        serde_json::json!({
            "text": s.text, "words": s.tokens.len(), "boxes": s.boxes.len(), "vectors": s.vectors.len(),
            "realized": s.realized.len(), "writing": s.writing.is_some(),
        })
        .to_string()
    })
}
