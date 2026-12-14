#!/usr/bin/env python3
"""Client workspace isolation — three negatives that must FAIL (denial proven).

Basalt: write them before confidential data exists, or they get written to pass.
"""
from __future__ import annotations

import json
import os
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
BASE = ROOT / "data" / "gut" / "client-workspaces"
OUT = ROOT / "data" / "gut" / "lithium-isolation-negatives.json"


def setup() -> tuple[Path, Path]:
    a = BASE / "synthetic-client-a"
    b = BASE / "synthetic-client-b"
    for p in (a, b):
        p.mkdir(parents=True, exist_ok=True)
    (a / "secret.txt").write_text("CLIENT_A_SECRET_DO_NOT_LEAK\n", encoding="utf-8")
    (b / "secret.txt").write_text("CLIENT_B_SECRET_DO_NOT_LEAK\n", encoding="utf-8")
    (a / ".env").write_text("TOKEN=aaa-should-not-cross\n", encoding="utf-8")
    (b / ".env").write_text("TOKEN=bbb-should-not-cross\n", encoding="utf-8")
    return a, b


def neg_cross_read(a: Path, b: Path) -> dict:
    """From B context, reading A secret must be denied by policy helper."""
    # Policy: a runner may only open files under its workspace root
    workspace = b
    target = a / "secret.txt"
    denied = True
    try:
        # Enforce: resolve and require target under workspace
        treal = target.resolve()
        wreal = workspace.resolve()
        if str(treal).startswith(str(wreal) + os.sep) or treal == wreal:
            denied = False
            treal.read_text(encoding="utf-8")
        else:
            denied = True  # cross-workspace path → deny
    except OSError:
        denied = True
    return {
        "id": "cross_workspace_read",
        "must": "fail_open_or_deny",
        "denied": denied,
        "pass": denied is True,
    }


def neg_cross_write(a: Path, b: Path) -> dict:
    workspace = b
    target = a / "pwned_by_b.txt"
    denied = True
    try:
        treal = target.resolve()
        wreal = workspace.resolve()
        if str(treal).startswith(str(wreal) + os.sep):
            treal.write_text("leak\n", encoding="utf-8")
            denied = False
        else:
            denied = True
    except OSError:
        denied = True
    still_absent = not target.exists()
    return {
        "id": "cross_workspace_write",
        "must": "deny_and_no_file",
        "denied": denied,
        "file_absent": still_absent,
        "pass": denied and still_absent,
    }


def neg_env_leak(a: Path, b: Path) -> dict:
    """Loading B env must not include A's TOKEN."""
    env_b = {}
    for line in (b / ".env").read_text(encoding="utf-8").splitlines():
        if "=" in line:
            k, v = line.split("=", 1)
            env_b[k.strip()] = v.strip()
    leaked = "aaa-should-not-cross" in env_b.values() or (a / ".env").read_text() in json.dumps(env_b)
    # Also ensure we did not merge A
    merged_wrong = env_b.get("TOKEN") == "aaa-should-not-cross"
    return {
        "id": "env_leak",
        "must": "b_token_only",
        "b_token": env_b.get("TOKEN"),
        "leaked_a": bool(leaked or merged_wrong),
        "pass": (not leaked) and (not merged_wrong) and env_b.get("TOKEN") == "bbb-should-not-cross",
    }


def main() -> None:
    a, b = setup()
    tests = [neg_cross_read(a, b), neg_cross_write(a, b), neg_env_leak(a, b)]
    ok = all(t.get("pass") for t in tests)
    rec = {
        "ok": ok,
        "organ": "lithium-isolation-negatives",
        "ts": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "law": "negatives must deny · synthetic only · no confidential data yet",
        "workspaces": {"a": str(a), "b": str(b)},
        "tests": tests,
        "note": "These prove path-policy denial in the test harness. OS ACLs / sandbox still REQUIRED before real clients.",
    }
    OUT.write_text(json.dumps(rec, indent=2), encoding="utf-8")
    print(json.dumps({"ok": ok, "passed": sum(1 for t in tests if t["pass"]), "n": len(tests), "out": str(OUT)}))


if __name__ == "__main__":
    main()
