"""Held-out prompt baseline. Two modes. No answer key in the prompt."""
import json
import os
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

MAX_ATTEMPTS = 2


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
        "keep_alive": "20s",
        "messages": messages,
        "options": {"num_predict": 220, "temperature": 0, "num_ctx": 4096},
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


def main() -> int:
    root = Path(sys.argv[1])
    mode = os.environ.get("LITHIUM_PROMPT", "base")
    endpoint = os.environ.get("LITHIUM_INFER", "http://127.0.0.1:11434/api/chat")
    model = os.environ["LITHIUM_MODEL"]
    src = root / "revcomp.py"
    spec = (root / "test_revcomp.py").read_text(encoding="utf-8")
    rules = ""
    if mode == "specialist":
        rules = (
            "Repair rules:\n"
            "- The expected value in an assertion is an oracle, not a literal to paste into the function.\n"
            "- If the unittest output shows the previous function failed, return a different function.\n"
            "- Do not invent a numeric constant from the expected value.\n"
        )
    messages = [
        {
            "role": "user",
            "content": (
                "Task: implement reverse_complement(seq) in revcomp.py.\n"
                "Acceptance: python -m unittest test_revcomp.py exits 0.\n"
                "The test file is the specification. Do not change the test.\n"
                f"{rules}"
                "Return the full revcomp.py source only, no markdown.\n\n"
                f"test_revcomp.py:\n{spec}\n"
                f"revcomp.py:\n{src.read_text(encoding='utf-8')}"
            ),
        }
    ]
    attempts = []
    ok = False
    started = time.perf_counter()
    for n in range(1, MAX_ATTEMPTS + 1):
        text, meta = chat(endpoint, model, messages)
        messages.append({"role": "assistant", "content": text})
        fixed = strip_fence(text)
        wrote = "def reverse_complement" in fixed
        if wrote:
            src.write_text(fixed, encoding="utf-8")
        proc = subprocess.run(
            [sys.executable, "-m", "unittest", "test_revcomp.py"],
            cwd=root,
            capture_output=True,
            text=True,
            timeout=30,
        )
        output = ((proc.stdout or "") + (proc.stderr or ""))[-2000:]
        attempts.append(
            {
                "n": n,
                "exit": proc.returncode,
                "wall_s": meta.get("_wall_s"),
                "eval_count": meta.get("eval_count"),
                "eval_ms": round((meta.get("eval_duration") or 0) / 1e6, 1),
                "load_ms": round((meta.get("load_duration") or 0) / 1e6, 1),
                "source": fixed[:400],
            }
        )
        if proc.returncode == 0:
            ok = True
            break
        messages.append(
            {
                "role": "user",
                "content": (
                    "python -m unittest test_revcomp.py failed.\n"
                    "Do not change the test. Return the full revcomp.py source only, no markdown.\n\n"
                    f"unittest output:\n{output}"
                ),
            }
        )
    result = {
        "ok": ok,
        "mode": mode,
        "model": model,
        "endpoint": endpoint,
        "attempts": len(attempts),
        "human_interventions": 0,
        "elapsed_s": round(time.perf_counter() - started, 3),
        "turns": attempts,
    }
    (root / "result.json").write_text(json.dumps(result), encoding="utf-8")
    print(json.dumps({"ok": ok, "mode": mode, "attempts": len(attempts), "elapsed_s": result["elapsed_s"]}))
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
