//! lithium — thin applied client. Discovers seats. Does not replace them.
mod discover;
mod harness;
mod http;
mod infer;
mod ledger;
mod profile;
mod util;

use discover::Seat;
use infer::Ask;
use std::env;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::Path;
use std::process::{Command, ExitCode};
use std::time::Instant;
use util::{esc, toml_str, CONTRACT, PIN, VERSION};

fn main() -> ExitCode {
    let (json, args) = parse_args();
    let (nest, lith) = util::roots();
    let cmd = args.first().map(String::as_str).unwrap_or("status");
    match cmd {
        "help" | "-h" | "--help" => help(),
        "version" | "--version" => version(json),
        "status" => status(&nest, json),
        "discover" | "mesh" => discover_cmd(json),
        "doctor" => doctor(&nest, &lith, json),
        "models" => models_cmd(&nest, &args, json),
        "train" => train_cmd(&nest, &args, json),
        "evaluate" => stamp_cmd(&nest, "evaluate", "eval_line", json),
        "gates" => gates(json),
        "runtime" => {
            let sub = args.get(1).map(String::as_str).unwrap_or("list");
            if sub == "list" {
                runtimes(json)
            } else {
                usage(json, "lithium runtime list")
            }
        }
        "science" | "list" | "packages" => science(&lith, json),
        "show" => show(&lith, args.get(1).map(String::as_str).unwrap_or("bioinformatics"), json),
        "run" | "bioinformatics" => run_pkg(&nest, &lith, args.get(1).map(String::as_str).unwrap_or("bioinformatics"), json),
        "validate" => validate(&nest, &lith, json),
        "fastq" => fastq_face(&nest, &args, json),
        "artifacts" => artifacts(&nest, &lith, json),
        "agents" => agents_cmd(&nest, &args, json),
        "profile" => profile::show(&nest, args.get(1).map(String::as_str).unwrap_or("interactive"), json),
        "ask" | "chat" | "code" => talk(&nest, cmd, &args, json),
        other => {
            let obj = format!(
                "{{\"ok\":false,\"contract\":\"{CONTRACT}\",\"status\":\"error\",\"error\":\"unknown command\",\"command\":\"{}\"}}",
                esc(other)
            );
            util::emit(json, &format!("unknown command: {other}\ntry: lithium help"), &obj, false)
        }
    }
}

fn parse_args() -> (bool, Vec<String>) {
    let mut json = env::var("LITHIUM_JSON").ok().as_deref() == Some("1");
    let mut rest = Vec::new();
    for a in env::args().skip(1) {
        if a == "--json" {
            json = true;
        } else {
            rest.push(a);
        }
    }
    (json, rest)
}

fn run_bioinformatics(root: &Path) -> ExitCode {
    let runner = root.join("packages/bioinformatics/run.py");
    if !runner.is_file() {
        eprintln!("capability_unavailable: {}", runner.display());
        return ExitCode::FAILURE;
    }
    let mut status = Command::new("python3")
        .arg(&runner)
        .current_dir(root)
        .status();
    if status.is_err() {
        status = Command::new("python")
            .arg(&runner)
            .current_dir(root)
            .status();
    }
    match status {
        Ok(s) if s.success() => ExitCode::SUCCESS,
        Ok(s) => {
            eprintln!("bioinformatics runner exit {:?}", s.code());
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("capability_unavailable: python3/python ({e})");
            ExitCode::FAILURE
        }
    }
}

