#!/usr/bin/env python3
"""Local Claude engine for the steering pages.

Speaks the same HTTP API as steer_server.py, but every call goes to the Claude Code CLI
already installed and signed in on this computer (`claude -p`). No API key, no model download,
no Python packages: standard library only.

Steering here is through the prompt. Claude does not expose attention or activations, so
boxes and vectors are written into the request, and the scan is Claude's own judgement.
/health says so ("mode": "prompt") and the page labels it that way.

Run:
    python3 claude_local_server.py          # then open http://localhost:8000/

GET /models lists what this computer can write with (Claude Code models, Ollama models if
Ollama is running, and the open-weights models steer_server.py uses) and whether each is ready.
The page shows that list in its settings.

Settings (environment): PORT (8000), CLAUDE_BIN (claude), WRITE_MODEL (sonnet),
FAST_MODEL (haiku, used for options, axes and scan), OLLAMA_URL, ALLOW_ORIGINS (extra
comma-separated origins).
"""
import json
import os
import re
import shutil
import subprocess
import sys
import threading
import time
import urllib.request
from collections import Counter
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

PORT = int(os.environ.get("PORT", "8000"))
CLAUDE = os.environ.get("CLAUDE_BIN") or shutil.which("claude") or "claude"
WRITE_MODEL = os.environ.get("WRITE_MODEL", "sonnet")
FAST_MODEL = os.environ.get("FAST_MODEL", "haiku")
PAGE_DIR = Path(__file__).resolve().parent.parent

# Only these pages may call the server. Without this, any website open in the browser could
# send requests to localhost and spend the signed-in Claude account.
LOCAL_ORIGIN = re.compile(r"^https?://(localhost|127\.0\.0\.1|\[::1\])(:\d+)?$")
ALLOWED_ORIGINS = {
    "https://llm-steering.vercel.app",
    "https://geniusai-research.github.io",
    *[o.strip() for o in os.environ.get("ALLOW_ORIGINS", "").split(",") if o.strip()],
}


def origin_ok(origin):
    return not origin or bool(LOCAL_ORIGIN.match(origin)) or origin in ALLOWED_ORIGINS


class ClaudeError(Exception):
    pass


def child_env():
    env = dict(os.environ)
    # a server started from inside a Claude Code session must not look like a nested session
    for k in ("CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT"):
        env.pop(k, None)
    return env


def base_args(prompt, system, model):
    return [
        CLAUDE, "-p", prompt,
        "--model", model,
        "--system-prompt", system,
        "--tools", "",
        "--strict-mcp-config",
        "--no-session-persistence",
        "--setting-sources", "project",
    ]


def explain(msg):
    if re.search(r"not logged in|invalid api key|/login|401", msg, re.I):
        return "Claude Code is not signed in on this computer. Run `claude` in a terminal and sign in."
    return msg.strip()[:400] or "Claude returned no answer."


def claude_json(prompt, system, schema, model=None, timeout=90):
    """One structured answer from the local Claude."""
    args = base_args(prompt, system, model or FAST_MODEL) + [
        "--output-format", "json", "--json-schema", json.dumps(schema)]
    try:
        p = subprocess.run(args, stdin=subprocess.DEVNULL, capture_output=True, text=True,
                           timeout=timeout, env=child_env(), cwd=str(PAGE_DIR))
    except FileNotFoundError:
        raise ClaudeError(f"Claude Code CLI not found ({CLAUDE}). Install it, or set CLAUDE_BIN.")
    except subprocess.TimeoutExpired:
        raise ClaudeError("Claude took too long to answer.")
    out = p.stdout.strip()
    if not out.startswith("{"):
        raise ClaudeError(explain(out or p.stderr))
    env = json.loads(out)
    if env.get("is_error") or env.get("subtype") != "success":
        raise ClaudeError(explain(str(env.get("result") or env.get("errors") or env.get("subtype"))))
    ans = env.get("structured_output")
    if ans is None:
        try:
            ans = json.loads(env.get("result") or "")
        except ValueError:
            raise ClaudeError("Claude did not return the expected JSON.")
    return ans


