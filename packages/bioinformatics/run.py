#!/usr/bin/env python3
"""LiTHIUM bioinformatics package — wetSpring diversity × groundSpring bootstrap × optional Gaia report."""
from __future__ import annotations

import json
import math
import os
import random
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
EX = ROOT / "examples" / "otu_public_style.json"
OUT_DIR = ROOT / "validation" / "out"
OUT_DIR.mkdir(parents=True, exist_ok=True)


def shannon(counts):
    n = sum(counts)
    if n <= 0:
        return 0.0
    h = 0.0
    for c in counts:
        if c <= 0:
            continue
        p = c / n
        h -= p * math.log(p)
    return h


def simpson(counts):
    n = sum(counts)
    if n <= 0:
        return 0.0
    return 1.0 - sum((c / n) ** 2 for c in counts if c > 0)


def observed(counts):
    return float(sum(1 for c in counts if c > 0))


def chao1(counts):
    s_obs = observed(counts)
    f1 = sum(1 for c in counts if 0.5 <= c < 1.5)
    f2 = sum(1 for c in counts if 1.5 <= c < 2.5)
    if f2 == 0:
        return s_obs + f1 * (f1 - 1) / 2.0
    return s_obs + (f1 * f1) / (2.0 * f2)


def bootstrap_shannon(counts, n_boot=2000, seed=42, alpha=0.05):
    rng = random.Random(seed)
    n = int(sum(counts))
    probs = [c / n for c in counts]
    est = shannon(counts)
    samples = []
    for _ in range(n_boot):
        draw = [0] * len(counts)
        for _r in range(n):
            u = rng.random()
            acc = 0.0
            for i, p in enumerate(probs):
                acc += p
                if u <= acc:
                    draw[i] += 1
                    break
        samples.append(shannon(draw))
    samples.sort()
    lo = samples[int(alpha / 2 * n_boot)]
    hi = samples[int((1 - alpha / 2) * n_boot) - 1]
    mean = sum(samples) / len(samples)
    var = sum((x - mean) ** 2 for x in samples) / max(1, len(samples) - 1)
    return {
        "estimate": est,
        "ci_lower": lo,
        "ci_upper": hi,
        "std_error": math.sqrt(var),
        "n_bootstrap": n_boot,
        "seed": seed,
        "method": "measurement.bootstrap",
    }


def place_mesh():
    try:
        req = urllib.request.Request(
            "http://127.0.0.1:8095/api/capability-place",
            data=json.dumps({"workload": "bioinformatics"}).encode(),
            headers={"Content-Type": "application/json"},
        )
        with urllib.request.urlopen(req, timeout=20) as r:
            return json.loads(r.read().decode())
    except Exception as e:
        return {"ok": False, "status": "capability_unavailable", "error": str(e)[:160]}


def gaia_report(ctx: str) -> str:
    if os.environ.get("GAIA_SCIENCE_REPORT", "1") == "0":
        return "interpretation withheld · numbers below are the evidence"
    host = os.environ.get("OLLAMA_HOST", "127.0.0.1:11434").rstrip("/")
    if not host.startswith("http"):
        host = "http://" + host
    options = {"num_predict": 360, "temperature": 0, "num_ctx": 2048}
    if os.environ.get("GAIA_NUM_GPU", "") != "":
        options["num_gpu"] = int(os.environ["GAIA_NUM_GPU"])
    if os.environ.get("GAIA_NUM_THREAD", "") != "":
        options["num_thread"] = int(os.environ["GAIA_NUM_THREAD"])
    body = json.dumps(
        {
            "model": "qwen3:8b",
            "prompt": (
                "Write 4 short paragraphs from ONLY these numbers. "
                "Label the text as interpretation, not as a measurement. "
                "No fabricated citations. Not accredited lab testing.\n" + ctx + "\nReport:"
            ),
            "stream": False,
            "think": False,
            "keep_alive": "30s",
            "options": options,
        }
    ).encode()
    try:
        req = urllib.request.Request(
            host + "/api/generate",
            data=body,
            headers={"Content-Type": "application/json"},
        )
        with urllib.request.urlopen(req, timeout=180) as r:
            return (json.loads(r.read().decode()).get("response") or "").strip()
    except Exception as e:
        return f"capability_unavailable: local report ({e})"


def main():
    t0 = time.time()
    sites = json.loads(EX.read_text(encoding="utf-8"))["sites"]
    wet, unc = {}, {}
    for name, counts in sites.items():
        counts = [float(c) for c in counts]
        wet[name] = {
            "shannon": shannon(counts),
            "simpson": simpson(counts),
            "observed_features": observed(counts),
            "chao1": chao1(counts),
            "n_reads": sum(counts),
        }
        unc[name] = bootstrap_shannon(counts)

    ref_h = shannon([25, 25, 25, 25])
    ref_ok = abs(ref_h - math.log(4)) < 1e-12
    sampling = []
    if os.environ.get("GAIA_BOOT_SWEEP", "") == "1":
        for seed in (42, 43, 44):
            row = bootstrap_shannon(next(iter(sites.values())), n_boot=400, seed=seed)
            sampling.append({"seed": seed, "estimate": row["estimate"], "ci_lower": row["ci_lower"], "ci_upper": row["ci_upper"]})
    place = place_mesh()
    report = gaia_report(json.dumps({"diversity": wet, "uncertainty": unc}, indent=2))

    results = {
        "ok": ref_ok and all(v["shannon"] > 0 for v in wet.values()),
        "package": "bioinformatics",
        "organ": "lithium-bioinformatics",
        "springs": ["wetSpring", "groundSpring"],
        "placement": place,
        "wetSpring": {"methods": ["science.diversity"], "metrics": wet, "validation": {"uniform_shannon_ln4": ref_ok}},
        "groundSpring": {
            "methods": ["measurement.bootstrap"],
            "uncertainty": unc,
            "sampling_variation": sampling,
            "note": "The seed sweep is sampling variation. It is not a second confidence interval and not measurement error.",
        },
        "report": report,
        "resources": {"elapsed_s": round(time.time() - t0, 2)},
        "disclaimer": "unpaid internal rehearsal · not customer acceptance · not accredited lab testing",
        "license": "AGPL-3.0-or-later",
    }
    (OUT_DIR / "bioinformatics_results.json").write_text(json.dumps(results, indent=2), encoding="utf-8")
    (OUT_DIR / "bioinformatics_report.md").write_text(
        "# Microbial diversity (LiTHIUM bioinformatics)\n\n" + report + "\n",
        encoding="utf-8",
    )
    manifest = {
        "package": "bioinformatics",
        "seed": 42,
        "n_bootstrap": 2000,
        "example_input": str(EX.relative_to(ROOT)).replace("\\", "/"),
        "runner": "packages/bioinformatics/run.py",
        "reference_check": "shannon([25]*4) == ln(4)",
        "mesh": "POST /api/capability-place workload=bioinformatics when HUD up",
    }
    (OUT_DIR / "reproducibility_manifest.json").write_text(json.dumps(manifest, indent=2), encoding="utf-8")
    print(json.dumps({"ok": results["ok"], "ref_ok": ref_ok, "out": str(OUT_DIR)}))
    return 0 if results["ok"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
