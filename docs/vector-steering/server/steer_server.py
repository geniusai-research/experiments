"""Real steering server for the Realtime LLM Vector Steering page.

Runs an open-weights causal LM (default Qwen/Qwen2.5-1.5B) and works on its internals:

- Attention readout: the attention row of the position that writes the next token,
  mean over heads, layers >= LAYERS//3, summed per word. Token 0 (the attention sink) is zeroed.
- Attention boxes: (1) a bias on the attention logits of the boxed key positions in the
  middle layers (PASTA-style), (2) a push toward the boxed words' own hidden state,
  added to the residual stream (activation addition).
- Steering vectors: direction at layer STEER_LAYER = mean hidden state on pole prompts
  minus the mean on the other poles (ActAdd / CAA). Added to every new token's residual
  stream with size strength * alpha/10 * median residual norm.
- Scan: a clean, unsteered pass. Each new sentence's mean hidden state is projected on each
  direction and z-scored against the earlier sentences.

Run:  python steer_server.py   (env: MODEL, PORT, THREADS, STEER_LAYER)
"""

import bisect
import json
import math
import os
import queue
import re
import threading
import time
from collections import Counter
from pathlib import Path

import torch
from fastapi import FastAPI
from fastapi.middleware.cors import CORSMiddleware
from fastapi.responses import StreamingResponse
from starlette.concurrency import run_in_threadpool
from fastapi.staticfiles import StaticFiles
from pydantic import BaseModel
from transformers import AttentionInterface, AttentionMaskInterface, AutoModelForCausalLM, AutoTokenizer
from transformers.masking_utils import eager_mask

MODEL = os.environ.get("MODEL", "Qwen/Qwen2.5-1.5B")
PORT = int(os.environ.get("PORT", "8000"))
THREADS = int(os.environ.get("THREADS", "0"))
if THREADS > 0:
    torch.set_num_threads(THREADS)

if torch.cuda.is_available():
    DEVICE, DTYPE = "cuda", torch.float16
elif torch.backends.mps.is_available():
    DEVICE, DTYPE = "mps", torch.float16
else:
    DEVICE, DTYPE = "cpu", torch.float32


# ------------------------------------------------------------------ shared state for the hooks
class State:
    layers = 0
    steer_layer = 0
    box_lo = 0
    box_hi = 0          # exclusive
    attn_from = 0       # attention readout uses layers >= this
    bias_keys = None    # LongTensor of key positions that get the box bias
    box_bias = 0.0
    delta = None        # residual push added at the steer layer, last position
    record = False
    rec = []            # per layer: (batch, keys) attention row of the last query


S = State()
LOCK = threading.Lock()


def repeat_kv(x, n):
    if n == 1:
        return x
    b, h, t, d = x.shape
    return x[:, :, None, :, :].expand(b, h, n, t, d).reshape(b, h * n, t, d)