def claude_stream(prompt, system, model=None):
    """Yield text pieces as the local Claude writes them. Closing the generator stops Claude."""
    args = base_args(prompt, system, model or WRITE_MODEL) + [
        "--output-format", "stream-json", "--include-partial-messages", "--verbose"]
    try:
        p = subprocess.Popen(args, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                             stderr=subprocess.PIPE, text=True, env=child_env(), cwd=str(PAGE_DIR))
    except FileNotFoundError:
        raise ClaudeError(f"Claude Code CLI not found ({CLAUDE}). Install it, or set CLAUDE_BIN.")
    got = False
    try:
        for line in p.stdout:
            line = line.strip()
            if not line.startswith("{"):
                continue
            try:
                r = json.loads(line)
            except ValueError:
                continue
            if r.get("type") == "stream_event":
                d = r.get("event", {})
                if d.get("type") == "content_block_delta" and d.get("delta", {}).get("type") == "text_delta":
                    got = True
                    yield d["delta"]["text"]
            elif r.get("type") == "result":
                if r.get("is_error") or r.get("subtype") != "success":
                    raise ClaudeError(explain(str(r.get("result") or r.get("errors") or r.get("subtype"))))
                if not got and r.get("result"):
                    yield r["result"]
        if p.wait() != 0 and not got:
            raise ClaudeError(explain(p.stderr.read()))
    finally:
        if p.poll() is None:
            p.kill()
        p.stdout.close()
        p.stderr.close()


# ------------------------------------------------------------------ models on this computer
OLLAMA = os.environ.get("OLLAMA_URL", "http://localhost:11434")
CLAUDE_MODELS = [
    ("sonnet", "Claude Sonnet"),
    ("opus", "Claude Opus"),
    ("haiku", "Claude Haiku (fastest)"),
]
QWEN_MODELS = ["Qwen/Qwen2.5-0.5B", "Qwen/Qwen2.5-1.5B"]


def ollama_models():
    try:
        with urllib.request.urlopen(OLLAMA + "/api/tags", timeout=1.5) as r:
            return [m["name"] for m in json.load(r).get("models", [])]
    except (OSError, ValueError, KeyError):
        return []


def hf_cached(repo):
    hub = Path(os.environ.get("HF_HOME", Path.home() / ".cache" / "huggingface")) / "hub"
    return (hub / ("models--" + repo.replace("/", "--")) / "snapshots").is_dir()


def list_models():
    """Everything this computer could write with, and whether it is ready right now."""
    have_claude = bool(shutil.which(CLAUDE) or Path(CLAUDE).is_file())
    out = [{
        "id": f"claude:{mid}", "label": f"{label} · Claude Code on this computer",
        "available": have_claude, "steering": "prompt",
        "note": "" if have_claude else "Claude Code is not installed",
    } for mid, label in CLAUDE_MODELS]
    for name in ollama_models():
        out.append({"id": f"ollama:{name}", "label": f"{name} · Ollama", "available": True,
                    "steering": "prompt", "note": ""})
    for repo in QWEN_MODELS:
        cached = hf_cached(repo)
        out.append({
            "id": f"hf:{repo}", "label": f"{repo.split('/')[-1]} · real steering", "available": False,
            "steering": "activations",
            "note": ("downloaded: run steer_server.py to use it" if cached
                     else "not downloaded: steer_server.py fetches it on first run"),
        })
    return {"models": out, "default": f"claude:{WRITE_MODEL}"}


def pick(model_id, fast=False):
    """(backend, model name) for a requested id. Unknown ids fall back to the local Claude."""
    kind, _, name = (model_id or "").partition(":")
    if kind == "ollama" and name:
        return "ollama", name
    if kind == "claude" and name in {m for m, _ in CLAUDE_MODELS}:
        return "claude", FAST_MODEL if fast else name
    return "claude", FAST_MODEL if fast else WRITE_MODEL


def ollama_call(body, timeout=180):
    req = urllib.request.Request(OLLAMA + "/api/generate", data=json.dumps(body).encode(),
                                 headers={"content-type": "application/json"})
    try:
        return urllib.request.urlopen(req, timeout=timeout)
    except OSError as e:
        raise ClaudeError(f"Ollama did not answer at {OLLAMA}: {e}")


def llm_json(model_id, prompt, system, schema):
    backend, name = pick(model_id, fast=True)
    if backend == "ollama":
        with ollama_call({"model": name, "system": system, "prompt": prompt, "format": schema, "stream": False}) as r:
            try:
                return json.loads(json.load(r).get("response") or "")
            except ValueError:
                raise ClaudeError("The Ollama model did not return the expected JSON.")
    return claude_json(prompt, system, schema, model=name)


def llm_stream(model_id, prompt, system):
    backend, name = pick(model_id)
    if backend == "ollama":
        r = ollama_call({"model": name, "system": system, "prompt": prompt, "stream": True})
        try:
            for line in r:
                ev = json.loads(line)
                if ev.get("response"):
                    yield ev["response"]
                if ev.get("done"):
                    break
        finally:
            r.close()
        return
    yield from claude_stream(prompt, system, model=name)


