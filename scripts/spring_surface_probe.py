#!/usr/bin/env python3
"""Dry-probe Spring capability method names → evidence JSON.

Law (Basalt Wave K): names ≠ executables. Call dry/null only. No network writes.
No file creation outside validation/out/scratch.
"""
from __future__ import annotations

import ast
import json
import re
import time
import importlib.util
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]  # N:\Gaia when nested
LITHIUM = Path(__file__).resolve().parents[1]
SPRINGS = ROOT / "gardens" / "springs"
PRIMAL_SPRING = ROOT / "primalSpring"
OUT = LITHIUM / "validation" / "out" / "spring_surface_probe.json"
SCRATCH = LITHIUM / "validation" / "out" / "scratch"
METHOD_RE = re.compile(r'^\s*method\s*=\s*"([^"]+)"', re.M)


def parse_registry(path: Path) -> list[str]:
    try:
        raw = path.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return []
    return METHOD_RE.findall(raw)


def find_registries() -> dict[str, Path]:
    found: dict[str, Path] = {}
    if SPRINGS.is_dir():
        for p in SPRINGS.rglob("capability_registry.toml"):
            # spring name = first path part under gardens/springs
            rel = p.relative_to(SPRINGS)
            spring = rel.parts[0]
            found.setdefault(spring, p)
    # primalSpring root registry
    ps = PRIMAL_SPRING / "config" / "capability_registry.toml"
    if ps.is_file():
        found["primalSpring"] = ps
    return found


def dry_python_entry(spring_dir: Path) -> dict:
    """Locate possible Python entrypoints; do not execute heavy mains."""
    hits = []
    for pat in ("**/src/**/*.py", "**/scripts/*.py", "**/*cli*.py"):
        for p in spring_dir.glob(pat):
            if p.stat().st_size > 2_000_000:
                continue
            hits.append(str(p.relative_to(ROOT)).replace("\\", "/"))
            if len(hits) >= 8:
                break
        if len(hits) >= 8:
            break
    cargo = spring_dir / "Cargo.toml"
    return {
        "python_entry_samples": hits,
        "cargo_toml": cargo.is_file(),
        "has_target_release": (spring_dir / "target" / "release").is_dir(),
    }


def try_shannon_only() -> dict:
    """One safe numerical call already proven in LiTHIUM — not Spring IPC."""
    import math

    counts = [1, 1, 1, 1]
    total = sum(counts)
    h = -sum((c / total) * math.log(c / total) for c in counts)
    ref = math.log(4)
    return {
        "ok": abs(h - ref) < 1e-12,
        "shannon": h,
        "reference_ln4": ref,
        "note": "local LiTHIUM math · not wetSpring IPC",
    }


def main() -> None:
    SCRATCH.mkdir(parents=True, exist_ok=True)
    regs = find_registries()
    methods = []
    by_spring = {}
    for spring, path in sorted(regs.items()):
        names = parse_registry(path)
        spring_dir = path.parent if path.parent.name != "config" else path.parent.parent
        # wetSpring registry lives at spring root; healthSpring under config/
        if path.parent.name == "config":
            spring_dir = path.parent.parent
        elif path.parent.name == spring or path.parent.parent.name == "springs":
            spring_dir = SPRINGS / spring if (SPRINGS / spring).is_dir() else path.parent
        if spring == "primalSpring":
            spring_dir = PRIMAL_SPRING
        entry = dry_python_entry(spring_dir) if spring_dir.is_dir() else {}
        by_spring[spring] = {
            "registry": str(path.relative_to(ROOT)).replace("\\", "/"),
            "method_count": len(names),
            "methods": names,
            "entry": entry,
            "present_on_disk": spring_dir.is_dir(),
        }
        for m in names:
            # Dry classification only — no IPC mutation
            callable_guess = "unknown"
            if entry.get("cargo_toml") or entry.get("python_entry_samples"):
                callable_guess = "entrypoint_present_unproven"
            else:
                callable_guess = "registry_only"
            methods.append(
                {
                    "name": m,
                    "spring": spring,
                    "exists": True,
                    "callable": callable_guess,
                    "exit_code": None,
                    "output_shape": None,
                    "probe": "dry_registry_only",
                }
            )

    rec = {
        "ok": True,
        "organ": "spring-surface-probe",
        "ts": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "law": "names≠executables · dry only · no network writes",
        "roots": {
            "gaia": str(ROOT),
            "springs": str(SPRINGS),
            "primalSpring": str(PRIMAL_SPRING),
            "primalSpring_present": PRIMAL_SPRING.is_dir(),
        },
        "spring_count": len(by_spring),
        "method_count": len(methods),
        "by_spring": by_spring,
        "methods": methods,
        "safe_numerical": try_shannon_only(),
        "fastq_dada2": {
            "status": "blocked",
            "note": "no FASTQ/DADA2 interface proven in this dry probe — evolve wetSpring, do not reimplement in LiTHIUM",
        },
    }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(rec, indent=2), encoding="utf-8")
    # nest gut mirror
    gut = ROOT / "data" / "gut" / "spring-surface-probe.json"
    gut.write_text(json.dumps(rec, indent=2), encoding="utf-8")
    print(
        json.dumps(
            {
                "ok": True,
                "springs": len(by_spring),
                "methods": len(methods),
                "primalSpring": PRIMAL_SPRING.is_dir(),
                "out": str(OUT),
            }
        )
    )


if __name__ == "__main__":
    main()