def steer_attention(module, query, key, value, attention_mask, scaling=None, dropout=0.0, **kwargs):
    """Eager attention plus an optional logit bias on boxed keys, and a readout of the last query row."""
    groups = getattr(module, "num_key_value_groups", query.shape[1] // key.shape[1])
    k = repeat_kv(key, groups)
    v = repeat_kv(value, groups)
    if scaling is None:
        scaling = query.shape[-1] ** -0.5
    w = torch.matmul(query, k.transpose(2, 3)) * scaling
    if attention_mask is not None:
        w = w + attention_mask[:, :, :, : k.shape[-2]]
    li = getattr(module, "layer_idx", 0)
    if S.bias_keys is not None and S.box_bias and S.box_lo <= li < S.box_hi:
        keys = S.bias_keys[S.bias_keys < w.shape[-1]]
        if len(keys):
            w[..., keys] += S.box_bias
    w = torch.softmax(w.float(), dim=-1).to(query.dtype)
    if S.record and li >= S.attn_from:
        S.rec.append(w[:, :, -1, :].float().mean(1))
    out = torch.matmul(w, v).transpose(1, 2).contiguous()
    return out, None


AttentionInterface.register("steer", steer_attention)
AttentionMaskInterface.register("steer", eager_mask)


def steer_hook(module, args, output):
    if S.delta is None:
        return output
    h = output[0] if isinstance(output, tuple) else output
    h[:, -1, :] += S.delta.to(h.dtype)
    return output


# ------------------------------------------------------------------ model
print(f"loading {MODEL} on {DEVICE} ({DTYPE}) ...", flush=True)
TOK = AutoTokenizer.from_pretrained(MODEL)
LM = AutoModelForCausalLM.from_pretrained(MODEL, dtype=DTYPE, attn_implementation="steer").to(DEVICE).eval()
S.layers = LM.config.num_hidden_layers
S.steer_layer = int(os.environ.get("STEER_LAYER", round(0.4 * S.layers)))
S.box_lo, S.box_hi = S.layers // 4, 3 * S.layers // 4
S.attn_from = S.layers // 3
LM.model.layers[S.steer_layer].register_forward_hook(steer_hook)
EOS = {i for i in [TOK.eos_token_id, TOK.pad_token_id] if i is not None}
print(f"ready: {S.layers} layers, steer layer {S.steer_layer}, box layers {S.box_lo}-{S.box_hi - 1}", flush=True)


def reset_state():
    S.bias_keys, S.box_bias, S.delta, S.record, S.rec = None, 0.0, None, False, []


# ------------------------------------------------------------------ text helpers
def word_spans(story):
    """Character spans of the words, split the same way as the page: /(\\S+)(\\s*)/g."""
    return [(m.start(), m.end()) for m in re.finditer(r"\S+", story)]


def encode(story):
    enc = TOK(story, return_offsets_mapping=True, add_special_tokens=False)
    return enc["input_ids"], enc["offset_mapping"]


def token_words(story, offsets, spans):
    """Word index for each token (-1 for pure whitespace tokens)."""
    starts = [s for s, _ in spans]
    out = []
    for s, e in offsets:
        seg = story[s:e]
        k = len(seg) - len(seg.lstrip())
        c = s + k
        if c >= e:
            out.append(-1)
            continue
        i = bisect.bisect_right(starts, c) - 1
        out.append(i if i >= 0 and c < spans[i][1] else -1)
    return out


def box_token_positions(tw, boxes):
    pos = [t for t, w in enumerate(tw) if w >= 0 and any(a <= w <= b for a, b in boxes)]
    return torch.tensor(pos, dtype=torch.long, device=DEVICE) if pos else None


def per_word(tok_attn, tw, nwords):
    w = [0.0] * nwords
    for t, x in enumerate(tok_attn):
        if t < len(tw) and tw[t] >= 0:
            w[tw[t]] += float(x)
    mx = max(w) if w and max(w) > 0 else 1.0
    return [round(x / mx, 4) for x in w]


def read_attention(n_tokens):
    """Mean over recorded layers of the last query row, sliced to the story tokens, sink zeroed."""
    if not S.rec:
        return None
    a = torch.stack([r[0, :n_tokens] for r in S.rec if r.shape[-1] >= n_tokens]).mean(0)
    a[0] = 0
    S.rec = []
    return a


@torch.no_grad()
def hidden_at(ids, layer=None):
    """Hidden state after decoder layer `layer` (the steer layer by default): (T, d)."""
    layer = S.steer_layer if layer is None else layer
    out = LM(torch.tensor([ids], device=DEVICE), output_hidden_states=True, use_cache=False)
    return out.hidden_states[layer + 1][0].float()


# ------------------------------------------------------------------ steering directions
TEMPLATES = {
    "wry": [
        "Of course the ghost had paid its rent on time; it was the only tenant who ever did.",
        "She smiled thinly. Naturally the map was wrong, and naturally it was her fault.",
        "The duke was brave the way cats are brave: loudly, and from the top of a cupboard.",
        "He called it a plan. Everyone else called it a very long way to fall.",
    ],
    "tender": [
        "She brushed the hair from his forehead and whispered that she would stay until morning.",
        "He held the small, warm hand in his and felt his heart soften like wax near a flame.",
        "They sat close together, sharing the blanket, and nothing needed to be said.",
        "Her mother kissed her gently and tucked the quilt around her shoulders with care.",
    ],
    "somber": [
        "The funeral bell tolled through the grey rain, and no one spoke at the grave.",
        "Grief settled over the house like dust; the empty chair stayed by the cold hearth.",
        "Heavy clouds pressed down on the town, and the silence felt like mourning.",
        "He buried the letter with her, knowing that nothing would ever be the same again.",
    ],
    "wondrous": [
        "A beam of golden light poured from the sky and the whole valley shimmered with magic.",
        "She gasped: the stars descended and danced around her like living lanterns.",
        "Forests of glowing flowers opened before them, singing in colours no one had ever seen.",
        "The door opened onto an impossible city floating among the clouds, bright and marvellous.",
    ],
    "relaxed": [
        "The afternoon drifted by slowly; they lay in the warm grass and watched the clouds.",
        "He sipped his tea, stretched his legs, and let the easy quiet of the porch settle in.",
        "Nothing needed doing today. The cat dozed, the kettle hummed, and all was calm.",
        "She strolled along the beach without hurry, the waves soft and lazy at her feet.",
    ],
    "strained": [
        "Her pulse hammered. Footsteps on the stairs, closer, and the lock would not turn.",
        "He held his breath as the blade pressed against his throat; one wrong word and he was dead.",
        "The rope creaked and frayed, fibre by fibre, above the black drop.",
        "Nobody moved. The gun stayed level, and the clock ticked louder than thunder.",
    ],
    "lingering": [
        "She lingered over every detail: the slow curl of steam, the dust floating in the amber light.",
        "The hours stretched long and quiet, each moment savoured, each shadow studied with care.",
        "He let his gaze rest on the old wallpaper, tracing its faded vines one by one.",
        "Time seemed to pause as the evening deepened, slow and unhurried, colour by colour.",
    ],
    "brisk": [
        "She grabbed the bag, ran down the stairs, jumped the gate, and was gone.",
        "Quick steps. A knock. A word. Then the door slammed and the car sped off.",
        "He signed, stamped, folded, and sent it in under a minute.",
        "They moved fast: in, out, done, before anyone could ask a single question.",
    ],
    "protagonist": [
        "She wondered what she truly wanted, and her own fear surprised her.",
        "He felt his chest tighten; his thoughts raced through everything he had lost.",
        "She remembered her promise and clenched her hands, determined not to fail.",
        "Inside, he was shaking, though he kept his face still for the others.",
    ],
    "narrator": [
        "Our story, dear reader, now turns to the old town and its long history.",
        "As the narrator of these events, I must confess that I was not present that night.",
        "It is worth telling here how the village came to be built on the river.",
        "Let us leave our heroes for a moment and consider the wider world around them.",
    ],
    "description": [
        "The room was tall and narrow, with green wallpaper, a brass lamp, and a faded red rug.",
        "Ivy covered the stone walls, and the windows were small, dusty, and leaded.",
        "The valley spread wide below, its fields golden, its river silver in the light.",
        "Shelves of old books lined the walls, their spines cracked and lettered in gold.",
    ],
    "action": [
        "He leapt across the gap, grabbed the ledge, and hauled himself up.",
        "She kicked the door open, ducked under the beam, and sprinted for the exit.",
        "The horse reared; he drew his sword and charged into the smoke.",
        "They wrestled on the floor until she pinned him and seized the knife.",
    ],
    "dialogue": [
        '"Where were you last night?" she asked. "Out," he said. "Out where?"',
        '"I told you not to come," he said quietly. "You never listen to me."',
        '"Do you trust me?" she asked. "Of course I do," he replied.',
        '"We have to go now," she said. "Now? But the others—" "Now!"',
    ],
    "close": [
        "Her heartbeat filled her ears; she could feel each breath catch in her throat.",
        "He felt the cold of the metal on his skin, the sting in his eyes, the ache in his hands.",
        "Every tiny sensation was sharp: the grit under her nails, the salt on her lips.",
        "I can feel it now, the warmth of her hand, so close that I can hear her breathing.",
    ],
    "distant": [
        "Years later, the people of the region would remember that season only vaguely.",
        "From far above, the town was a scattering of lights along a dark coast.",
        "Seen across the centuries, the war was one small chapter in a long history.",
        "Generations came and went, and the old tower stood watching over them all.",
    ],
}
NAME_TEMPLATES = [
    "{n} thought about what {n} wanted, and {n}'s heart beat faster.",
    "Everything now depended on {n}. {n} knew it.",
    "{n} turned, and {n}'s hands were shaking.",
    "{n} felt it first; {n} always did.",
]
FOCUS_POLES = {"protagonist", "narrator"}
_DIR_CACHE = {}


def pole_texts(pole, examples=None):
    # The client can send its own example sentences per pole (e.g. post tones such as "bold" or "hype").
    if examples and len(examples.get(pole) or []) >= 2:
        return list(examples[pole])
    if pole in TEMPLATES:
        return TEMPLATES[pole]
    return [t.format(n=pole) for t in NAME_TEMPLATES]


@torch.no_grad()
def pole_mean(pole, examples=None):
    texts = pole_texts(pole, examples)
    key = ("mean", pole, tuple(texts))
    if key not in _DIR_CACHE:
        hs = []
        for t in texts:
            h = hidden_at(encode(t)[0])
            hs.append(h[1:].mean(0))
        _DIR_CACHE[key] = torch.stack(hs).mean(0)
    return _DIR_CACHE[key]


def direction(pole, poles, examples=None):
    others = [p for p in (poles or []) if p != pole]
    if not others:
        others = ["narrator"] if pole not in FOCUS_POLES else ["protagonist" if pole == "narrator" else "narrator"]
    ex = tuple(sorted((k, tuple(v)) for k, v in (examples or {}).items()))
    key = ("dir", pole, tuple(sorted(others)), ex)
    if key not in _DIR_CACHE:
        d = pole_mean(pole, examples) - torch.stack([pole_mean(p, examples) for p in others]).mean(0)
        _DIR_CACHE[key] = d / (d.norm() + 1e-6)
    return _DIR_CACHE[key]


def residual_norm(h):
    return float(h[1:].norm(dim=-1).median()) if h.shape[0] > 1 else float(h.norm(dim=-1).median())


# ------------------------------------------------------------------ requests
class Vec(BaseModel):
    dim: str = ""
    pole: str
    poles: list[str] = []
    examples: dict[str, list[str]] = {}
    strength: float = 0.5


class GenReq(BaseModel):
    story: str
    words: int = 60
    boxes: list[list[int]] = []
    vectors: list[Vec] = []
    box_bias: float = 2.5
    box_steer: float = 0.4
    alpha: float = 8.0
    max_push: float = 0.9
    temperature: float = 0.8
    top_p: float = 0.92
    # stop at a blank line (stories); posts set this to false, since they have blank lines between beats
    blank_stop: bool = True


class PredictReq(GenReq):
    task: str = "next"
    n: int = 3


class AnalyzeReq(BaseModel):
    story: str
    boxes: list[list[int]] = []
    box_bias: float = 2.5


class ScanReq(BaseModel):
    story: str
    new: list[list[int]] = []
    base: list[list[int]] = []
    vectors: list[Vec] = []


class AxesReq(BaseModel):
    story: str = ""


@torch.no_grad()
def build_delta(story, box_pos, vectors, box_steer, alpha, max_push):
    """Residual push for this request: steering vectors + box concept injection, capped."""
    ids, _ = encode(story)
    h = hidden_at(ids)
    norm = residual_norm(h)
    delta = torch.zeros(h.shape[-1], device=h.device)
    info = {"vectors": [], "box": 0.0}
    for v in vectors:
        d = direction(v.pole, v.poles, v.examples)
        s = max(0.0, min(1.0, v.strength)) * alpha / 10.0
        delta += s * norm * d
        info["vectors"].append({"pole": v.pole, "scale": round(s, 3)})
    if box_pos is not None and box_steer > 0 and h.shape[0] > 2:
        c = h[box_pos].mean(0) - h[1:].mean(0)
        c = c / (c.norm() + 1e-6)
        delta += box_steer * norm * c
        info["box"] = box_steer
    push = float(delta.norm()) / max(norm, 1e-6)
    if push > max_push:
        delta *= max_push / push
        push = max_push
    info["push"] = round(push, 3)
    info["norm"] = round(norm, 2)
    if not vectors and info["box"] == 0:
        return None, info, norm
    return delta.to(DTYPE), info, norm


def sample(logits, temperature, top_p, seen=None, penalty=1.1):
    logits = logits.float().clone()
    if seen is not None and len(seen):
        idx = torch.tensor(sorted(seen), device=logits.device)
        v = logits[..., idx]
        logits[..., idx] = torch.where(v > 0, v / penalty, v * penalty)
    probs = torch.softmax(logits / max(temperature, 1e-4), dim=-1)
    sp, si = probs.sort(descending=True, dim=-1)
    cum = sp.cumsum(-1)
    sp[(cum - sp) > top_p] = 0
    sp = sp / sp.sum(-1, keepdim=True)
    pick = torch.multinomial(sp, 1)
    return si.gather(-1, pick).squeeze(-1)


def apply_request_state(req, ids, offsets):
    spans = word_spans(req.story)
    tw = token_words(req.story, offsets, spans)
    box_pos = box_token_positions(tw, req.boxes)
    S.bias_keys, S.box_bias = box_pos, (req.box_bias if box_pos is not None else 0.0)
    return spans, tw, box_pos


# ------------------------------------------------------------------ app
app = FastAPI()
app.add_middleware(CORSMiddleware, allow_origins=["*"], allow_methods=["*"], allow_headers=["*"])


@app.get("/health")
def health():
    return {
        "steer": True,
        "model": MODEL,
        "device": DEVICE,
        "layers": S.layers,
        "steer_layer": S.steer_layer,
        "box_layers": [S.box_lo, S.box_hi - 1],
    }


@app.post("/prepare")
def prepare(v: Vec):
    t = time.time()
    with LOCK:
        reset_state()
        direction(v.pole, v.poles, v.examples)
    return {"ok": True, "ms": round((time.time() - t) * 1000)}


def sse(obj):
    return "data: " + json.dumps(obj) + "\n\n"


def stream_worker(produce):
    """Stream a generator from a worker thread.

    The generator holds the model LOCK while it runs. If the client goes away mid-stream, the
    worker sees the stop flag at the next item and closes the generator, which releases the
    LOCK. (Iterating the generator straight from StreamingResponse left it suspended, still
    holding the LOCK, so every later request waited forever.)
    """
    q, stop = queue.Queue(), threading.Event()

    def work():
        g = produce()
        try:
            for item in g:
                q.put(item)
                if stop.is_set():
                    break
        except Exception as e:  # report instead of hanging the client
            q.put(sse({"t": "error", "msg": str(e)}))
        finally:
            g.close()
            q.put(None)

    threading.Thread(target=work, daemon=True).start()

    async def body():
        try:
            while True:
                item = await run_in_threadpool(q.get)
                if item is None:
                    break
                yield item
        finally:
            stop.set()

    return StreamingResponse(body(), media_type="text/event-stream", headers={"Cache-Control": "no-cache"})



@app.post("/generate")
def generate(req: GenReq):
    def run():
        LOCK.acquire()
        try:
            reset_state()
            t0 = time.time()
            ids, offsets = encode(req.story)
            if not ids:
                ids, offsets = encode("Once upon a time,")
            spans, tw, box_pos = apply_request_state(req, ids, offsets)
            S.bias_keys, bias = None, S.box_bias  # no bias while building the delta
            delta, info, _ = build_delta(req.story, box_pos, req.vectors, req.box_steer, req.alpha, req.max_push)
            S.bias_keys, S.box_bias = box_pos, bias
            yield sse({"t": "info", **info, "box_tokens": 0 if box_pos is None else int(len(box_pos))})
            S.delta, S.record = delta, True
            n_story = len(ids)
            with torch.no_grad():
                out = LM(torch.tensor([ids], device=DEVICE), use_cache=True)
            past, logits = out.past_key_values, out.logits[0, -1]
            ema = None
            gen, sent, seen = [], "", set(ids[-64:])
            for step in range(int(req.words * 2.2) + 8):
                a = read_attention(n_story)
                if a is not None:
                    ema = a if ema is None else 0.6 * ema + 0.4 * a
                    if step % 2 == 0:
                        yield sse({"t": "attn", "w": per_word(ema.tolist(), tw, len(spans))})
                nxt = int(sample(logits, req.temperature, req.top_p, seen))
                if nxt in EOS:
                    break
                gen.append(nxt)
                seen.add(nxt)
                full = TOK.decode(gen, skip_special_tokens=True)
                if "\ufffd" not in full[len(sent):]:
                    piece = full[len(sent):]
                    if req.blank_stop and "\n\n" in full:
                        piece = full[len(sent): full.index("\n\n")]
                        if piece:
                            yield sse({"t": "text", "s": piece})
                        break
                    if piece:
                        if not sent:
                            yield sse({"t": "ttft", "ms": round((time.time() - t0) * 1000)})
                        yield sse({"t": "text", "s": piece})
                        sent = full
                    if len(sent.split()) >= req.words and re.search(r"[.!?][\"'”’)]*$", sent.strip()):
                        break
                    if len(sent.split()) >= req.words + 25:
                        break
                with torch.no_grad():
                    out = LM(torch.tensor([[nxt]], device=DEVICE), past_key_values=past, use_cache=True)
                past, logits = out.past_key_values, out.logits[0, -1]
            yield sse({"t": "done", "words": len(sent.split()), "ms": round((time.time() - t0) * 1000)})
        finally:
            reset_state()
            LOCK.release()

    return stream_worker(run)


@app.post("/analyze")
def analyze(req: AnalyzeReq):
    with LOCK:
        try:
            reset_state()
            ids, offsets = encode(req.story)
            if not ids:
                return {"w": []}
            spans = word_spans(req.story)
            tw = token_words(req.story, offsets, spans)
            box_pos = box_token_positions(tw, req.boxes)
            S.bias_keys, S.box_bias = box_pos, (req.box_bias if box_pos is not None else 0.0)
            S.record = True
            with torch.no_grad():
                LM(torch.tensor([ids], device=DEVICE), use_cache=False)
            a = read_attention(len(ids))
            return {"w": per_word(a.tolist(), tw, len(spans))}
        finally:
            reset_state()


@app.post("/scan")
def scan(req: ScanReq):
    with LOCK:
        reset_state()
        ids, offsets = encode(req.story)
        if not ids or not req.new or not req.vectors:
            return {"matches": []}
        spans = word_spans(req.story)
        tw = token_words(req.story, offsets, spans)
        h = hidden_at(ids)

        def sent_mean(a, b):
            pos = [t for t, w in enumerate(tw) if a <= w <= b and t > 0]
            return h[pos].mean(0) if pos else None

        new = [sent_mean(a, b) for a, b in req.new]
        base = [m for m in (sent_mean(a, b) for a, b in req.base) if m is not None]
        matches = []
        for vi, v in enumerate(req.vectors):
            d = direction(v.pole, v.poles, v.examples)
            if len(base) >= 2:
                bp = torch.stack([m @ d for m in base])
            else:
                first_new = min((a for a, _ in req.new), default=len(spans))
                pos = [t for t, w in enumerate(tw) if 0 <= w < first_new and t > 0] or list(range(1, len(ids)))
                bp = h[pos] @ d
            mu, sd = float(bp.mean()), max(float(bp.std()) if len(bp) > 1 else 0.0, 0.05 * float(d.norm() * h.norm(dim=-1).median()), 1e-3)
            zs = [None if m is None else (float(m @ d) - mu) / sd for m in new]
            best = max((i for i, z in enumerate(zs) if z is not None), key=lambda i: zs[i], default=None)
            if best is None:
                continue
            z = zs[best]
            matches.append({
                "vector": vi,
                "sentence": best,
                "z": round(z, 2),
                "confidence": round(1 / (1 + math.exp(-(z - 1))), 3),
                "all": [None if x is None else round(x, 2) for x in zs],
            })
        return {"matches": matches}


STOP = set(
    "The A An And But Then When While After Before At In On Of For To From With Without Into Over Under She He It They We I You "
    "Her His Its Their Our My Your This That These Those There Here What Who Why How Where Every Each No Not One Some All Once "
    "Suddenly Salt Gull Point".split()
)


def story_names(story, k=3):
    c = Counter()
    for m in re.finditer(r"(?<![.!?\"“]\s)(?<!^)\b([A-Z][a-z]{2,})\b", story):
        w = m.group(1)
        if w not in STOP:
            c[w] += 1
    return [w for w, _ in c.most_common(k)]


def task_cue(task, story):
    names = story_names(story, 1)
    return {
        "next": "",
        "dialogue": ' "',
        "twist": " But then",
        "action": " Suddenly,",
        "memory": f" {names[0] if names else 'She'} remembered",
        # post and script tasks (Post Steering)
        "hook": "\n\n",
        "story": " Last year, I",
        "insight": " The lesson:",
        "proof": " The numbers:",
        "cta": " What",
        "beat": "\n",
        "visual": "\n[",
        "caption": "\n[On screen:",
    }.get(task, "")


@app.post("/predict")
def predict(req: PredictReq):
    with LOCK:
        try:
            reset_state()
            story = req.story.rstrip()
            cue = task_cue(req.task, story)
            ids, offsets = encode(story)
            _, _, box_pos = apply_request_state(req, ids, offsets)
            bias = S.box_bias
            S.bias_keys = None
            delta, _, _ = build_delta(story, box_pos, req.vectors, req.box_steer, req.alpha, req.max_push)
            S.bias_keys, S.box_bias, S.delta = box_pos, bias, delta
            full_ids = encode(story + cue)[0]
            n = max(1, min(6, req.n))
            L = 8
            with torch.no_grad():
                out = LM(torch.tensor([full_ids] * n, device=DEVICE), use_cache=True)
                past, logits = out.past_key_values, out.logits[:, -1]
                gens = [[] for _ in range(n)]
                lps = [[] for _ in range(n)]
                done = [False] * n
                for _ in range(26):
                    nxt = sample(logits, 0.95, req.top_p)
                    lp = torch.log_softmax(logits.float(), -1).gather(-1, nxt[:, None]).squeeze(-1)
                    for i in range(n):
                        if done[i]:
                            continue
                        t = int(nxt[i])
                        if t in EOS:
                            done[i] = True
                            continue
                        gens[i].append(t)
                        lps[i].append(float(lp[i]))
                        txt = TOK.decode(gens[i], skip_special_tokens=True)
                        if "\n" in txt or (len((cue + txt).split()) >= 5 and re.search(r"[.!?][\"'”’)]*\s*$", txt)):
                            done[i] = True
                    if all(done):
                        break
                    out = LM(nxt[:, None], past_key_values=past, use_cache=True)
                    past, logits = out.past_key_values, out.logits[:, -1]
            preds, seen = [], set()
            for i in range(n):
                txt = (cue.lstrip("\n") + TOK.decode(gens[i], skip_special_tokens=True)).split("\n")[0].strip()
                m = re.search(r"^.*?[.!?][\"'”’)]*(?=\s|$)", txt)
                if m and len(m.group(0).split()) >= 3:
                    txt = m.group(0)
                key = re.sub(r"\W+", " ", txt.lower()).strip()
                if len(txt.split()) < 4 or key in seen:
                    continue
                seen.add(key)
                score = sum(lps[i][:L]) / max(1, len(lps[i][:L]))
                preds.append({"text": txt, "lp": score})
            if preds:
                mx = max(p["lp"] for p in preds)
                ex = [math.exp((p["lp"] - mx) * L) for p in preds]
                tot = sum(ex)
                for p, e in zip(preds, ex):
                    p["p"] = round(e / tot, 3)
                    p["lp"] = round(p["lp"], 3)
            preds.sort(key=lambda p: -p["p"])
            return {"predictions": preds, "cue": cue}
        finally:
            reset_state()


FIXED_AXES = [
    {"name": "tone", "poles": ["wry", "tender", "somber", "wondrous"]},
    {"name": "tension", "poles": ["relaxed", "strained"]},
    {"name": "pace", "poles": ["lingering", "brisk"]},
    {"name": "mode", "poles": ["description", "action", "dialogue"]},
    {"name": "distance", "poles": ["close", "distant"]},
]


@app.post("/axes")
def axes(req: AxesReq):
    names = story_names(req.story, 2)
    focus = {"name": "focus", "poles": (names + ["narrator"]) if names else ["protagonist", "narrator"]}
    return {"axes": FIXED_AXES[:2] + [focus] + FIXED_AXES[2:]}


app.mount("/", StaticFiles(directory=str(Path(__file__).resolve().parent.parent), html=True), name="page")

if __name__ == "__main__":
    import uvicorn

    uvicorn.run(app, host="0.0.0.0", port=PORT, log_level="warning")