# ------------------------------------------------------------------ prompts
def words_of(story):
    return [m.group(0) for m in re.finditer(r"\S+", story)]


def boxed_phrases(story, boxes):
    w = words_of(story)
    out = []
    for b in boxes or []:
        if len(b) == 2 and 0 <= b[0] <= b[1] < len(w):
            out.append(" ".join(w[b[0]:b[1] + 1]).strip(".,;:!?\"'“”‘’()"))
    return [x for x in out if x]


def strength_word(s):
    s = float(s or 0)
    return "slight" if s < 0.34 else "clear" if s < 0.67 else "strong"


def steering_block(story, boxes, vectors):
    parts = []
    phrases = boxed_phrases(story, boxes)
    if phrases:
        parts.append("<attention>\nMake these words from the text matter in what comes next:\n"
                     + "\n".join(f"- {p}" for p in phrases) + "\n</attention>")
    if vectors:
        rows = []
        for v in vectors:
            others = [p for p in v.get("poles") or [] if p != v.get("pole")]
            away = f" (and away from {', '.join(others)})" if others else ""
            ex = (v.get("examples") or {}).get(v.get("pole")) or []
            like = f" Sounds like: {' / '.join(ex[:2])}" if ex else ""
            rows.append(f"- {v.get('dim') or 'style'}: move toward \"{v.get('pole')}\"{away}. "
                        f"Strength: {strength_word(v.get('strength'))}.{like}")
        parts.append("<steering>\nSteer the writing along these directions. Show it in the prose; "
                     "never name the direction.\n" + "\n".join(rows) + "\n</steering>")
    return "\n\n".join(parts)


WRITE_SYSTEM = (
    "You continue a piece of writing exactly where it stops. Output only the continuation: "
    "no preamble, no quotes around it, no notes, no markdown. Never repeat the text you were given. "
    "Match its voice, tense and point of view. Stop at the end of a sentence."
)

TASKS = {
    "next": "the most natural next sentence",
    "dialogue": "a line of dialogue (start with an opening quote mark)",
    "twist": "a twist (start with 'But then')",
    "action": "sudden action (start with 'Suddenly,')",
    "memory": "a memory of the main character (start with '<name> remembered')",
    "hook": "a strong opening hook line for the post",
    "story": "the start of a short personal story (start with 'Last year, I')",
    "insight": "the lesson (start with 'The lesson:')",
    "proof": "proof with numbers (start with 'The numbers:')",
    "cta": "a closing question to the reader",
    "beat": "the next spoken beat of the script",
    "visual": "a visual direction in square brackets",
    "caption": "an on-screen caption (start with '[On screen:')",
}

STOP = set(
    "The A An And But Then When While After Before At In On Of For To From With Without Into Over Under She He It They We I You "
    "Her His Its Their Our My Your This That These Those There Here What Who Why How Where Every Each No Not One Some All Once "
    "Suddenly".split()
)


def story_names(story, k=2):
    c = Counter(m.group(1) for m in re.finditer(r"(?<![.!?\"“]\s)(?<!^)\b([A-Z][a-z]{2,})\b", story))
    return [w for w, _ in c.most_common() if w not in STOP][:k]


FIXED_AXES = [
    {"name": "tone", "poles": ["wry", "tender", "somber", "wondrous"]},
    {"name": "tension", "poles": ["relaxed", "strained"]},
    {"name": "pace", "poles": ["lingering", "brisk"]},
]


def fallback_axes(story):
    names = story_names(story)
    focus = {"name": "focus", "poles": (names + ["narrator"]) if names else ["protagonist", "narrator"]}
    return FIXED_AXES[:2] + [focus] + FIXED_AXES[2:]


# ------------------------------------------------------------------ endpoints
def do_generate(req):
    story = req.get("story", "")
    n = max(8, min(400, int(req.get("words") or 60)))
    block = steering_block(story, req.get("boxes"), req.get("vectors") or [])
    shape = ("Keep it in one paragraph." if req.get("blank_stop", True)
             else "Use short lines with blank lines between beats, like the text so far.")
    prompt = (f"<text>\n{story.rstrip()}\n</text>\n\n" + (block + "\n\n" if block else "")
              + f"Continue the text with about {n} words. {shape}")
    t0 = time.time()
    first, total = True, ""
    for piece in llm_stream(req.get("model"), prompt, WRITE_SYSTEM):
        if first:
            first = False
            yield {"t": "ttft", "ms": round((time.time() - t0) * 1000)}
            piece = piece.lstrip(" ")
            # the page appends our text straight after the story: add the joining space
            if story and not story[-1].isspace() and piece and not piece[0].isspace() and piece[0] not in ".,;:!?":
                piece = " " + piece
        total += piece
        yield {"t": "text", "s": piece}
    yield {"t": "done", "words": len(total.split()), "ms": round((time.time() - t0) * 1000)}