fn help() -> ExitCode {
    eprintln!(
        "\
LiTHIUM {VERSION} · contract {CONTRACT}
thin client · pin {PIN} · no silent cloud

  lithium                  status
  lithium status           version, nest, live seats
  lithium discover         live capability probe
  lithium doctor           actionable checks
  lithium models [list]    placement models on reachable seats. Archive and retire names are hidden.
  lithium models inspect <name>
  lithium models roster    census and lifecycle from data/gut/model-roster.json
  lithium train status     no job is started; reads the Wave O stamp
  lithium evaluate         held-out coding result from that stamp
  lithium gates            LAN seats only
  lithium runtime list     inference runtimes
  lithium science list     scientific packages
  lithium run [package]    invoke a package runner
  lithium validate         reference check + artifact presence
  lithium fastq status     one FASTQ face (coverage stamp)
  lithium fastq cover      rerun the 20-case wetSpring pack
  lithium fastq host       nest + biomeGate mirror record
  lithium artifacts        shared HUD ledger + science outputs
  lithium ask [words]      one turn · default runtime ollama · pin {PIN}
  lithium chat             persistent session on stdin
  lithium code [task]      ask, code-only preface
  lithium code --harness <opencode|aider|loop> --dir <outside-nest> --endpoint <url> --model <id> -- <task>
  lithium agents list      harnesses on PATH
  lithium agents inspect <name>
  lithium agents benchmark coding baseline from the Wave O stamp
  lithium profile [name]   read-only placement · does not load or kill
  lithium version

flags: --json  --runtime <ollama|basalt|fleet|atomic>  --model <id>  --session <id>  --stream  --max-seconds <n>  --harness <name>  --dir <path>
env:   LITHIUM_NEST  LITHIUM_JSON=1
exit:  0 ok · 1 error · 2 capability_unavailable · 3 cancelled
docs:  docs/CLI.md
"
    );
    ExitCode::SUCCESS
}

fn version(json: bool) -> ExitCode {
    let obj = format!("{{\"ok\":true,\"contract\":\"{CONTRACT}\",\"version\":\"{VERSION}\",\"pin\":\"{PIN}\"}}");
    util::emit(json, &format!("lithium {VERSION} · {CONTRACT} · pin {PIN}"), &obj, true)
}

fn status(nest: &Path, json: bool) -> ExitCode {
    let rows = discover::snapshot();
    let up = rows.iter().filter(|(_, a)| *a).count();
    let obj = format!(
        "{{\"ok\":true,\"contract\":\"{CONTRACT}\",\"cmd\":\"status\",\"version\":\"{VERSION}\",\"pin\":\"{PIN}\",\"nest\":\"{}\",\"gate\":\"{}\",\"providers_up\":{up},\"providers\":{}}}",
        esc(&nest.display().to_string()),
        esc(&util::gate_name()),
        discover::provider_array(&rows)
    );
    let human = format!(
        "LiTHIUM {VERSION} · {} · pin {PIN}\nnest {}\n{up}/{} seats reachable\n{}",
        util::gate_name(),
        nest.display(),
        rows.len(),
        discover::human_providers(&rows)
    );
    util::emit(json, &human, &obj, true)
}

fn discover_cmd(json: bool) -> ExitCode {
    let rows = discover::snapshot();
    util::emit(json, &discover::human_providers(&rows), &discover::json_providers(&rows), true)
}

fn doctor(nest: &Path, lith: &Path, json: bool) -> ExitCode {
    let rows = discover::snapshot();
    let py = Command::new("python").arg("--version").output().ok().filter(|o| o.status.success());
    let py_ok = py.is_some();
    let py_ver = py.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let pkg = lith.join("packages").join("bioinformatics").join("package.toml").is_file();
    let ollama_up = rows.iter().any(|(s, a)| s.id == "ollama" && *a);
    let mut pin_present = false;
    if ollama_up {
        if let Some(seat) = discover::seat("ollama") {
            if let Ok(models) = discover::models_for(seat) {
                pin_present = models.iter().any(|m| m == PIN);
            }
        }
    }
    let ok = pkg && py_ok;
    let obj = format!(
        "{{\"ok\":{ok},\"contract\":\"{CONTRACT}\",\"cmd\":\"doctor\",\"version\":\"{VERSION}\",\"nest\":\"{}\",\"package_bioinformatics\":{pkg},\"python\":{py_ok},\"python_version\":\"{}\",\"pin\":\"{PIN}\",\"pin_on_ollama\":{pin_present},\"providers\":{}}}",
        esc(&nest.display().to_string()),
        esc(&py_ver),
        discover::provider_array(&rows)
    );
    let mut human = format!("LiTHIUM doctor {VERSION}\n  nest {}\n  bioinformatics package {}\n  python {}\n  pin {PIN} on ollama {}", nest.display(), yes(pkg), if py_ok { py_ver } else { "capability_unavailable".into() }, yes(pin_present));
    human.push_str("\n");
    human.push_str(&discover::human_providers(&rows));
    if !ok {
        human.push_str("\nnext: install Python 3 and keep protoKarya/LiTHIUM/packages on the nest");
    }
    util::emit(json, &human, &obj, ok)
}

