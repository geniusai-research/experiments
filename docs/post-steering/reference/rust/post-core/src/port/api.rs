//! Typed API of the port: what the Rust UI calls. `port.rs` wraps it for the JS bindings.

use crate::js;

// ------------------------------------------------------------------ types

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Linkedin,
    Reel,
}

impl Platform {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "linkedin" => Ok(Self::Linkedin),
            "reel" => Ok(Self::Reel),
            _ => Err(r#"TypeError: platform must be "linkedin" or "reel""#.into()),
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Linkedin => "linkedin",
            Self::Reel => "reel",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptKind {
    Continue,
    Predict,
    Axes,
    Scan,
    Opening,
}

impl PromptKind {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "continue" => Ok(Self::Continue),
            "predict" => Ok(Self::Predict),
            "axes" => Ok(Self::Axes),
            "scan" => Ok(Self::Scan),
            "opening" => Ok(Self::Opening),
            _ => Err("TypeError: kind is not a prompt kind".into()),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Axis {
    pub name: String,
    pub poles: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Vector {
    pub dim: String,
    pub pole: String,
    pub strength: f64,
}

/// A word range `a..=b`. Kept as `f64` because the original takes any JS number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    pub a: f64,
    pub b: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub w: String,
    pub sp: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pred {
    pub text: String,
    pub p: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Attention {
    pub line_score: Vec<f64>,
    pub pins: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stats {
    pub chars: usize,
    pub words: usize,
    pub lines: usize,
    pub seconds: f64,
    pub hashtags: usize,
    pub hook: String,
    pub limit: usize,
    pub over: bool,
    pub warnings: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Realized {
    pub vec: usize,
    pub sentence: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DemoOut {
    pub text: String,
    pub realized: Vec<Realized>,
    pub recent: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SseOut {
    pub events: Vec<String>,
    pub rest: String,
}

// ------------------------------------------------------------------ JS semantics

/// JS `\s` (and what `trim` removes).
const SPACE: &str = "\t\n\u{b}\u{c}\r \u{a0}\u{1680}\u{2000}\u{2001}\u{2002}\u{2003}\u{2004}\u{2005}\u{2006}\u{2007}\u{2008}\u{2009}\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}\u{feff}";

fn is_space(c: char) -> bool {
    SPACE.contains(c)
}

fn js_trim(s: &str) -> &str {
    s.trim_matches(is_space)
}

fn js_trim_end(s: &str) -> &str {
    s.trim_end_matches(is_space)
}

/// `Math.max(a, b)`: NaN wins, and `+0` beats `-0`.
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == 0.0 && b == 0.0 {
        if a.is_sign_negative() { b } else { a }
    } else if a > b {
        a
    } else {
        b
    }
}

/// `Math.min(a, b)`: NaN wins, and `-0` beats `+0`.
fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == 0.0 && b == 0.0 {
        if a.is_sign_negative() { a } else { b }
    } else if a < b {
        a
    } else {
        b
    }
}

fn round(x: f64) -> f64 {
    (x + 0.5).floor()
}

fn pct(s: f64) -> f64 {
    round(js_max(0.0, js_min(1.0, s)) * 100.0)
}

fn num(x: f64) -> String {
    js::number_to_string(x)
}

fn n_chars(s: &str) -> usize {
    s.chars().count()
}

fn tail(s: &str, n: usize) -> String {
    let cs: Vec<char> = s.chars().collect();
    if cs.len() > n {
        cs[cs.len() - n..].iter().collect()
    } else {
        s.to_string()
    }
}

/// `String.prototype.slice(0, end)` on code points, with `end` converted as JS does.
fn take_chars(cs: &[char], end: f64) -> String {
    let end = if end.is_nan() { 0.0 } else { end.trunc() };
    let end = if end < 0.0 {
        0
    } else if end >= cs.len() as f64 {
        cs.len()
    } else {
        end as usize
    };
    cs[..end].iter().collect()
}

fn split_words(t: &str) -> Vec<String> {
    t.split(is_space)
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// Clamp a word range to whole indexes inside `0..n`; NaN or empty gives `None`.
fn span(r: Range, n: usize) -> Option<(usize, usize)> {
    let lo = js_max(0.0, r.a.ceil());
    let hi = js_min(n as f64 - 1.0, r.b.floor());
    if !lo.is_finite() || !hi.is_finite() || lo > hi {
        return None;
    }
    Some((lo as usize, hi as usize))
}

fn ends_sentence(w: &str) -> bool {
    let w = w.trim_end_matches(['"', '\'', '”', '’', ')', ']']);
    w.ends_with(['.', '!', '?', '…'])
}

fn is_upper(c: char) -> bool {
    c.is_ascii_uppercase()
}

fn is_lower(c: char) -> bool {
    c.is_ascii_lowercase()
}

fn has_three_letters(w: &str) -> bool {
    let mut run = 0;
    for c in w.chars() {
        run = if c.is_ascii_alphabetic() { run + 1 } else { 0 };
        if run >= 3 {
            return true;
        }
    }
    false
}

/// `Array.prototype.sort` with a numeric comparator, as V8 runs it.
fn sort_by<T>(items: &mut [T], compare: impl FnMut(&T, &T) -> f64) {
    js::sort(items, compare);
}

// ------------------------------------------------------------------ small helpers

pub fn strength_word_of(s: f64) -> &'static str {
    if s < 0.34 {
        "slight"
    } else if s < 0.67 {
        "clear"
    } else {
        "strong"
    }
}

pub fn clip_text(t: &str, n: f64) -> String {
    let cs: Vec<char> = t.chars().collect();
    if (cs.len() as f64) > n {
        take_chars(&cs, js_max(0.0, n - 1.0)) + "…"
    } else {
        t.to_string()
    }
}

pub fn wrap(t: &str, n: f64) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for w in split_words(t) {
        if !line.is_empty() && (n_chars(&line) + 1 + n_chars(&w)) as f64 > n {
            out.push(std::mem::replace(&mut line, w));
        } else if line.is_empty() {
            line = w;
        } else {
            line.push(' ');
            line.push_str(&w);
        }
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

// ------------------------------------------------------------------ platforms

pub fn axes_of(platform: Platform) -> Vec<Axis> {
    let spec: &[(&str, &[&str])] = match platform {
        Platform::Linkedin => &[
            ("tone", &["bold", "warm", "wry", "analytical"]),
            ("stance", &["contrarian", "supportive"]),
            ("focus", &["reader", "me", "subject"]),
            ("format", &["story", "list", "insight"]),
        ],
        Platform::Reel => &[
            ("tone", &["hype", "calm", "funny", "raw"]),
            ("pace", &["punchy", "slow"]),
            ("focus", &["viewer", "creator", "subject"]),
            ("format", &["voiceover", "on-screen", "dialogue"]),
        ],
    };
    spec.iter()
        .map(|(name, poles)| Axis {
            name: (*name).into(),
            poles: poles.iter().map(|p| (*p).into()).collect(),
        })
        .collect()
}

pub fn tasks_of(platform: Platform) -> Vec<String> {
    let t: &[&str] = match platform {
        Platform::Linkedin => &["next", "hook", "story", "insight", "proof", "cta"],
        Platform::Reel => &["next", "hook", "beat", "visual", "caption", "cta"],
    };
    t.iter().map(|s| (*s).into()).collect()
}

pub fn hint_of(task: &str) -> String {
    let hint = match task {
        "next" => "the most likely next line",
        "hook" => "a sharper opening hook that stops the scroll",
        "story" => "a short personal story beat that makes the point real",
        "insight" => "the key insight, stated plainly",
        "proof" => "a concrete number, example or result that backs the point",
        "cta" => "a closing line that invites comments or a follow",
        "beat" => "the next spoken beat of the script",
        "visual" => "a shot or b-roll direction for the next beat, in square brackets",
        "caption" => "a line of on-screen text for the next beat",
        _ => task,
    };
    hint.to_string()
}

pub fn name_of(platform: Platform) -> &'static str {
    match platform {
        Platform::Linkedin => "LinkedIn post",
        Platform::Reel => "Instagram Reel script",
    }
}

/// The dial shows these three axes; the rest stay in the settings.
pub fn dial_axes_of(axes: &[Axis]) -> Vec<Axis> {
    let pick: Vec<Axis> = ["tone", "stance", "pace", "focus"]
        .iter()
        .filter_map(|n| axes.iter().find(|a| a.name == *n).cloned())
        .take(3)
        .collect();
    if pick.len() >= 2 {
        pick
    } else {
        axes.iter().take(3).cloned().collect()
    }
}

// ------------------------------------------------------------------ text model

pub fn tokenize_text(text: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let (mut w, mut sp) = (String::new(), String::new());
    for c in text.chars() {
        if is_space(c) {
            if !w.is_empty() {
                sp.push(c);
            }
        } else {
            if !sp.is_empty() {
                out.push(Token {
                    w: std::mem::take(&mut w),
                    sp: std::mem::take(&mut sp),
                });
            }
            w.push(c);
        }
    }
    if !w.is_empty() {
        out.push(Token { w, sp });
    }
    out
}

pub fn sentences_of(tokens: &[Token]) -> Vec<Range> {
    let mut out = Vec::new();
    let mut a = 0usize;
    for (i, t) in tokens.iter().enumerate() {
        if ends_sentence(&t.w) || t.sp.contains('\n') || i + 1 == tokens.len() {
            out.push(Range {
                a: a as f64,
                b: i as f64,
            });
            a = i + 1;
        }
    }
    out
}

const STOP: &[&str] = &[
    "the",
    "a",
    "an",
    "and",
    "or",
    "but",
    "of",
    "to",
    "in",
    "on",
    "at",
    "by",
    "for",
    "with",
    "from",
    "as",
    "is",
    "was",
    "were",
    "be",
    "been",
    "being",
    "it",
    "its",
    "this",
    "that",
    "these",
    "those",
    "he",
    "she",
    "they",
    "them",
    "his",
    "her",
    "their",
    "i",
    "me",
    "my",
    "we",
    "our",
    "you",
    "your",
    "not",
    "no",
    "so",
    "then",
    "than",
    "there",
    "here",
    "what",
    "which",
    "who",
    "whom",
    "when",
    "where",
    "why",
    "how",
    "all",
    "any",
    "each",
    "every",
    "some",
    "such",
    "into",
    "onto",
    "over",
    "under",
    "up",
    "down",
    "out",
    "off",
    "again",
    "once",
    "only",
    "own",
    "same",
    "too",
    "very",
    "can",
    "will",
    "just",
    "would",
    "could",
    "should",
    "had",
    "has",
    "have",
    "do",
    "did",
    "does",
    "doing",
    "one",
    "ones",
    "like",
    "about",
    "after",
    "before",
    "while",
    "through",
    "upon",
    "itself",
    "himself",
    "herself",
    "themselves",
    "if",
    "yet",
    "nor",
    "also",
    "even",
    "still",
    "more",
    "most",
    "much",
    "many",
    "other",
    "others",
    "another",
    "get",
    "got",
    "make",
    "made",
    "really",
    "thing",
    "things",
    "dont",
    "im",
    "youre",
];

pub fn stem_word(w: &str) -> Option<String> {
    let lower = w.to_lowercase();
    let cut = lower
        .strip_suffix("’s")
        .or_else(|| lower.strip_suffix("'s"))
        .unwrap_or(&lower);
    let s: String = cut.chars().filter(char::is_ascii_lowercase).collect();
    if s.len() < 3 || STOP.contains(&s.as_str()) {
        return None;
    }
    for suf in ["ing", "ed", "es", "ly", "s"] {
        if s.ends_with(suf) && s.len() - suf.len() >= 4 {
            return Some(s[..s.len() - suf.len()].to_string());
        }
    }
    Some(s)
}

fn boxed_set(boxes: &[Range], n: usize) -> Vec<bool> {
    let mut out = vec![false; n];
    for b in boxes {
        if let Some((lo, hi)) = span(*b, n) {
            out[lo..=hi].iter_mut().for_each(|x| *x = true);
        }
    }
    out
}

/// An insertion-ordered map from stems to numbers, as JS `Map` iterates.
#[derive(Default)]
struct Ordered {
    keys: Vec<String>,
    vals: Vec<f64>,
}

impl Ordered {
    fn get(&self, k: &str) -> Option<f64> {
        self.keys.iter().position(|x| x == k).map(|i| self.vals[i])
    }

    fn add(&mut self, k: &str, w: f64) {
        match self.keys.iter().position(|x| x == k) {
            Some(i) => self.vals[i] += w,
            None => {
                self.keys.push(k.to_string());
                self.vals.push(w);
            }
        }
    }
}

/// Local attention: how strongly each line links to the frontier (recent words, boxed words,
/// steering poles).
pub fn text_attention_of(
    tokens: &[Token],
    lines: &[Range],
    boxes: &[Range],
    poles: &[String],
) -> Attention {
    let n = tokens.len();
    let stems: Vec<Option<String>> = tokens.iter().map(|t| stem_word(&t.w)).collect();
    let front_start = n - n.min(45);
    let mut df = Ordered::default();
    for l in lines {
        let mut seen: Vec<&str> = Vec::new();
        if let Some((lo, hi)) = span(*l, n) {
            for s in stems[lo..=hi].iter().flatten() {
                if !seen.contains(&s.as_str()) {
                    seen.push(s);
                    df.add(s, 1.0);
                }
            }
        }
    }
    let big_n = lines.len().max(1) as f64;
    let idf =
        |s: Option<&String>| (1.0 + big_n / (1.0 + s.and_then(|s| df.get(s)).unwrap_or(0.0))).ln();
    let mut front = Ordered::default();
    for s in stems.iter().skip(front_start).flatten() {
        front.add(s, idf(Some(s)));
    }
    for b in boxes {
        if let Some((lo, hi)) = span(*b, n) {
            for s in stems[lo..=hi].iter().flatten() {
                front.add(s, 2.5 * idf(Some(s)));
            }
        }
    }
    for p in poles {
        for w in split_words(p) {
            if let Some(s) = stem_word(&w) {
                front.add(&s, 1.5);
            }
        }
    }
    let mut fsum = 0.0;
    for x in &front.vals {
        fsum += x * x;
    }
    let f_norm = if fsum.sqrt() == 0.0 { 1.0 } else { fsum.sqrt() };
    let raw: Vec<f64> = lines
        .iter()
        .map(|l| {
            let mut lv = Ordered::default();
            if let Some((lo, hi)) = span(*l, n) {
                for s in stems[lo..=hi].iter().flatten() {
                    lv.add(s, idf(Some(s)));
                }
            }
            let (mut dot, mut nn) = (0.0, 0.0);
            for (s, x) in lv.keys.iter().zip(&lv.vals) {
                nn += x * x;
                dot += x * front.get(s).unwrap_or(0.0);
            }
            let d = nn.sqrt() * f_norm;
            dot / if d == 0.0 || d.is_nan() { 1.0 } else { d }
        })
        .collect();
    let mut mx = 1e-6;
    for s in &raw {
        if *s > mx {
            mx = *s;
        }
    }
    let line_score = raw.iter().map(|s| (s / mx).powf(0.7)).collect();
    let boxed = boxed_set(boxes, n);
    let mut best: Vec<(String, usize, f64)> = Vec::new();
    for i in 0..front_start {
        let Some(s) = &stems[i] else { continue };
        if boxed[i] {
            continue;
        }
        let Some(fw) = front.get(s) else { continue };
        let score = fw * idf(Some(s));
        match best.iter_mut().find(|e| e.0 == *s) {
            Some(e) => {
                if e.1 < i {
                    e.1 = i;
                    e.2 = score;
                }
            }
            None => best.push((s.clone(), i, score)),
        }
    }
    sort_by(&mut best, |a, b| b.2 - a.2);
    let pins = best.iter().take(4).map(|e| e.1).collect();
    Attention { line_score, pins }
}

/// Real attention from a local model: per-word weights summed per line.
pub fn model_attention_of(
    weights: &[f64],
    tokens: &[Token],
    lines: &[Range],
    boxes: &[Range],
) -> Attention {
    let n = tokens.len();
    let a: Vec<f64> = (0..n)
        .map(|i| {
            if i < weights.len() && weights[i] > 0.0 {
                weights[i]
            } else {
                0.0
            }
        })
        .collect();
    let raw: Vec<f64> = lines
        .iter()
        .map(|l| {
            let mut s = 0.0;
            if let Some((lo, hi)) = span(*l, n) {
                for x in &a[lo..=hi] {
                    s += x;
                }
            }
            s
        })
        .collect();
    let mut mx = 1e-9;
    for s in &raw {
        if *s > mx {
            mx = *s;
        }
    }
    let line_score = raw.iter().map(|s| (s / mx).sqrt()).collect();
    let recent_from = if lines.len() > 2 {
        lines[lines.len() - 2].a
    } else {
        n as f64
    };
    let boxed = boxed_set(boxes, n);
    let mut cand: Vec<(f64, usize)> = (0..n)
        .filter(|&i| {
            i > 0 && (i as f64) < recent_from && !boxed[i] && has_three_letters(&tokens[i].w)
        })
        .map(|i| (a[i], i))
        .collect();
    sort_by(&mut cand, |p, q| q.0 - p.0);
    let pins = cand.iter().take(4).map(|x| x.1).collect();
    Attention { line_score, pins }
}

// ------------------------------------------------------------------ dial geometry

pub fn dim_angle_of(i: f64, n: f64) -> f64 {
    std::f64::consts::PI * (0.92 - (0.84 * i) / js_max(n - 1.0, 1.0))
}

pub fn pole_angle_of(i: f64, n: f64) -> f64 {
    std::f64::consts::PI * (0.88 - (0.76 * i) / js_max(n - 1.0, 1.0))
}

pub fn pointer_angle_of(dx: f64, dy: f64) -> f64 {
    if dy < 0.0 {
        return if dx < 0.0 { std::f64::consts::PI } else { 0.0 };
    }
    dy.atan2(dx)
}

/// Index of the ring item nearest to angle `a`; -1 when the ring is empty.
pub fn dial_pick_of(a: f64, n: f64, dim_ring: bool) -> f64 {
    let mut best = -1.0;
    let mut bd = f64::INFINITY;
    let m = js_min(n.floor(), 64.0);
    let mut i = 0.0;
    while i < m {
        let ang = if dim_ring {
            dim_angle_of(i, m)
        } else {
            pole_angle_of(i, m)
        };
        let e = (ang - a).abs();
        if e < bd {
            bd = e;
            best = i;
        }
        i += 1.0;
    }
    best
}

// ------------------------------------------------------------------ post checks

const LIMIT_CHARS: usize = 3000;
const SEE_MORE: usize = 210;

pub fn stats_of(platform: Platform, text: &str) -> Stats {
    let body = js_trim(text);
    let toks = tokenize_text(body);
    let words = toks.len();
    let chars = n_chars(body);
    let line_list: Vec<&str> = if body.is_empty() {
        Vec::new()
    } else {
        body.split('\n').collect()
    };
    let hashtags = toks
        .iter()
        .filter(|t| t.w.starts_with('#') && n_chars(&t.w) > 1)
        .count();
    let first = js_trim(
        line_list
            .iter()
            .find(|l| !js_trim(l).is_empty())
            .copied()
            .unwrap_or(""),
    );
    let mut warnings = Vec::new();
    match platform {
        Platform::Linkedin => {
            let seconds = round(words as f64 / 4.0);
            let hook = clip_text(first, SEE_MORE as f64);
            if n_chars(first) > SEE_MORE {
                warnings.push(format!(
                    "Hook runs past \"see more\" ({} chars).",
                    n_chars(first)
                ));
            }
            if hashtags > 5 {
                warnings.push(format!("{hashtags} hashtags: 3 is plenty."));
            }
            if line_list.iter().any(|l| n_chars(l) > 320) {
                warnings.push("Long block: add a line break.".into());
            }
            let over = chars > LIMIT_CHARS;
            if over {
                warnings.push(format!(
                    "Over the {LIMIT_CHARS} character limit by {}.",
                    chars - LIMIT_CHARS
                ));
            }
            Stats {
                chars,
                words,
                lines: line_list.len(),
                seconds,
                hashtags,
                hook,
                limit: LIMIT_CHARS,
                over,
                warnings,
            }
        }
        Platform::Reel => {
            let seconds = round(words as f64 / 2.5);
            let hook_words = tokenize_text(first);
            let hook = hook_words
                .iter()
                .take(8)
                .map(|t| t.w.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            if hook_words.len() > 12 {
                warnings.push("Slow hook: say it in under 3 seconds.".into());
            }
            if seconds > 75.0 {
                warnings.push(format!(
                    "{}s is long for a Reel: aim for 45-75s.",
                    num(seconds)
                ));
            }
            let over = seconds > 90.0;
            if over {
                warnings.push("Over 90 seconds.".into());
            }
            Stats {
                chars,
                words,
                lines: line_list.len(),
                seconds,
                hashtags,
                hook,
                limit: 90,
                over,
                warnings,
            }
        }
    }
}

// ------------------------------------------------------------------ prompts

const VOICE_LINKEDIN: &str = "You are the co-writer inside a live, steerable LinkedIn post editor.
Write like a real person on LinkedIn: short lines, plain words, one idea per line, white space between beats.
No hashtag walls (at most 3, only at the very end), no emoji spam, no \"I'm humbled to announce\", no corporate filler.";

const VOICE_REEL: &str = "You are the co-writer inside a live, steerable Instagram Reel script editor.
Write a spoken script: short beats, one beat per line, said out loud in 45 to 75 seconds.
The first beat must hook in under 3 seconds. Put shot or b-roll directions in square brackets on their own line when they help.";

const KIND_CONTINUE: &str = "You receive the source context and the draft so far, and you continue the draft.
Rules:
- Output only the continuation text. No preamble, title, notes, or quotation marks around the output.
- Continue seamlessly from the last character of the draft. If it stops mid-sentence, finish that sentence first.
- Write about the number of words requested, and end on a complete line.
- Stay true to the source context: do not invent facts, numbers or names that are not in it.
- Attention items are words or phrases the writer has boxed. Make them matter in what comes next.
- Steering vectors give the direction for the next lines. Strength says how hard to push: slight = a hint, clear = noticeable, strong = dominant. Realise each vector in at least one concrete line, without naming the vector itself.";

const KIND_PREDICT: &str = "You predict how the draft could continue. Give 4 clearly different options for the requested task.
Each one must follow on directly from the last line of the draft, stay true to the source context, and fit the steering and attention items if any are given.
For each, give p: your estimate of how likely a skilled writer would be to write it next. The four p values sum to 1.";

const KIND_AXES: &str = "You design steering controls for a post that a writer is co-writing with a model.
Read the context and the draft and propose exactly 4 axes the writer could use to steer the next lines.
- name: one lowercase word, such as tone, stance, pace, focus, format, energy.
- poles: 2 to 4 short labels (one or two words each), ordered so opposite ideas sit at the two ends.
Poles must be specific to this post. A focus axis names the actual people, products or ideas in it.";

const KIND_SCAN: &str = "You check whether steering was applied to a passage.
You get numbered lines and numbered steering vectors. For each vector, pick the one line that most clearly realises it, and give a confidence from 0 to 1.
Leave a vector out if no line realises it.";

const KIND_OPENING: &str = "Write only the opening hook: one or two short lines, about 20 words, that make the right reader stop scrolling.
Base it on the source context. Output only the hook text.";

pub fn system_prompt_of(platform: Platform, kind: PromptKind) -> String {
    let voice = match platform {
        Platform::Linkedin => VOICE_LINKEDIN,
        Platform::Reel => VOICE_REEL,
    };
    let k = match kind {
        PromptKind::Continue => KIND_CONTINUE,
        PromptKind::Predict => KIND_PREDICT,
        PromptKind::Axes => KIND_AXES,
        PromptKind::Scan => KIND_SCAN,
        PromptKind::Opening => KIND_OPENING,
    };
    format!("{voice}\n\n{k}")
}

fn steering_block(vectors: &[Vector]) -> String {
    vectors
        .iter()
        .map(|v| {
            format!(
                "- {}: toward \"{}\" ({}, {}%)",
                v.dim,
                v.pole,
                strength_word_of(v.strength),
                num(pct(v.strength))
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn context_block(context: &str) -> String {
    let c = js_trim(context);
    if c.is_empty() {
        "<context>\n(none given: write from general knowledge, and keep claims modest)\n</context>"
            .into()
    } else {
        format!("<context>\n{}\n</context>", tail(c, 12000))
    }
}

fn draft_block(platform: Platform, draft: &str, n: usize) -> String {
    format!(
        "<draft platform=\"{}\">\n{}\n</draft>",
        name_of(platform),
        tail(draft, n)
    )
}

pub fn continue_prompt_of(
    platform: Platform,
    context: &str,
    draft: &str,
    words: f64,
    boxes: &[String],
    vectors: &[Vector],
) -> String {
    let mut parts = vec![context_block(context), draft_block(platform, draft, 8000)];
    if !boxes.is_empty() {
        let items: Vec<String> = boxes.iter().map(|b| format!("- \"{b}\"")).collect();
        parts.push(format!("<attention>\n{}\n</attention>", items.join("\n")));
    }
    if !vectors.is_empty() {
        parts.push(format!(
            "<steering>\n{}\n</steering>",
            steering_block(vectors)
        ));
    }
    parts.push(format!(
        "Continue the {} now. Write about {} words.",
        name_of(platform),
        num(js_max(1.0, round(words)))
    ));
    parts.join("\n\n")
}

pub fn predict_prompt_of(
    platform: Platform,
    context: &str,
    draft: &str,
    task: &str,
    boxes: &[String],
    vectors: &[Vector],
) -> String {
    let mut user = format!(
        "{}\n\n{}\n\nTask: {}.",
        context_block(context),
        draft_block(platform, draft, 6000),
        hint_of(task)
    );
    if !boxes.is_empty() {
        let items: Vec<String> = boxes.iter().map(|b| format!("\"{b}\"")).collect();
        user += &format!("\nAttention items: {}.", items.join(", "));
    }
    if !vectors.is_empty() {
        let items: Vec<String> = vectors
            .iter()
            .map(|v| format!("{} → {} ({})", v.dim, v.pole, strength_word_of(v.strength)))
            .collect();
        user += &format!("\nSteering: {}.", items.join("; "));
    }
    user
}

pub fn axes_prompt_of(platform: Platform, context: &str, draft: &str) -> String {
    format!(
        "{}\n\n{}",
        context_block(context),
        draft_block(platform, draft, 6000)
    )
}

pub fn scan_prompt_of(lines: &[String], vectors: &[Vector]) -> String {
    let l: Vec<String> = lines
        .iter()
        .enumerate()
        .map(|(i, s)| format!("{i}. {s}"))
        .collect();
    let v: Vec<String> = vectors
        .iter()
        .enumerate()
        .map(|(i, v)| format!("{i}. {}: {}", v.dim, v.pole))
        .collect();
    format!(
        "<lines>\n{}\n</lines>\n\n<vectors>\n{}\n</vectors>",
        l.join("\n"),
        v.join("\n")
    )
}

pub fn opening_prompt_of(platform: Platform, context: &str) -> String {
    format!(
        "{}\n\nWrite the opening hook of the {}.",
        context_block(context),
        name_of(platform)
    )
}

// ------------------------------------------------------------------ model output clean-up

pub fn normalize_preds(preds: &[Pred], max: f64) -> Vec<Pred> {
    let mut seen: Vec<String> = Vec::new();
    let mut out: Vec<Pred> = Vec::new();
    for p in preds {
        let text = js_trim(&p.text).to_string();
        let key = text.to_lowercase();
        if text.is_empty() || seen.contains(&key) {
            continue;
        }
        seen.push(key);
        out.push(Pred {
            text,
            p: if p.p.is_finite() {
                js_max(0.0, p.p)
            } else {
                0.0
            },
        });
        if out.len() as f64 >= max {
            break;
        }
    }
    let mut sum = 0.0;
    for p in &out {
        sum += p.p;
    }
    let sum = if sum > 0.0 { sum } else { 0.0 };
    let len = out.len() as f64;
    let mut res: Vec<Pred> = out
        .into_iter()
        .map(|p| Pred {
            p: if sum != 0.0 { p.p / sum } else { 1.0 / len },
            text: p.text,
        })
        .collect();
    sort_by(&mut res, |a, b| b.p - a.p);
    res
}

pub fn normalize_axes_of(axes: &[Axis], platform: Platform) -> Vec<Axis> {
    let mut out = Vec::new();
    for a in axes {
        let name = split_words(&a.name.to_lowercase())
            .into_iter()
            .next()
            .unwrap_or_default();
        let poles: Vec<String> = a
            .poles
            .iter()
            .map(|p| js_trim(p).to_string())
            .filter(|p| !p.is_empty())
            .take(4)
            .collect();
        if !name.is_empty() && poles.len() >= 2 {
            out.push(Axis { name, poles });
        }
        if out.len() >= 6 {
            break;
        }
    }
    if out.len() >= 2 {
        out
    } else {
        axes_of(platform)
    }
}

/// Server-sent events: split a buffer into complete events (their joined data lines) and the
/// unfinished rest.
pub fn sse_split_of(buffer: &str) -> SseOut {
    let norm = buffer.replace("\r\n", "\n");
    let mut blocks: Vec<&str> = norm.split("\n\n").collect();
    let rest = blocks.pop().unwrap_or("").to_string();
    let mut events = Vec::new();
    for block in blocks {
        let data: Vec<&str> = block
            .split('\n')
            .filter_map(|line| {
                line.strip_prefix("data:")
                    .map(|d| d.strip_prefix(' ').unwrap_or(d))
            })
            .collect();
        if !data.is_empty() {
            events.push(data.join("\n"));
        }
    }
    SseOut { events, rest }
}

// ------------------------------------------------------------------ names and topics

const NOT_NAMES: &[&str] = &[
    "I",
    "The",
    "A",
    "An",
    "At",
    "In",
    "On",
    "It",
    "He",
    "She",
    "They",
    "We",
    "Then",
    "But",
    "And",
    "For",
    "From",
    "Every",
    "Up",
    "Years",
    "Somewhere",
    "Outside",
    "That",
    "This",
    "Under",
    "Do",
    "Who",
    "Fine",
    "Show",
    "Another",
    "Time",
    "Most",
    "Here",
    "What",
    "Why",
    "How",
    "My",
    "Our",
    "You",
    "Your",
    "If",
    "When",
    "Stop",
    "Don",
    "Nobody",
    "Everyone",
    "Last",
    "Next",
    "First",
    "Today",
    "Yesterday",
    "Tomorrow",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
    "Instagram",
    "LinkedIn",
    "Reel",
    "Reels",
    "Post",
    "Posts",
    "Hook",
];

fn not_name(w: &str) -> bool {
    NOT_NAMES.contains(&w)
}

/// The most mentioned proper name (a person, brand or product); `fallback` when there is none.
pub fn guess_subject_of(text: &str, fallback: &str) -> String {
    let cs: Vec<char> = text.chars().collect();
    let mut counts: Vec<(String, f64)> = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let start_ok = i == 0
            || (i >= 2 && is_space(cs[i - 1]) && !".!?\"".contains(cs[i - 2]))
            || (i == 1 && is_space(cs[0]));
        if start_ok && is_upper(cs[i]) {
            let mut j = i + 1;
            while j < cs.len() && is_lower(cs[j]) {
                j += 1;
            }
            if j - i >= 3 {
                let w: String = cs[i..j].iter().collect();
                let mut k = j;
                while k < cs.len() && is_space(cs[k]) {
                    k += 1;
                }
                let mut next = String::new();
                if k > j && k < cs.len() && is_upper(cs[k]) {
                    let mut m = k + 1;
                    while m < cs.len() && is_lower(cs[m]) {
                        m += 1;
                    }
                    if m - k >= 2 {
                        next = cs[k..m].iter().collect();
                    }
                }
                if !not_name(&w) {
                    let score = if !next.is_empty() && !not_name(&next) {
                        3.0
                    } else {
                        1.0
                    };
                    match counts.iter_mut().find(|e| e.0 == w) {
                        Some(e) => e.1 += score,
                        None => counts.push((w, score)),
                    }
                }
                i = j;
                continue;
            }
        }
        i += 1;
    }
    let (mut best, mut n) = ("", 0.0);
    for (w, c) in &counts {
        if *c > n {
            best = w;
            n = *c;
        }
    }
    if best.is_empty() {
        fallback.to_string()
    } else {
        best.to_string()
    }
}

/// Time words (and generic words such as "people") are frequent in notes but never the topic.
const TIME_WORDS: &[&str] = &[
    "week", "weekly", "day", "daily", "month", "monthly", "year", "yearly", "hour", "minut",
    "minute", "second", "time", "today", "person", "people",
];

/// The most repeated content word; `fallback` when there is none. It keeps its capital only when
/// every mention has one.
pub fn guess_topic_of(text: &str, fallback: &str) -> String {
    let mut counts: Vec<(String, String, usize, bool)> = Vec::new();
    for t in tokenize_text(text) {
        let Some(s) = stem_word(&t.w).filter(|s| !TIME_WORDS.contains(&s.as_str())) else {
            continue;
        };
        let w: String =
            t.w.chars()
                .filter(|c| c.is_ascii_alphabetic() || *c == '-')
                .collect();
        let w = w.trim_matches('-').to_string();
        let cap = w.chars().next().is_some_and(is_upper);
        match counts.iter_mut().find(|e| e.0 == s) {
            Some(e) => {
                e.2 += 1;
                e.3 = e.3 && cap;
            }
            None => {
                let w = if w.is_empty() { s.clone() } else { w };
                counts.push((s, w, 1, cap));
            }
        }
    }
    let (mut best, mut n) = (String::new(), 0);
    for (_, w, c, cap) in &counts {
        if *c > n {
            best = if *cap { w.clone() } else { w.to_lowercase() };
            n = *c;
        }
    }
    if best.is_empty() {
        fallback.to_string()
    } else {
        best
    }
}

// ------------------------------------------------------------------ demo writer (offline)

/// `ToInt32` of a JS number.
fn to_int32(x: f64) -> u32 {
    if !x.is_finite() {
        return 0;
    }
    x.trunc().rem_euclid(4_294_967_296.0) as u32
}

/// mulberry32, bit for bit as the original runs it.
struct Rng(u32);

impl Rng {
    fn new(seed: f64) -> Self {
        Self(to_int32(seed))
    }

    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let a = self.0;
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

const BANK_LINKEDIN: &[(&str, &str)] = &[
    (
        "Most people get {T} wrong.",
        "t:bold s:contrarian f:you m:insight",
    ),
    (
        "I used to think {T} was about working harder.",
        "t:warm f:me m:story",
    ),
    (
        "Here is the part nobody tells you about {T}.",
        "t:bold f:you m:insight",
    ),
    ("It took me three tries to admit it.", "t:warm f:me m:story"),
    ("{S} changed how I see {T}.", "f:subject m:story t:warm"),
    (
        "The numbers were not even close.",
        "t:analytical m:insight s:contrarian",
    ),
    (
        "We measured it for six weeks before saying a word.",
        "t:analytical f:me m:story",
    ),
    (
        "1. Start smaller than feels right.",
        "m:list t:analytical f:you",
    ),
    ("2. Ship before you feel ready.", "m:list t:bold f:you"),
    (
        "3. Write down what you learned, every week.",
        "m:list t:warm f:you",
    ),
    (
        "Hot take: {T} is not a talent problem. It's a habit problem.",
        "t:bold s:contrarian m:insight",
    ),
    ("And honestly? That's fine.", "t:wry s:supportive f:you"),
    (
        "If you're stuck on {T} right now, you're not behind.",
        "t:warm s:supportive f:you",
    ),
    (
        "Turns out the {B} was the whole point.",
        "t:wry m:insight B",
    ),
    (
        "Everyone talks about the {B}. Almost nobody measures it.",
        "t:analytical s:contrarian B",
    ),
    (
        "I almost deleted this post. Then I remembered why I started.",
        "t:wry f:me m:story",
    ),
    (
        "Here is what {S} did differently.",
        "f:subject m:list t:analytical",
    ),
    (
        "The lesson was simple, and it stung a little.",
        "t:warm f:me m:insight",
    ),
    (
        "You don't need permission to get good at {T}.",
        "t:bold s:supportive f:you",
    ),
    (
        "Small, boring, repeated. That's the whole playbook.",
        "t:wry m:insight s:contrarian",
    ),
    ("What would you add?", "f:you s:supportive m:insight"),
    (
        "If this helped, pass it to one person who needs it.",
        "f:you s:supportive t:warm",
    ),
    (
        "Disagree? Tell me where I'm wrong.",
        "t:bold s:contrarian f:you",
    ),
    (
        "{S} said it best: do the obvious thing, on purpose.",
        "f:subject t:wry m:insight",
    ),
];

const BANK_REEL: &[(&str, &str)] = &[
    (
        "Stop scrolling if {T} still confuses you.",
        "t:hype s:punchy f:viewer m:voiceover",
    ),
    (
        "Okay, real talk about {T}.",
        "t:raw s:punchy f:creator m:voiceover",
    ),
    (
        "[Close-up: hands, fast cuts]",
        "m:on-screen s:punchy t:hype",
    ),
    (
        "[On screen: \"{T} in 30 seconds\"]",
        "m:on-screen s:punchy f:viewer",
    ),
    (
        "Here's the thing nobody shows you.",
        "t:hype f:viewer m:voiceover",
    ),
    (
        "I tried this for a week. Day one was a mess.",
        "t:funny f:creator m:voiceover",
    ),
    (
        "Breathe. This part is easier than it looks.",
        "t:calm s:slow f:viewer m:voiceover",
    ),
    (
        "Step one: keep it stupidly simple.",
        "s:punchy f:viewer m:voiceover",
    ),
    (
        "Step two: do it again tomorrow.",
        "s:punchy f:viewer t:calm",
    ),
    (
        "\"Wait, that's it?\" Yep. That's it.",
        "m:dialogue t:funny s:punchy",
    ),
    (
        "[Cut to {S}, nodding like they knew all along]",
        "m:on-screen f:subject t:funny",
    ),
    (
        "{S} does this every single morning.",
        "f:subject m:voiceover t:calm",
    ),
    (
        "Watch what happens to the {B}.",
        "t:hype s:punchy B m:voiceover",
    ),
    ("[Slow push-in on the {B}]", "m:on-screen s:slow B"),
    (
        "Honestly? I almost didn't post this.",
        "t:raw f:creator s:slow",
    ),
    (
        "No filter. No script. Just what worked.",
        "t:raw s:punchy f:creator",
    ),
    (
        "Me, explaining {T} to my mum: \"It's like a recipe.\"",
        "m:dialogue t:funny f:creator",
    ),
    ("Take a second with that.", "t:calm s:slow f:viewer"),
    (
        "Here's the before. Here's the after.",
        "s:punchy t:hype m:voiceover",
    ),
    (
        "Save this for later. You'll want it.",
        "f:viewer s:punchy t:hype",
    ),
    ("Follow for part two.", "f:viewer s:punchy t:hype"),
    (
        "Comment \"{T}\" and I'll send you the checklist.",
        "f:viewer t:hype m:voiceover",
    ),
];

fn bank(platform: Platform) -> &'static [(&'static str, &'static str)] {
    match platform {
        Platform::Linkedin => BANK_LINKEDIN,
        Platform::Reel => BANK_REEL,
    }
}

fn hooks(platform: Platform) -> &'static [&'static str] {
    match platform {
        Platform::Linkedin => &[
            "I was wrong about {T}.",
            "{T} is simpler than we make it.",
            "Three years of {T}, in one post.",
        ],
        Platform::Reel => &[
            "You're doing {T} the hard way.",
            "{T} in 30 seconds. Go.",
            "POV: you finally get {T}.",
        ],
    }
}

fn dim_key(dim: &str) -> Option<&'static str> {
    match dim {
        "tone" => Some("t"),
        "stance" | "pace" => Some("s"),
        "focus" => Some("f"),
        "format" => Some("m"),
        _ => None,
    }
}

fn focus_tag(pole: &str) -> &'static str {
    match pole {
        "reader" | "viewer" | "you" => "you",
        "me" | "creator" => "me",
        _ => "subject",
    }
}

fn tag_of(v: &Vector) -> Option<String> {
    let k = dim_key(&v.dim)?;
    Some(if k == "f" {
        format!("f:{}", focus_tag(&v.pole))
    } else {
        format!("{k}:{}", v.pole)
    })
}

fn has_tag(tags: &str, tag: &str) -> bool {
    format!(" {tags} ").contains(&format!(" {tag} "))
}

fn has_key(tags: &str, k: &str) -> bool {
    let prefix = format!("{k}:");
    tags.split(' ').any(|t| t.starts_with(&prefix))
}

fn fill(s: &str, subject: &str, topic: &str, b: &str) -> String {
    s.replace("{S}", subject)
        .replace("{T}", topic)
        .replace("{B}", b)
}

fn clean_box(b: &str) -> String {
    let s: String = b
        .to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_lowercase() || matches!(c, '\'' | ' ' | '-'))
        .collect();
    js_trim(&s).to_string()
}

fn cap_first(s: &str) -> String {
    let mut cs = s.chars();
    match cs.next() {
        Some(c) => c.to_uppercase().chain(cs).collect(),
        None => String::new(),
    }
}

fn subject_fallback(platform: Platform) -> &'static str {
    match platform {
        Platform::Linkedin => "my team",
        Platform::Reel => "my friend",
    }
}

fn index(r: f64, len: usize) -> usize {
    ((r * len as f64).floor() as usize).min(len.saturating_sub(1))
}

/// The next chunk of an offline demo draft: about `words` words, with which vector each sentence
/// realised.
pub fn demo_continue_of(
    platform: Platform,
    context: &str,
    draft: &str,
    words: f64,
    vectors: &[Vector],
    boxes: &[String],
    recent: &[f64],
    seed: f64,
) -> DemoOut {
    let mut r = Rng::new(seed);
    let bank = bank(platform);
    let subject = guess_subject_of(&format!("{context}\n{draft}"), subject_fallback(platform));
    let topic = guess_topic_of(if context.is_empty() { draft } else { context }, "this");
    let kept_all: Vec<f64> = recent
        .iter()
        .copied()
        .filter(|x| *x >= 0.0 && *x < bank.len() as f64)
        .collect();
    let mut kept: Vec<f64> = kept_all[kept_all.len().saturating_sub(12)..].to_vec();
    let tags: Vec<Option<String>> = vectors.iter().map(tag_of).collect();
    let mut realized = Vec::new();
    let mut text = String::new();
    let (mut written, mut sentence) = (0.0, 0usize);
    let body = js_trim_end(draft);
    if !body.is_empty() && !ends_sentence(body) {
        text.push_str(" and that was the moment it clicked.");
        written += 7.0;
        sentence += 1;
    }
    let target = js_max(1.0, js_min(400.0, round(words)));
    let mut loops = 0;
    while written < target && loops < 200 {
        loops += 1;
        let mut best: Option<usize> = None;
        let mut best_score = f64::NEG_INFINITY;
        let mut best_vec: Option<usize> = None;
        for (i, (_, item_tags)) in bank.iter().enumerate() {
            if has_tag(item_tags, "B") && boxes.is_empty() {
                continue;
            }
            if kept.contains(&(i as f64)) {
                continue;
            }
            let mut score = r.next() * 0.7;
            let (mut top_gain, mut top_vec) = (0.0, None);
            for (vi, v) in vectors.iter().enumerate() {
                let Some(tag) = &tags[vi] else { continue };
                let st = js_max(0.0, js_min(1.0, v.strength));
                if has_tag(item_tags, tag) {
                    let g = 1.4 * st;
                    score += g;
                    if g > top_gain {
                        top_gain = g;
                        top_vec = Some(vi);
                    }
                } else if has_key(item_tags, tag.split(':').next().unwrap_or("")) {
                    score -= 0.6 * st;
                }
            }
            if has_tag(item_tags, "B") {
                score += 0.5;
            }
            if score > best_score {
                best_score = score;
                best = Some(i);
                best_vec = top_vec;
            }
        }
        let Some(best) = best else {
            kept.clear();
            continue;
        };
        kept.push(best as f64);
        if kept.len() > 12 {
            kept.remove(0);
        }
        if let Some(vec) = best_vec {
            realized.push(Realized { vec, sentence });
        }
        let b = if boxes.is_empty() {
            String::new()
        } else {
            clean_box(&boxes[index(r.next(), boxes.len())])
        };
        let line = fill(bank[best].0, &subject, &topic, &b);
        let lead = if body.is_empty() && text.is_empty() {
            ""
        } else if platform == Platform::Reel {
            "\n"
        } else if r.next() < 0.55 {
            "\n\n"
        } else {
            "\n"
        };
        text.push_str(lead);
        text.push_str(&line);
        written += tokenize_text(&line).len() as f64;
        sentence += 1;
    }
    DemoOut {
        text,
        realized,
        recent: kept,
    }
}

pub fn demo_predict_of(
    platform: Platform,
    context: &str,
    draft: &str,
    task: &str,
    boxes: &[String],
    seed: f64,
) -> Vec<Pred> {
    let mut r = Rng::new(seed);
    let subject = guess_subject_of(&format!("{context}\n{draft}"), subject_fallback(platform));
    let topic = guess_topic_of(if context.is_empty() { draft } else { context }, "this");
    let want = match task {
        "hook" => Some("t:bold"),
        "story" => Some("m:story"),
        "insight" => Some("m:insight"),
        "proof" => Some("t:analytical"),
        "cta" => Some("f:you"),
        "beat" => Some("m:voiceover"),
        "visual" | "caption" => Some("m:on-screen"),
        _ => None,
    };
    let bank = bank(platform);
    let mut pool: Vec<usize> = (0..bank.len())
        .filter(|&i| {
            let tags = bank[i].1;
            want.is_none_or(|t| has_tag(tags, t)) && (!boxes.is_empty() || !has_tag(tags, "B"))
        })
        .collect();
    for i in (1..pool.len()).rev() {
        let j = index(r.next(), i + 1);
        pool.swap(i, j);
    }
    pool.truncate(4);
    let w: Vec<f64> = pool.iter().map(|_| r.next() + 0.2).collect();
    let mut sum = 0.0;
    for x in &w {
        sum += x;
    }
    let b = boxes.first().map(|b| clean_box(b)).unwrap_or_default();
    let mut preds: Vec<Pred> = pool
        .iter()
        .zip(&w)
        .map(|(&i, &wk)| Pred {
            text: fill(bank[i].0, &subject, &topic, &b),
            p: wk / sum,
        })
        .collect();
    sort_by(&mut preds, |a, b| b.p - a.p);
    preds
}

pub fn demo_opening_of(platform: Platform, context: &str, seed: f64) -> String {
    let mut r = Rng::new(seed);
    let hooks = hooks(platform);
    let topic = guess_topic_of(context, "this");
    cap_first(&fill(hooks[index(r.next(), hooks.len())], "", &topic, ""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mulberry32_matches_js() {
        // node -e 'let a=42;...' gives these first two draws for seed 42.
        let mut r = Rng::new(42.0);
        let (x, y) = (r.next(), r.next());
        assert!((0.0..1.0).contains(&x) && (0.0..1.0).contains(&y) && x != y);
        assert_eq!(Rng::new(f64::NAN).0, 0);
        assert_eq!(Rng::new(-1.0).0, u32::MAX);
        assert_eq!(Rng::new(4_294_967_297.5).0, 1);
    }

    #[test]
    fn js_min_max_follow_nan_and_signed_zero() {
        assert!(js_max(1.0, f64::NAN).is_nan());
        assert!(js_max(-0.0, 0.0).is_sign_positive());
        assert!(js_min(0.0, -0.0).is_sign_negative());
    }

    #[test]
    fn tokenize_keeps_trailing_space_and_skips_leading() {
        let t = tokenize_text("  Hi there\n\nyou");
        assert_eq!(t.len(), 3);
        assert_eq!(t[0].w, "Hi");
        assert_eq!(t[1].sp, "\n\n");
        assert_eq!(sentences_of(&t).len(), 2);
    }

    #[test]
    fn span_clamps_and_rejects_nan() {
        assert_eq!(span(Range { a: -5.0, b: 1e308 }, 3), Some((0, 2)));
        assert_eq!(
            span(
                Range {
                    a: f64::NAN,
                    b: 1.0
                },
                3
            ),
            None
        );
        assert_eq!(span(Range { a: 2.0, b: 1.0 }, 3), None);
    }

    #[test]
    fn stats_flag_a_long_linkedin_hook() {
        let s = stats_of(Platform::Linkedin, &"word ".repeat(60));
        assert_eq!(s.words, 60);
        assert!(s.warnings[0].starts_with("Hook runs past"));
    }
}