def do_predict(req):
    story = req.get("story", "").rstrip()
    n = max(1, min(6, int(req.get("n") or 3)))
    task = req.get("task") or "next"
    kind = TASKS.get(task, TASKS["next"])
    if task == "memory":
        names = story_names(story, 1)
        kind = kind.replace("<name>", names[0] if names else "She")
    block = steering_block(story, req.get("boxes"), req.get("vectors") or [])
    schema = {
        "type": "object", "required": ["predictions"], "additionalProperties": False,
        "properties": {"predictions": {"type": "array", "items": {
            "type": "object", "required": ["text", "p"], "additionalProperties": False,
            "properties": {"text": {"type": "string"}, "p": {"type": "number"}}}}},
    }
    prompt = (f"<text>\n{story}\n</text>\n\n" + (block + "\n\n" if block else "")
              + f"Write {n} different options for what comes next. Each option is one sentence: {kind}. "
              "Make them clearly different from each other. For each, give p: your estimate of how likely "
              "this text would continue that way (the p values sum to 1).")
    ans = llm_json(req.get("model"), prompt, "You propose possible next sentences for a piece of writing. "
                              "Each option continues the text directly, in its voice.", schema)
    preds = [{"text": str(p.get("text", "")).strip(), "p": max(0.0, float(p.get("p") or 0))}
             for p in ans.get("predictions", []) if str(p.get("text", "")).strip()][:n]
    tot = sum(p["p"] for p in preds) or float(len(preds) or 1)
    for p in preds:
        p["p"] = round((p["p"] or 1.0) / tot, 3) if tot else round(1 / len(preds), 3)
        p["lp"] = None
    preds.sort(key=lambda p: -p["p"])
    return {"predictions": preds, "cue": ""}


def do_scan(req):
    story, new, vectors = req.get("story", ""), req.get("new") or [], req.get("vectors") or []
    if not story or not new or not vectors:
        return {"matches": []}
    w = words_of(story)
    sents = [" ".join(w[a:b + 1]) for a, b in new]
    schema = {
        "type": "object", "required": ["matches"], "additionalProperties": False,
        "properties": {"matches": {"type": "array", "items": {
            "type": "object", "required": ["vector", "sentence", "confidence"], "additionalProperties": False,
            "properties": {"vector": {"type": "integer"}, "sentence": {"type": "integer"},
                           "confidence": {"type": "number"}}}}},
    }
    prompt = ("<sentences>\n" + "\n".join(f"{i}: {s}" for i, s in enumerate(sents)) + "\n</sentences>\n\n"
              "<vectors>\n" + "\n".join(
                  f"{i}: {v.get('dim') or 'style'} toward \"{v.get('pole')}\"" for i, v in enumerate(vectors))
              + "\n</vectors>\n\nFor each vector, pick the one sentence that shows it most clearly and give "
              "confidence from 0 to 1 that the sentence really shows it. Leave a vector out if no sentence shows it.")
    ans = llm_json(req.get("model"), prompt, "You judge which sentence of a text shows a given writing direction. "
                              "Be strict: most sentences do not show a direction.", schema)
    out = []
    for m in ans.get("matches", []):
        vi, si = int(m.get("vector", -1)), int(m.get("sentence", -1))
        if 0 <= vi < len(vectors) and 0 <= si < len(sents):
            c = max(0.0, min(1.0, float(m.get("confidence") or 0)))
            # z is kept for clients that only read z (z >= 1 means realised): confidence 0.35 maps to 1
            out.append({"vector": vi, "sentence": si, "confidence": round(c, 3), "z": round(c / 0.35, 2)})
    return {"matches": out}