fn wave_o_stamp(nest: &Path) -> Result<String, String> {
    let path = nest.join("data").join("gut").join("wave-o-status.json");
    fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))
}

fn stamp_field(body: &str, key: &str) -> String {
    let needle = format!("\"{key}\": \"");
    let Some(i) = body.find(&needle) else {
        return String::new();
    };
    let mut out = String::new();
    let mut chars = body[i + needle.len()..].chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(n) = chars.next() {
                out.push(n);
            }
        } else if c == '"' {
            break;
        } else {
            out.push(c);
        }
    }
    out
}

fn stamp_cmd(nest: &Path, kind: &str, field: &str, json: bool) -> ExitCode {
    let body = match wave_o_stamp(nest) {
        Ok(s) => s,
        Err(e) => return util::unavailable(json, kind, &e),
    };
    let line = stamp_field(&body, field);
    if line.is_empty() {
        return util::unavailable(json, kind, "wave-o stamp has no result line");
    }
    let id = ledger::append_run(
        nest,
        kind,
        "agent",
        0.0,
        "{\"source\":\"data/gut/wave-o-status.json\"}",
        &format!("{{\"line\":\"{}\"}}", esc(&line)),
    );
    util::emit(
        json,
        &format!("{line}\n{id}"),
        &format!("{{\"ok\":true,\"contract\":\"{CONTRACT}\",\"cmd\":\"{kind}\",\"workload_id\":\"{}\",\"line\":\"{}\",\"cloud\":\"refused\"}}", esc(&id), esc(&line)),
        true,
    )
}

fn train_cmd(nest: &Path, args: &[String], json: bool) -> ExitCode {
    let sub = args.get(1).map(String::as_str).unwrap_or("status");
    if sub != "status" {
        return util::unavailable(json, "train", "only status is implemented. A training job needs explicit authorization and is not started.");
    }
    let body = match wave_o_stamp(nest) {
        Ok(s) => s,
        Err(e) => return util::unavailable(json, "train", &e),
    };
    let line = stamp_field(&body, "train_line");
    let trained = body.contains("\"trained\": true");
    let trained_json = if trained { "true" } else { "false" };
    util::emit(
        json,
        &format!("{line}\ntrained={trained_json} · no job started"),
        &format!("{{\"ok\":true,\"contract\":\"{CONTRACT}\",\"cmd\":\"train status\",\"trained\":{trained_json},\"line\":\"{}\",\"started\":false,\"cloud\":\"refused\"}}", esc(&line)),
        true,
    )
}

fn roster_text(nest: &Path) -> String {
    fs::read_to_string(nest.join("data").join("gut").join("model-roster.json")).unwrap_or_default()
}

fn placement_skip(roster: &str) -> Vec<String> {
    let marker = "\"ordinary_placement_skip\"";
    let Some(start) = roster.find(marker) else {
        return Vec::new();
    };
    let Some(lb) = roster[start..].find('[') else {
        return Vec::new();
    };
    let Some(rb) = roster[start + lb..].find(']') else {
        return Vec::new();
    };
    let body = &roster[start + lb + 1..start + lb + rb];
    body.split('"')
        .map(str::trim)
        .filter(|s| s.chars().any(|c| c.is_ascii_alphabetic()) && !s.contains(',') && !s.contains('{'))
        .map(|s| s.to_string())
        .collect()
}

fn skipped(name: &str, skip: &[String]) -> bool {
    skip.iter().any(|s| name.contains(s))
}

