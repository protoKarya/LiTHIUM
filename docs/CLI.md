# LiTHIUM CLI · contract `lithium.cli.v1`

Thin native client. It discovers seats that already exist. It does not replace Basalt, Ollama, ATOMIC, Fleet, Gaia, HUD, or the primals.

Production pin for Ollama and Fleet: `qwen3:8b`. Basalt and ATOMIC use the model loaded on that seat, or `--model`.

No silent cloud. A down seat returns `capability_unavailable` and exit code 2. LiTHIUM does not switch runtimes unless you name one.

## Build

```bash
cargo build --release --manifest-path protoKarya/LiTHIUM/Cargo.toml
```

Windows artifact: `protoKarya/LiTHIUM/target/release/lithium.exe`  
Linux artifact: `cargo build --release` on the gate, or the musl binary `target/x86_64-unknown-linux-musl/release/lithium` (ran on eastGate). Gates without a Rust toolchain do not get one installed for this client.

Nest root is the directory that contains `data/gut` and `protoKarya/LiTHIUM`. Override with `LITHIUM_NEST`.

## Output and exits

| Flag / env | Effect |
|---|---|
| `--json` or `LITHIUM_JSON=1` | One JSON object on stdout |
| human default | Short text. Errors go to stderr |

| Exit | Meaning |
|---|---|
| 0 | Ok |
| 1 | Usage or provider error |
| 2 | `capability_unavailable` |
| 3 | `cancelled` — `--max-seconds` wall clock elapsed |

Shared with HUD:

- Sessions: `data/gut/gaia-sessions/<id>.json` · `GET /api/gaia/session?id=`
- Ledger: `data/gut/experiment-runs.jsonl` with `"lab":"lithium"` · `GET /api/experiments/runs`
- Science files: `protoKarya/LiTHIUM/validation/out/`

Default session id: `lithium-desk`.

## Commands

### `lithium` / `lithium status`

Inputs: none.  
Output: version, contract, pin, nest, live seats.  
Failure: still exits 0. Down seats are listed as `capability_unavailable`.

```bash
lithium status
lithium status --json
```

### `lithium discover`

Inputs: none.  
Output: the same live probe set HUD uses (`/api/local-ai` seats): HUD, Ollama, Fleet, ATOMIC, Basalt, ComfyUI, Qdrant, biomeGate, eastGate.  
Failure: exits 0. Unreachable seats are explicit.

```bash
lithium discover --json
```

### `lithium doctor`

Inputs: none.  
Output: Python, bioinformatics package, whether `qwen3:8b` is on Ollama, seat probe.  
Failure: exit 2 when Python or the package tree is missing.

```bash
lithium doctor
```

### `lithium models`

Inputs: none.  
Output: model ids from each reachable inference seat.  
Failure: exit 2 when no inference seat lists models.

```bash
lithium models --json
```

### `lithium gates`

Inputs: none.  
Output: non-loopback seats only (live probe, not a permanent role map).  
Failure: exits 0 with `capability_unavailable` on dark seats.

### `lithium runtime list`

Inputs: none.  
Output: Ollama, Fleet, ATOMIC, Basalt, and other probed inference dialects.  
Failure: exits 0.

```bash
lithium ask --runtime basalt -- "Reply with exactly one word: ready."
lithium ask --runtime ollama -- "Reply with exactly one word: ready."
```

### `lithium science list`

Inputs: none.  
Output: `packages/*/package.toml` id, status, objective.  
Failure: exit 2 when the package directory is missing.

### `lithium run [package]`

Inputs: package name, default `bioinformatics`.  
Output: runner stdout, workload id, seconds. Artifacts under `validation/out/`. A line is appended to the HUD experiment ledger.  
Failure: exit 2 when `run.py` is missing (manifest-only packages). Exit 1 when the runner fails. Exit 2 when Python is missing.

```bash
lithium run bioinformatics
```

### `lithium validate`

Inputs: none. Reads `validation/out/bioinformatics_results.json`.  
Output: whether uniform 4-class Shannon matched `ln(4)`. FASTQ coverage is reported when the Wave L stamp exists. DADA2 and UniFrac stay blocked.  
Failure: exit 2 when the results file has not been produced. Next action: `lithium run bioinformatics`.

### `lithium artifacts`

Inputs: none.  
Output: science files, `lithium*` session files, last lithium ledger lines, HUD paths.  
Failure: exits 0 even when the lists are empty.

```bash
lithium artifacts --json
```

### `lithium ask [words]`

Inputs:

