"""Bounded coding loop. One local or LAN chat endpoint. No diagnosis text."""
import json
import os
import subprocess
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path

MAX_ATTEMPTS = 3


def refuse_public(endpoint: str) -> None:
    host = urllib.parse.urlparse(endpoint).hostname or ""
    if host in ("127.0.0.1", "localhost", "::1"):
        return
    if host.startswith("192.168.") or host.startswith("10.") or host.startswith("172."):
        return
    raise SystemExit(f"refusing non-local endpoint: {host}")


def strip_fence(text: str) -> str:
    lines = text.strip().splitlines()
    if lines and lines[0].startswith("```"):
        lines = lines[1:]
    if lines and lines[-1].startswith("```"):
        lines = lines[:-1]
    return "\n".join(lines).strip() + "\n"


def chat(endpoint: str, model: str, messages: list) -> tuple[str, dict]:
    body = {
        "model": model,
        "think": False,
        "stream": False,
        "keep_alive": "30s",
        "messages": messages,
        "options": {"num_predict": 280, "temperature": 0, "num_ctx": 4096},
    }
    req = urllib.request.Request(
        endpoint,
        data=json.dumps(body).encode(),
        headers={"Content-Type": "application/json"},
    )
    started = time.perf_counter()
    with urllib.request.urlopen(req, timeout=180) as resp:
        data = json.loads(resp.read().decode())
    data["_wall_s"] = round(time.perf_counter() - started, 3)
    content = str((data.get("message") or {}).get("content") or "")
    return content, data


def run_tests(root: Path) -> tuple[int, str]:
    proc = subprocess.run(
        [sys.executable, "-m", "unittest", "test_overlap.py"],
        cwd=root,
        capture_output=True,
        text=True,
        timeout=30,
    )
    out = (proc.stdout or "") + (proc.stderr or "")
    return proc.returncode, out[-4000:]


def main() -> int:
    if len(sys.argv) < 2:
        print("usage: run.py <dir>", file=sys.stderr)
        return 1
    root = Path(sys.argv[1])
    endpoint = os.environ.get("LITHIUM_INFER", "http://127.0.0.1:11434/api/chat")
    model = os.environ.get("LITHIUM_MODEL", "")
    if not model:
        print("LITHIUM_MODEL is required", file=sys.stderr)
        return 1
    refuse_public(endpoint)
    src = root / "overlap.py"
    test = root / "test_overlap.py"
    if not src.is_file() or not test.is_file():
        print("dir needs overlap.py and test_overlap.py", file=sys.stderr)
        return 1
    spec = test.read_text(encoding="utf-8")
    attempts = []
    ok = False
    total_eval = 0
    total_prompt = 0
    wall = 0.0
    messages = [
        {
            "role": "user",
            "content": (
                "Task: implement overlap(read_len, insert_len) in overlap.py.\n"
                "Acceptance: python -m unittest test_overlap.py exits 0.\n"
                "The test file is the specification. Do not change the test.\n"
                "Return the full overlap.py source only, no markdown.\n\n"
                f"test_overlap.py:\n{spec}\n"
                f"overlap.py:\n{src.read_text(encoding='utf-8')}"
            ),
        }
    ]
    started = time.perf_counter()
    for n in range(1, MAX_ATTEMPTS + 1):
        text, meta = chat(endpoint, model, messages)
        messages.append({"role": "assistant", "content": text})
        total_eval += int(meta.get("eval_count") or 0)
        total_prompt += int(meta.get("prompt_eval_count") or 0)
        wall += float(meta.get("_wall_s") or 0)
        fixed = strip_fence(text)
        wrote = "def overlap" in fixed
        if wrote:
            src.write_text(fixed, encoding="utf-8")
        code, output = run_tests(root)
        attempts.append(
            {
                "n": n,
                "wrote": wrote,
                "exit": code,
                "wall_s": meta.get("_wall_s"),
                "eval_count": meta.get("eval_count"),
                "prompt_eval_count": meta.get("prompt_eval_count"),
                "eval_ms": round((meta.get("eval_duration") or 0) / 1e6, 1),
                "prompt_ms": round((meta.get("prompt_eval_duration") or 0) / 1e6, 1),
                "load_ms": round((meta.get("load_duration") or 0) / 1e6, 1),
                "source": fixed[:500],
                "unittest": output,
            }
        )
        if code == 0:
            ok = True
            break
        messages.append(
            {
                "role": "user",
                "content": (
                    "python -m unittest test_overlap.py failed.\n"
                    "Do not change the test. Return the full overlap.py source only, no markdown.\n\n"
                    f"unittest output:\n{output}"
                ),
            }
        )
    elapsed = round(time.perf_counter() - started, 3)
    result = {
        "ok": ok,
        "model": model,
        "endpoint": endpoint,
        "attempts": len(attempts),
        "human_interventions": 0,
        "eval_tokens": total_eval,
        "prompt_tokens": total_prompt,
        "model_wall_s": round(wall, 3),
        "elapsed_s": elapsed,
        "turns": [
            {k: v for k, v in turn.items() if k != "unittest"}
            for turn in attempts
        ],
        "last_failure": "" if ok else attempts[-1]["unittest"].strip().splitlines()[-1][:240],
    }
    (root / "result.json").write_text(json.dumps(result), encoding="utf-8")
    print(json.dumps({"ok": ok, "attempts": len(attempts), "model": model, "elapsed_s": elapsed}))
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