fn models_cmd(nest: &Path, args: &[String], json: bool) -> ExitCode {
    let sub = args.get(1).map(String::as_str).unwrap_or("list");
    match sub {
        "list" => models(nest, json, "", false),
        "roster" => roster_cmd(nest, json),
        "inspect" => {
            let name = args.get(2).map(String::as_str).unwrap_or("");
            if name.is_empty() {
                usage(json, "lithium models inspect <name>")
            } else {
                models(nest, json, name, true)
            }
        }
        _ => usage(json, "lithium models [list] | inspect <name> | roster"),
    }
}

fn roster_cmd(nest: &Path, json: bool) -> ExitCode {
    let raw = roster_text(nest);
    if raw.is_empty() {
        return util::unavailable(json, "models", "model roster stamp is missing");
    }
    let skip = placement_skip(&raw);
    let human = format!(
        "model roster · placement hides {} name patterns · weights were not deleted\n{}",
        skip.len(),
        skip.iter().map(|s| format!("  hidden: {s}")).collect::<Vec<_>>().join("\n")
    );
    util::emit(
        json,
        &human,
        &format!("{{\"ok\":true,\"contract\":\"{CONTRACT}\",\"cmd\":\"models roster\",\"hidden\":{},\"deleted\":false,\"cloud\":\"refused\"}}", skip.len()),
        true,
    )
}

fn lifecycle_of(roster: &str, name: &str) -> Option<String> {
    if name.is_empty() {
        return None;
    }
    let start = roster.find("\"lifecycle\"")?;
    let key = format!("\"{name}\"");
    let rel = roster[start..].find(&key)?;
    let after = &roster[start + rel + key.len()..];
    let lb = after.find('{')?;
    let rb = after[lb..].find('}')?;
    Some(after[lb..=lb + rb].to_string())
}

fn models(nest: &Path, json: bool, filter: &str, inspect: bool) -> ExitCode {
    let roster = roster_text(nest);
    let skip = placement_skip(&roster);
    let mut items = Vec::new();
    let mut human = vec!["models".to_string()];
    let mut hidden = 0usize;
    let needle = filter.to_lowercase();
    for (s, up) in discover::snapshot() {
        if !up || (s.dialect != "ollama" && s.dialect != "openai") {
            continue;
        }
        match discover::models_for(s) {
            Ok(ms) => {
                let mut shown = Vec::new();
                for m in &ms {
                    if !needle.is_empty() && !m.to_lowercase().contains(&needle) {
                        continue;
                    }
                    if !inspect && skipped(m, &skip) {
                        hidden += 1;
                        continue;
                    }
                    shown.push(m);
                    if shown.len() == 40 {
                        break;
                    }
                }
                if shown.is_empty() {
                    continue;
                }
                human.push(format!("  {} ({})", s.id, shown.len()));
                for m in shown {
                    let life = if skipped(m, &skip) { " · archive · not placement" } else { "" };
                    human.push(format!("    {m}{life}"));
                    items.push(format!("{{\"runtime\":\"{}\",\"model\":\"{}\",\"placement\":{}}}", s.id, esc(m), if life.is_empty() { "true" } else { "false" }));
                }
            }
            Err(e) => human.push(format!("  {} capability_unavailable: {e}", s.id)),
        }
    }
    if hidden > 0 {
        human.push(format!("  hidden from placement: {hidden} · lithium models roster"));
    }
    let life = if inspect { lifecycle_of(&roster, filter).unwrap_or_default() } else { String::new() };
    if !life.is_empty() {
        human.push(format!("  lifecycle {life}"));
    }
    if items.is_empty() && life.is_empty() {
        return util::unavailable(json, "models", "no inference seat listed models");
    }
    let life_json = if life.is_empty() { "null".into() } else { life };
    let obj = format!("{{\"ok\":true,\"contract\":\"{CONTRACT}\",\"cmd\":\"models\",\"pin\":\"{PIN}\",\"lifecycle\":{life_json},\"models\":[{}]}}", items.join(","));
    util::emit(json, &human.join("\n"), &obj, true)
}

#[cfg(test)]
mod roster_tests {
    use super::lifecycle_of;

