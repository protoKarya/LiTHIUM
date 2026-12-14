# LiTHIUM topology · 2026-12-13

**Canonical product name:** LiTHIUM (exact capitalization)  
**Law:** one composition surface · nest mirror and standalone must not diverge

## Authoritative seats

| Seat | Path / URL | Role |
|---|---|---|
| Nest mirror (Polaris) | `N:\Gaia\protoKarya\LiTHIUM` | Daily develop · HUD discovers here |
| Standalone GitHub | `https://github.com/protoKarya/LiTHIUM` | Public AGPL publication |
| Forgejo | absorb with Gaia nest when eastGate green | Mirror, not a second SoT |
| Willis | `/opt/Gaia/protoKarya/LiTHIUM` when stamped | Read-only expression via HUD |

## Remotes (record after clone)

```text
# nest (inside Gaia)
origin → GitHub protoKarya/Gaia (LiTHIUM is a subtree until standalone workflow settles)
# preferred standalone
git clone https://github.com/protoKarya/LiTHIUM.git
```

Decision 2026-12-13: **nest mirror is development SoT until clean-clone CI is green on the standalone repo.** Standalone GitHub receives pushes of the same tree; do not edit only one side.

## Springs (consume, do not duplicate)

| Spring | Nest path | Status |
|---|---|---|
| **primalSpring** | `N:\Gaia\primalSpring` | **PRESENT** — composition SoT; do not recreate inside LiTHIUM |
| wetSpring | `gardens/springs/wetSpring` | registry present · FASTQ/DADA2 IPC unproven |
| groundSpring | `gardens/springs/groundSpring` | registry present |
| neuralSpring | `gardens/springs/neuralSpring` | registry present |
| hotSpring / health / air / ludo | `gardens/springs/*` | advertise via probe |

Probe artifact: `validation/out/spring_surface_probe.json`

## HUD experiments

LiTHIUM is the **full applied suite** expressed in HUD:

- `GET /api/lithium` — package surface
- `GET /api/experiments` — live-labs includes `lithium-*` labs
- `POST /api/experiments/runs` — human-initiated suite runs
- `POST /api/capability-place` — mesh seat placement (execution proof)

## Build reproducibility

```bash
cd protoKarya/LiTHIUM
cargo test
cargo run -- run
python scripts/spring_surface_probe.py
python packages/bioinformatics/run.py
```