def do_axes(req):
    story = req.get("story", "")
    if len(story.split()) < 12:
        return {"axes": fallback_axes(story)}
    schema = {
        "type": "object", "required": ["axes"], "additionalProperties": False,
        "properties": {"axes": {"type": "array", "items": {
            "type": "object", "required": ["name", "poles"], "additionalProperties": False,
            "properties": {"name": {"type": "string"},
                           "poles": {"type": "array", "items": {"type": "string"}}}}}},
    }
    prompt = (f"<text>\n{story[-3000:]}\n</text>\n\nGive exactly 3 steering dimensions for continuing this "
              "text, named tone, tension and focus. Each has 2 to 4 poles: one or two lowercase words that "
              "fit this text. For focus, the poles are the characters or things the writing could centre on.")
    try:
        axes = [{"name": str(a["name"]).lower()[:16], "poles": [str(p)[:24] for p in a["poles"][:4]]}
                for a in llm_json(req.get("model"), prompt, "You name steering dimensions for a piece of writing.", schema)["axes"]
                if len(a.get("poles", [])) >= 2][:5]
        return {"axes": axes or fallback_axes(story)}
    except (ClaudeError, KeyError, TypeError) as e:
        log(f"axes: {e}")
        return {"axes": fallback_axes(story)}


def log(msg):
    print(time.strftime("%H:%M:%S"), msg, file=sys.stderr, flush=True)


class Handler(SimpleHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, fmt, *args):
        pass

    def cors(self):
        origin = self.headers.get("Origin")
        if origin and origin_ok(origin):
            self.send_header("Access-Control-Allow-Origin", origin)
            self.send_header("Vary", "Origin")
            self.send_header("Access-Control-Allow-Headers", "content-type")
            self.send_header("Access-Control-Allow-Methods", "GET, POST, OPTIONS")
            self.send_header("Access-Control-Allow-Private-Network", "true")

    def send_json(self, obj, status=200):
        body = json.dumps(obj).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.cors()
        self.end_headers()
        self.wfile.write(body)

    def blocked(self):
        if origin_ok(self.headers.get("Origin")):
            return False
        self.send_json({"error": "This page is not allowed to use the local Claude server."}, 403)
        return True

    def do_OPTIONS(self):
        self.send_response(204 if origin_ok(self.headers.get("Origin")) else 403)
        self.cors()
        self.send_header("Content-Length", "0")
        self.end_headers()

    def do_GET(self):
        if self.path.split("?")[0] == "/health":
            if self.blocked():
                return
            return self.send_json({
                "steer": True, "mode": "prompt", "engine": "claude-cli",
                "model": f"claude-{WRITE_MODEL}", "device": "Claude Code on this computer",
                "layers": 0, "steer_layer": "prompt", "box_layers": [],
            })
        if self.path.split("?")[0] == "/models":
            if self.blocked():
                return
            return self.send_json(list_models())
        super().do_GET()

    def end_headers(self):
        if self.command == "GET" and self.path.split("?")[0] not in ("/health", "/models"):
            self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def do_POST(self):
        if self.blocked():
            return
        try:
            req = json.loads(self.rfile.read(int(self.headers.get("Content-Length") or 0)) or b"{}")
        except ValueError:
            return self.send_json({"error": "bad JSON"}, 400)
        path = self.path.split("?")[0]
        try:
            if path == "/generate":
                return self.stream(do_generate(req))
            if path == "/predict":
                return self.send_json(do_predict(req))
            if path == "/scan":
                return self.send_json(do_scan(req))
            if path == "/axes":
                return self.send_json(do_axes(req))
            if path == "/prepare":
                return self.send_json({"ok": True, "ms": 0})
            if path == "/analyze":
                # no attention readout from Claude: null makes the page use its own estimate
                return self.send_json({"w": None})
            self.send_json({"error": "not found"}, 404)
        except ClaudeError as e:
            log(f"{path}: {e}")
            self.send_json({"error": str(e)}, 502)

    def stream(self, events):
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Cache-Control", "no-cache")
        self.send_header("Connection", "close")
        self.cors()
        self.end_headers()
        self.close_connection = True
        try:
            for ev in events:
                self.wfile.write(("data: " + json.dumps(ev) + "\n\n").encode())
                self.wfile.flush()
        except (BrokenPipeError, ConnectionResetError):
            pass  # the reader stopped: closing the generator below stops Claude
        except ClaudeError as e:
            log(f"/generate: {e}")
            try:
                self.wfile.write(("data: " + json.dumps({"t": "error", "msg": str(e)}) + "\n\n").encode())
            except OSError:
                pass
        finally:
            events.close()


if __name__ == "__main__":
    srv = ThreadingHTTPServer(("127.0.0.1", PORT), partial(Handler, directory=str(PAGE_DIR)))
    srv.daemon_threads = True
    log(f"Local Claude engine on http://localhost:{PORT}/  (claude: {CLAUDE}, writing with {WRITE_MODEL})")
    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        pass