    #[test]
    fn lifecycle_reads_the_named_model_only() {
        let raw = r#"{"lifecycle":{"qwen3.5:2b":{"storage":true,"production":false},"qwen3:8b":{"production":true}}}"#;
        let body = lifecycle_of(raw, "qwen3.5:2b").unwrap();
        assert!(body.contains("\"storage\":true"), "{body}");
        assert!(!body.contains("qwen3:8b"), "{body}");
    }
}

fn gates(json: bool) -> ExitCode {
    let rows: Vec<(&Seat, bool)> = discover::snapshot().into_iter().filter(|(s, _)| s.host != "127.0.0.1").collect();
    util::emit(json, &discover::human_providers(&rows), &discover::json_providers(&rows), true)
}

fn runtimes(json: bool) -> ExitCode {
    let rows: Vec<(&Seat, bool)> = discover::snapshot()
        .into_iter()
        .filter(|(s, _)| s.dialect == "ollama" || s.dialect == "openai")
        .collect();
    util::emit(json, &discover::human_providers(&rows), &discover::json_providers(&rows), true)
}

fn science(lith: &Path, json: bool) -> ExitCode {
    let dir = lith.join("packages");
    let mut items = Vec::new();
    let mut human = vec!["science packages".to_string()];
    if let Ok(rd) = fs::read_dir(&dir) {
        let mut ents: Vec<_> = rd.filter_map(|e| e.ok()).collect();
        ents.sort_by_key(|e| e.file_name());
        for e in ents {
            let p = e.path().join("package.toml");
            if let Ok(raw) = fs::read_to_string(&p) {
                let id = toml_str(&raw, "id").unwrap_or_else(|| e.file_name().to_string_lossy().into());
                let status = toml_str(&raw, "status").unwrap_or_else(|| "unknown".into());
                let obj = toml_str(&raw, "scientific_objective").unwrap_or_default();
                human.push(format!("  {id} [{status}]"));
                if !obj.is_empty() {
                    human.push(format!("    {obj}"));
                }
                items.push(format!("{{\"id\":\"{}\",\"status\":\"{}\",\"objective\":\"{}\"}}", esc(&id), esc(&status), esc(&obj)));
            }
        }
    }
    if items.is_empty() {
        return util::unavailable(json, "science", "no packages on the LiTHIUM tree");
    }
    let obj = format!("{{\"ok\":true,\"contract\":\"{CONTRACT}\",\"cmd\":\"science\",\"packages\":[{}]}}", items.join(","));
    util::emit(json, &human.join("\n"), &obj, true)
}

fn show(lith: &Path, name: &str, json: bool) -> ExitCode {
    let p = lith.join("packages").join(name).join("package.toml");
    match fs::read_to_string(&p) {
        Ok(s) => {
            if json {
                println!("{{\"ok\":true,\"contract\":\"{CONTRACT}\",\"package\":\"{}\",\"toml\":\"{}\"}}", esc(name), esc(&s));
            } else {
                print!("{s}");
            }
            ExitCode::SUCCESS
        }
        Err(_) => util::unavailable(json, name, "package.toml missing"),
    }
}