| Flag | Default |
|---|---|
| words | required |
| `--runtime` | `ollama` |
| `--model` | `qwen3:8b` on Ollama/Fleet. First listed model on Basalt/ATOMIC |
| `--session` | `lithium-desk` |
| `--stream` | off. Ollama and OpenAI seats (Basalt, ATOMIC, Fleet-as-OpenAI) emit tokens as they arrive |
| `--max-seconds` | 180. Wall-clock cap. Exit 3 and ledger status `cancelled` when it elapses |

Output: the reply, then a workload line. JSON mode returns one object with `workload_id`, `session_id`, `seconds`, `gpu_before`, `gpu_after`.  
Failure: exit 2 if the named runtime is down or unknown. LiTHIUM does not try another runtime. Exit 1 if the runtime returns an error. Exit 3 if `--max-seconds` elapses; the ledger line is `cancelled`.

An omitted `--model` on Ollama uses `qwen3:8b`. A named model is sent as given. `gaia-tissue*` is archived and returns exit 2 instead of being rewritten. Hermes is optional and is not replaced with the pin.

```bash
lithium ask --json -- "Reply with exactly one word: ready."
lithium ask --runtime basalt -- "Reply with exactly one word: ready."
```

### `lithium code [task]`

Same as `ask`, with a code-only preface. Same flags, same failure behavior.

```bash
lithium code "a python function add(a, b) that returns the sum"
```

### `lithium code --harness <name> --dir <path> -- <task>`

Runs a coding harness already on PATH. `--dir` must be outside the nest. A missing harness or a nest directory exits 2. OpenCode is started with `OPENCODE_CONFIG` set to `config/opencode.basalt.json` (model `basalt/qwen4`, `http://127.0.0.1:18080/v1`). The home `~/.config/opencode/opencode.json` is not modified. A per-directory `opencode.json` is not required. The line printed before the run names the model and the config path. The run is appended to session `lithium-agents` and `experiment-runs.jsonl` with `kind` `code-harness`.

`lithium code --harness loop --dir <outside-nest> --endpoint <local-or-lan-chat-url> --model <id> -- overlap` runs `packages/coding-loop/run.py` against that one endpoint. An omitted endpoint or model exits 2 and does not call Northgate Basalt. The script refuses a public host. Kind `code-loop`.

`lithium agents import <result.json>` appends a completed loop result to the same ledger without calling a model.

### `lithium models` · `lithium models inspect <name>`

`lithium models` and `lithium models list` list models on seats that answer, hiding names in `data/gut/model-roster.json` `ordinary_placement_skip`. `inspect` still shows a hidden name and marks it `not placement`. `lithium models roster` prints that skip list. Weights are not deleted.

### `lithium train status` · `lithium evaluate` · `lithium agents benchmark`

Read `data/gut/wave-o-status.json`. `train status` does not start a job. `evaluate` and `agents benchmark` append one ledger line each. A missing stamp exits 2.

### `lithium profile [name]`

Read-only placement for `interactive`, `gaming`, `development`, `scientific`, `batch`, or `idle`. It does not load, unload, or kill a process. Gaming, batch, and scientific advice point background work at biomeGate `:11434` and the live plate `:8097`, with a CPU knee of 32 physical threads. Development advice uses the Basalt OpenCode profile, does not load `qwen3.6`, and does not load `qwen4` while a game holds the 5090.

`lithium code` without `--harness` stays the code-only ask.

### `lithium agents list` · `lithium agents inspect <name>`

PATH discovery for `aider`, `opencode`, `cline`, `continue`. Editor-only installs are absent here. Ledger kind `agents`, session `lithium-agents`.

### `lithium chat`

Inputs: lines on stdin. `/exit` ends. Same runtime flags as `ask`.  
Output: one reply per line. The session file persists across launches.  
Failure: the exit code of the last turn.

```bash
lithium chat
```

### `lithium version`

Output: `0.2.0`, contract, pin.

### `lithium fastq`

One face for the 20 FASTQ use cases. The stamp is `data/gut/wave-l-fastq-coverage20.json`. HUD reads that same file at `GET /api/fastq-coverage`.

| Subcommand | Behavior |
|---|---|
| `status` | Coverage percent, DADA2, UniFrac |
| `cover` | Rerun `scripts/gaian/wave_l_fastq_coverage20.py` |
| `host` | Print `data/gut/fastq-host.json` (nest paths and the biomeGate mirror) |

UC19 and UC20 call `wetspring-barracuda` (`denoise`, `unifrac_distance_matrix`). They are not a second pipeline.

```bash
lithium fastq status
```

## Agent recipe

```bash
lithium discover --json
lithium models --json
lithium ask --json --runtime ollama -- "Reply with exactly one word: ready."
lithium artifacts --json
```

Do not scrape HUD HTML. Use `--json` or the HUD JSON routes listed above for the same session and ledger.