fn run_pkg(nest: &Path, lith: &Path, name: &str, json: bool) -> ExitCode {
    let runner = lith.join("packages").join(name).join("run.py");
    if !runner.is_file() {
        let _ = ledger::append_run(
            nest,
            "run",
            if json { "agent" } else { "human" },
            0.0,
            &format!("{{\"package\":\"{}\"}}", esc(name)),
            "{\"ok\":false,\"status\":\"capability_unavailable\"}",
        );
        return util::unavailable(json, name, "no run.py · manifest-only package");
    }
    let t0 = Instant::now();
    let status = Command::new("python").arg(&runner).current_dir(lith).status();
    let seconds = t0.elapsed().as_secs_f64();
    match status {
        Ok(s) if s.success() => {
            let wid = ledger::append_run(
                nest,
                "science",
                if json { "agent" } else { "human" },
                seconds,
                &format!("{{\"package\":\"{}\"}}", esc(name)),
                "{\"ok\":true,\"artifacts\":\"validation/out\"}",
            );
            let obj = format!(
                "{{\"ok\":true,\"contract\":\"{CONTRACT}\",\"cmd\":\"run\",\"package\":\"{}\",\"workload_id\":\"{}\",\"seconds\":{:.3},\"artifacts\":\"protoKarya/LiTHIUM/validation/out\",\"ledger\":\"/api/experiments/runs\"}}",
                esc(name),
                esc(&wid),
                seconds
            );
            util::emit(json, &format!("ran {name} · workload {wid} · {seconds:.1}s"), &obj, true)
        }
        Ok(s) => {
            let code = s.code().unwrap_or(1);
            let obj = format!("{{\"ok\":false,\"contract\":\"{CONTRACT}\",\"cmd\":\"run\",\"package\":\"{}\",\"exit\":{code}}}", esc(name));
            util::emit(json, &format!("{name} runner exit {code}"), &obj, false)
        }
        Err(e) => util::unavailable(json, "python", &e.to_string()),
    }
}

fn validate(nest: &Path, lith: &Path, json: bool) -> ExitCode {
    let results = lith.join("validation").join("out").join("bioinformatics_results.json");
    let raw = fs::read_to_string(&results).unwrap_or_default();
    let ref_ok = raw.contains("\"uniform_shannon_ln4\": true") || raw.contains("\"uniform_shannon_ln4\":true");
    let fastq = nest.join("data").join("gut").join("wave-l-fastq-coverage20.json");
    let fastq_raw = fs::read_to_string(&fastq).unwrap_or_default();
    let coverage = json_number(&fastq_raw, "coverage_pct");
    let dada2 = case_status(&fastq_raw, "UC19_dada2_asv");
    let unifrac = case_status(&fastq_raw, "UC20_unifrac");
    let ok = ref_ok;
    let wid = ledger::append_run(
        nest,
        "validate",
        if json { "agent" } else { "human" },
        0.0,
        "{\"check\":\"uniform_shannon_ln4\"}",
        &format!("{{\"ok\":{ok},\"fastq_coverage_pct\":\"{}\"}}", esc(&coverage)),
    );
    let obj = format!(
        "{{\"ok\":{ok},\"contract\":\"{CONTRACT}\",\"cmd\":\"validate\",\"workload_id\":\"{}\",\"uniform_shannon_ln4\":{ref_ok},\"results\":\"{}\",\"fastq_coverage_pct\":\"{}\",\"dada2\":\"{}\",\"unifrac\":\"{}\"}}",
        esc(&wid),
        esc(&results.display().to_string()),
        esc(&coverage),
        esc(&dada2),
        esc(&unifrac)
    );
    let human = if ref_ok {
        format!("validate ok · uniform Shannon ln(4) · workload {wid} · fastq coverage {coverage}")
    } else {
        "capability_unavailable: bioinformatics results · run: lithium run bioinformatics".into()
    };
    util::emit(json, &human, &obj, ok)
}

fn case_status(raw: &str, id: &str) -> String {
    let needle = format!("\"id\": \"{id}\"");
    let Some(i) = raw.find(&needle).or_else(|| raw.find(&format!("\"id\":\"{id}\""))) else {
        return "untested".into();
    };
    util::json_str(&raw[i..], "status").unwrap_or_else(|| "untested".into())
}

fn fastq_face(nest: &Path, args: &[String], json: bool) -> ExitCode {
    let sub = args.get(1).map(String::as_str).unwrap_or("status");
    let stamp = nest.join("data").join("gut").join("wave-l-fastq-coverage20.json");
    let host = nest.join("data").join("gut").join("fastq-host.json");
    match sub {
        "status" => {
            let raw = fs::read_to_string(&stamp).unwrap_or_default();
            if raw.is_empty() {
                return util::unavailable(json, "fastq", "run lithium fastq cover");
            }
            let pct = json_number(&raw, "coverage_pct");
            let n = json_number(&raw, "n_covered");
            let dada2 = case_status(&raw, "UC19_dada2_asv");
            let unifrac = case_status(&raw, "UC20_unifrac");
            let obj = format!(
                "{{\"ok\":true,\"contract\":\"{CONTRACT}\",\"cmd\":\"fastq\",\"coverage_pct\":{pct},\"n_covered\":{n},\"dada2\":\"{}\",\"unifrac\":\"{}\",\"stamp\":\"{}\",\"host\":\"{}\"}}",
                esc(&dada2),
                esc(&unifrac),
                esc(&stamp.display().to_string()),
                esc(&host.display().to_string())
            );
            util::emit(
                json,
                &format!("fastq {n}/20 · {pct}% · DADA2 {dada2} · UniFrac {unifrac}"),
                &obj,
                true,
            )
        }
        "cover" => {
            let script = nest.join("scripts").join("gaian").join("wave_l_fastq_coverage20.py");
            if !script.is_file() {
                return util::unavailable(json, "fastq", "coverage runner missing");
            }
            match Command::new("python").arg(&script).current_dir(nest).status() {
                Ok(s) if s.success() => fastq_face(nest, &["fastq".into(), "status".into()], json),
                Ok(s) => util::emit(json, &format!("fastq cover exit {}", s.code().unwrap_or(1)), "{\"ok\":false,\"cmd\":\"fastq\"}", false),
                Err(e) => util::unavailable(json, "python", &e.to_string()),
            }
        }
        "host" => {
            let raw = fs::read_to_string(&host).unwrap_or_else(|_| "{\"ok\":false,\"status\":\"capability_unavailable\"}".into());
            if json {
                println!("{raw}");
                ExitCode::SUCCESS
            } else {
                println!("{raw}");
                ExitCode::SUCCESS
            }
        }
        _ => usage(json, "lithium fastq status|cover|host"),
    }
}

fn artifacts(nest: &Path, lith: &Path, json: bool) -> ExitCode {
    let out = lith.join("validation").join("out");
    let mut files = Vec::new();
    if let Ok(rd) = fs::read_dir(&out) {
        for e in rd.flatten() {
            if e.path().is_file() {
                files.push(e.file_name().to_string_lossy().to_string());
            }
        }
    }
    files.sort();
    let runs = ledger::recent_lithium(nest, 8);
    let sessions = nest.join("data").join("gut").join("gaia-sessions");
    let mut sess = Vec::new();
    if let Ok(rd) = fs::read_dir(&sessions) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with("lithium") {
                sess.push(name);
            }
        }
    }
    let file_json = files.iter().map(|f| format!("\"{}\"", esc(f))).collect::<Vec<_>>().join(",");
    let run_json = runs.join(",");
    let sess_json = sess.iter().map(|s| format!("\"{}\"", esc(s))).collect::<Vec<_>>().join(",");
    let obj = format!(
        "{{\"ok\":true,\"contract\":\"{CONTRACT}\",\"cmd\":\"artifacts\",\"science\":[{file_json}],\"sessions\":[{sess_json}],\"ledger_tail\":[{run_json}],\"hud\":{{\"runs\":\"/api/experiments/runs\",\"session\":\"/api/gaia/session?id=\"}}}}"
    );
    let mut human = vec![format!("artifacts · science {}", out.display())];
    for f in &files {
        human.push(format!("  {f}"));
    }
    human.push("sessions".into());
    for s in &sess {
        human.push(format!("  {s}"));
    }
    human.push(format!("ledger tail {}", runs.len()));
    util::emit(json, &human.join("\n"), &obj, true)
}

fn agents_cmd(nest: &Path, args: &[String], json: bool) -> ExitCode {
    let sub = args.get(1).map(String::as_str).unwrap_or("list");
    match sub {
        "list" => harness::list_cmd(nest, json),
        "benchmark" => stamp_cmd(nest, "benchmark", "benchmark_line", json),
        "import" => {
            let path = args.get(2).map(String::as_str).unwrap_or("");
            if path.is_empty() {
                usage(json, "lithium agents import <result.json>")
            } else {
                harness::import_result(nest, path, json)
            }
        }
        "inspect" => {
            let name = args.get(2).map(String::as_str).unwrap_or("");
            if name.is_empty() {
                usage(json, "lithium agents inspect <name>")
            } else {
                harness::inspect_cmd(nest, name, json)
            }
        }
        _ => usage(json, "lithium agents list | inspect <name> | import <result.json>"),
    }
}

fn talk(nest: &Path, cmd: &str, args: &[String], json: bool) -> ExitCode {
    let mut runtime = String::new();
    let mut model = String::new();
    let mut session = "lithium-desk".to_string();
    let mut stream = false;
    let mut max_seconds: u64 = 180;
    let mut harness_name = String::new();
    let mut workdir = String::new();
    let mut endpoint = String::new();
    let mut words = Vec::new();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--runtime" => {
                i += 1;
                runtime = args.get(i).cloned().unwrap_or_default();
            }
            "--model" => {
                i += 1;
                model = args.get(i).cloned().unwrap_or_default();
            }
            "--session" => {
                i += 1;
                session = args.get(i).cloned().unwrap_or_else(|| "lithium-desk".into());
            }
            "--stream" => stream = true,
            "--no-stream" => stream = false,
            "--max-seconds" => {
                i += 1;
                max_seconds = args.get(i).and_then(|s| s.parse().ok()).unwrap_or(180);
            }
            "--harness" => {
                i += 1;
                harness_name = args.get(i).cloned().unwrap_or_default();
            }
            "--dir" => {
                i += 1;
                workdir = args.get(i).cloned().unwrap_or_default();
            }
            "--endpoint" => {
                i += 1;
                endpoint = args.get(i).cloned().unwrap_or_default();
            }
            "--" => {
                words.extend(args[i + 1..].iter().cloned());
                break;
            }
            other if other.starts_with("--") => {
                return usage(json, "unknown flag");
            }
            other => words.push(other.to_string()),
        }
        i += 1;
    }
    if cmd == "chat" && words.is_empty() {
        return chat_loop(nest, runtime, model, session, stream, max_seconds, json);
    }
    if cmd == "code" && !harness_name.is_empty() {
        return harness::invoke(nest, &harness_name, &workdir, &words.join(" "), &endpoint, &model, json);
    }
    let mut prompt = words.join(" ");
    if cmd == "code" {
        prompt = format!("Reply with code only. No explanation.\nTask: {prompt}");
    }
    infer::ask(
        nest,
        Ask {
            runtime,
            model,
            prompt,
            session,
            stream,
            timeout: std::time::Duration::from_secs(max_seconds),
            json,
            kind: cmd.into(),
            interaction: if json { "agent".into() } else { "human".into() },
        },
    )
}

fn chat_loop(nest: &Path, runtime: String, model: String, session: String, stream: bool, max_seconds: u64, json: bool) -> ExitCode {
    if !json {
        eprintln!("lithium chat · session {session} · /exit to stop · pin {PIN}");
    }
    let stdin = io::stdin();
    let mut last = ExitCode::SUCCESS;
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        if t == "/exit" || t == "exit" {
            break;
        }
        last = infer::ask(
            nest,
            Ask {
                runtime: runtime.clone(),
                model: model.clone(),
                prompt: t.to_string(),
                session: session.clone(),
                stream,
                timeout: std::time::Duration::from_secs(max_seconds),
                json,
                kind: "chat".into(),
                interaction: "human".into(),
            },
        );
        let _ = io::stdout().flush();
    }
    last
}

fn usage(json: bool, hint: &str) -> ExitCode {
    util::emit(
        json,
        hint,
        &format!("{{\"ok\":false,\"contract\":\"{CONTRACT}\",\"status\":\"error\",\"error\":\"{}\"}}", esc(hint)),
        false,
    )
}

fn json_number(raw: &str, key: &str) -> String {
    let needle = format!("\"{key}\":");
    let Some(i) = raw.find(&needle) else {
        return String::new();
    };
    let rest = raw[i + needle.len()..].trim_start();
    rest.chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect()
}

fn yes(v: bool) -> &'static str {
    if v {
        "yes"
    } else {
        "no"
    }
}
