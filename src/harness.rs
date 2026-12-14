//! Local coding harnesses already on PATH. No second installer, no cloud.
use crate::ledger;
use crate::util::{self, esc, CONTRACT};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Instant;

const NAMES: &[&str] = &["aider", "opencode", "cline", "continue"];
const EXTS: [&str; 3] = ["exe", "cmd", "ps1"];

/// Names from `names` that exist on `path_env`.
/// A name matches `name.exe`, `name.cmd`, or `name.ps1`.
/// `path_env` uses `;` separators.
pub fn discover(path_env: &str, names: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for name in names {
        if !name.is_empty() && exe_on(path_env, name).is_some() {
            found.push((*name).to_string());
        }
    }
    found
}

fn exe_on(path_env: &str, name: &str) -> Option<PathBuf> {
    for dir in path_env.split(';').filter(|d| !d.is_empty()) {
        let dir = Path::new(dir);
        for ext in EXTS {
            let candidate = dir.join(format!("{name}.{ext}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

pub fn list_cmd(nest: &Path, json: bool) -> ExitCode {
    let path = std::env::var("PATH").unwrap_or_default();
    let found = discover(&path, NAMES);
    let started = Instant::now();
    let mut rows = Vec::new();
    for name in &found {
        let ver = version_line(name, &path);
        rows.push(format!(
            "{{\"name\":\"{}\",\"version\":\"{}\",\"runtime\":\"basalt\",\"endpoint\":\"http://127.0.0.1:18080/v1\",\"model\":\"qwen4\"}}",
            esc(name),
            esc(&ver)
        ));
    }
    let seconds = started.elapsed().as_secs_f64();
    let arr = format!("[{}]", rows.join(","));
    let absent: Vec<&str> = NAMES.iter().copied().filter(|n| !found.iter().any(|f| f == n)).collect();
    let id = ledger::append_run(
        nest,
        "agents",
        "agent",
        seconds,
        &format!("{{\"cmd\":\"agents list\",\"on_path\":{arr}}}"),
        &format!("{{\"ok\":true,\"status\":\"ok\"}}"),
    );
    ledger::append_turn(
        nest,
        "lithium-agents",
        "harness",
        "path",
        "agents list",
        &found.join(","),
        &id,
    );
    let obj = format!(
        "{{\"ok\":true,\"contract\":\"{CONTRACT}\",\"cmd\":\"agents list\",\"workload_id\":\"{}\",\"session_id\":\"lithium-agents\",\"found\":{},\"absent\":{},\"cloud\":\"refused\"}}",
        esc(&id),
        json_strings(&found),
        json_strings(&absent.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    );
    let human = if found.is_empty() {
        "no coding harness on PATH".to_string()
    } else {
        found
            .iter()
            .map(|n| format!("{n}  {}", version_line(n, &path)))
            .collect::<Vec<_>>()
            .join("\n")
    };
    util::emit(json, &human, &obj, true)
}

pub fn inspect_cmd(nest: &Path, name: &str, json: bool) -> ExitCode {
    let path = std::env::var("PATH").unwrap_or_default();
    if discover(&path, &[name]).is_empty() {
        return util::unavailable(json, name, "not on PATH. Cline and Continue are editor extensions, not shell commands, on this chair.");
    }
    let ver = version_line(name, &path);
    let started = Instant::now();
    let id = ledger::append_run(
        nest,
        "agents",
        "agent",
        started.elapsed().as_secs_f64(),
        &format!("{{\"cmd\":\"agents inspect\",\"name\":\"{}\"}}", esc(name)),
        &format!("{{\"ok\":true,\"version\":\"{}\"}}", esc(&ver)),
    );
    let obj = format!(
        "{{\"ok\":true,\"contract\":\"{CONTRACT}\",\"cmd\":\"agents inspect\",\"name\":\"{}\",\"version\":\"{}\",\"workload_id\":\"{}\",\"endpoint\":\"http://127.0.0.1:18080/v1\",\"model\":\"qwen4\",\"cloud\":\"refused\"}}",
        esc(name),
        esc(&ver),
        esc(&id)
    );
    util::emit(json, &format!("{name} {ver}"), &obj, true)
}

pub fn invoke(nest: &Path, name: &str, dir: &str, task: &str, endpoint: &str, model: &str, json: bool) -> ExitCode {
    if dir.is_empty() || task.is_empty() {
        return util::emit(
            json,
            "lithium code --harness <name> --dir <isolated-dir> -- <task>",
            &format!("{{\"ok\":false,\"contract\":\"{CONTRACT}\",\"status\":\"error\",\"error\":\"harness requires --dir and a task\"}}"),
            false,
        );
    }
    if name == "loop" {
        return run_loop(nest, dir, endpoint, model, json);
    }
    let path_env = std::env::var("PATH").unwrap_or_default();
    if discover(&path_env, &[name]).is_empty() {
        return util::unavailable(json, name, "coding harness is not on PATH");
    }
    let dir_path = Path::new(dir);
    if !dir_path.is_dir() {
        return util::unavailable(json, name, "harness --dir is not a directory");
    }
    if let (Ok(dir_abs), Ok(nest_abs)) = (fs::canonicalize(dir_path), fs::canonicalize(nest)) {
        if dir_abs.starts_with(&nest_abs) {
            return util::unavailable(json, name, "refusing to run a coding harness inside the nest");
        }
    }
    let Some(bin) = exe_on(&path_env, name) else {
        return util::unavailable(json, name, "coding harness file was not found");
    };
    let started = Instant::now();
    let mut cmd = Command::new(&bin);
    match name {
        "opencode" => {
            let cfg = nest.join("protoKarya").join("LiTHIUM").join("config").join("opencode.basalt.json");
            if !cfg.is_file() {
                return util::unavailable(json, name, "missing config/opencode.basalt.json");
            }
            eprintln!(
                "harness opencode · model basalt/qwen4 · endpoint http://127.0.0.1:18080/v1 · config {}",
                cfg.display()
            );
            cmd.env("OPENCODE_CONFIG", &cfg);
            cmd.args([
                "run",
                "--pure",
                "--auto",
                "--format",
                "json",
                "--variant",
                "none",
                "--model",
                "basalt/qwen4",
                "--dir",
                dir,
                task,
            ]);
            cmd.current_dir(dir);
        }
        "aider" => {
            cmd.args([
                "--model",
                "openai/qwen4",
                "--openai-api-base",
                "http://127.0.0.1:18080/v1",
                "--openai-api-key",
                "local",
                "--yes-always",
                "--no-git",
                "--no-fancy",
                "--subtree-only",
                "--map-tokens",
                "0",
                "--message",
                task,
            ]);
            cmd.current_dir(dir);
        }
        other => {
            return util::unavailable(json, other, "harness is on PATH but has no validated Basalt invoke");
        }
    }
    cmd.stdin(Stdio::null());
    let mut child = match cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() {
        Ok(c) => c,
        Err(e) => {
            return util::emit(
                json,
                &format!("harness spawn failed: {e}"),
                &format!("{{\"ok\":false,\"contract\":\"{CONTRACT}\",\"status\":\"error\",\"error\":\"{}\"}}", esc(&e.to_string())),
                false,
            );
        }
    };
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let out = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(p) = stdout {
            for line in BufReader::new(p).lines().map_while(Result::ok) {
                println!("{line}");
                if s.len() < 4000 {
                    s.push_str(&line);
                    s.push('\n');
                }
            }
        }
        s
    });
    let err = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(p) = stderr {
            for line in BufReader::new(p).lines().map_while(Result::ok) {
                eprintln!("{line}");
                if s.len() < 2000 {
                    s.push_str(&line);
                    s.push('\n');
                }
            }
        }
        s
    });
    let status = child.wait();
    let logged = out.join().unwrap_or_default();
    let _err = err.join().unwrap_or_default();
    let seconds = started.elapsed().as_secs_f64();
    let code = status.as_ref().ok().and_then(|s| s.code()).unwrap_or(1);
    let ok = status.as_ref().map(|s| s.success()).unwrap_or(false);
    let id = ledger::append_run(
        nest,
        "code-harness",
        "agent",
        seconds,
        &format!(
            "{{\"harness\":\"{}\",\"model\":\"qwen4\",\"endpoint\":\"http://127.0.0.1:18080/v1\",\"dir\":\"{}\"}}",
            esc(name),
            esc(dir)
        ),
        &format!("{{\"ok\":{},\"exit\":{code}}}", if ok { "true" } else { "false" }),
    );
    ledger::append_turn(nest, "lithium-agents", name, "basalt/qwen4", task, &logged, &id);
    let ok_json = if ok { "true" } else { "false" };
    let obj = format!(
        "{{\"ok\":{ok_json},\"contract\":\"{CONTRACT}\",\"cmd\":\"code\",\"harness\":\"{}\",\"workload_id\":\"{}\",\"session_id\":\"lithium-agents\",\"seconds\":{seconds:.3},\"exit\":{code},\"cloud\":\"refused\"}}",
        esc(name),
        esc(&id),
    );
    util::emit(json, &format!("harness {name} exit {code} · {seconds:.1}s · {id}"), &obj, ok)
}

fn run_loop(nest: &Path, dir: &str, endpoint: &str, model: &str, json: bool) -> ExitCode {
    if endpoint.is_empty() || model.is_empty() {
        return util::unavailable(json, "loop", "coding loop requires --endpoint and --model. It does not call Northgate Basalt.");
    }
    let script = nest.join("protoKarya").join("LiTHIUM").join("packages").join("coding-loop").join("run.py");
    if !script.is_file() {
        return util::unavailable(json, "loop", "missing packages/coding-loop/run.py");
    }
    eprintln!("harness loop · model {model} · endpoint {endpoint} · dir {dir}");
    let started = Instant::now();
    let mut child = match Command::new("python")
        .arg(&script)
        .arg(dir)
        .env("LITHIUM_INFER", endpoint)
        .env("LITHIUM_MODEL", model)
        .current_dir(dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            return util::emit(
                json,
                &format!("loop spawn failed: {e}"),
                &format!("{{\"ok\":false,\"contract\":\"{CONTRACT}\",\"status\":\"error\",\"error\":\"{}\"}}", esc(&e.to_string())),
                false,
            );
        }
    };
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let out_thread = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(p) = stdout {
            for line in BufReader::new(p).lines().map_while(Result::ok) {
                println!("{line}");
                s.push_str(&line);
                s.push('\n');
            }
        }
        s
    });
    let err_thread = std::thread::spawn(move || {
        if let Some(p) = stderr {
            for line in BufReader::new(p).lines().map_while(Result::ok) {
                eprintln!("{line}");
            }
        }
    });
    let status = child.wait();
    let _logged = out_thread.join().unwrap_or_default();
    let _ = err_thread.join();
    let seconds = started.elapsed().as_secs_f64();
    let code = status.as_ref().ok().and_then(|s| s.code()).unwrap_or(1);
    let result_path = Path::new(dir).join("result.json");
    let summary = fs::read_to_string(&result_path).unwrap_or_else(|_| "{}".into());
    let ok = code == 0;
    let id = ledger::append_run(
        nest,
        "code-loop",
        "agent",
        seconds,
        &format!(
            "{{\"harness\":\"loop\",\"model\":\"{}\",\"endpoint\":\"{}\",\"dir\":\"{}\"}}",
            esc(model),
            esc(endpoint),
            esc(dir)
        ),
        &summary_or(&summary, ok),
    );
    ledger::append_turn(nest, "lithium-agents", "loop", model, "overlap", &summary, &id);
    let ok_json = if ok { "true" } else { "false" };
    let obj = format!(
        "{{\"ok\":{ok_json},\"contract\":\"{CONTRACT}\",\"cmd\":\"code\",\"harness\":\"loop\",\"model\":\"{}\",\"endpoint\":\"{}\",\"workload_id\":\"{}\",\"session_id\":\"lithium-agents\",\"seconds\":{seconds:.3},\"exit\":{code},\"cloud\":\"refused\"}}",
        esc(model),
        esc(endpoint),
        esc(&id)
    );
    util::emit(json, &format!("harness loop exit {code} · {seconds:.1}s · {id}"), &obj, ok)
}

pub fn import_result(nest: &Path, path: &str, json: bool) -> ExitCode {
    let summary = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            return util::emit(
                json,
                &format!("cannot read {path}: {e}"),
                &format!("{{\"ok\":false,\"contract\":\"{CONTRACT}\",\"status\":\"error\"}}"),
                false,
            );
        }
    };
    let ok = summary.contains("\"ok\": true") || summary.contains("\"ok\":true");
    if let Some(id) = ledger::existing_import(nest, path) {
        return util::emit(
            json,
            &format!("already imported {path} · {id}"),
            &format!("{{\"ok\":true,\"contract\":\"{CONTRACT}\",\"cmd\":\"agents import\",\"workload_id\":\"{}\",\"idempotent\":true,\"cloud\":\"refused\"}}", esc(&id)),
            true,
        );
    }
    let id = ledger::append_run(
        nest,
        "code-loop",
        "agent",
        0.0,
        &format!("{{\"harness\":\"loop\",\"imported\":\"{}\"}}", esc(path)),
        &summary_or(&summary, ok),
    );
    let ok_json = if ok { "true" } else { "false" };
    util::emit(
        json,
        &format!("imported {path} · {id}"),
        &format!("{{\"ok\":{ok_json},\"contract\":\"{CONTRACT}\",\"cmd\":\"agents import\",\"workload_id\":\"{}\",\"cloud\":\"refused\"}}", esc(&id)),
        ok,
    )
}

fn summary_or(summary: &str, ok: bool) -> String {
    let trimmed = summary.trim();
    if trimmed.starts_with('{') {
        trimmed.to_string()
    } else if ok {
        "{\"ok\":true}".into()
    } else {
        "{\"ok\":false}".into()
    }
}

fn version_line(name: &str, path_env: &str) -> String {
    let Some(bin) = exe_on(path_env, name) else {
        return String::new();
    };
    let out = Command::new(&bin)
        .arg("--version")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output();
    match out {
        Ok(o) => {
            let mut text = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if text.is_empty() {
                text = String::from_utf8_lossy(&o.stderr).trim().to_string();
            }
            text.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string()
        }
        Err(_) => String::new(),
    }
}

fn json_strings(items: &[String]) -> String {
    format!("[{}]", items.iter().map(|s| format!("\"{}\"", esc(s))).collect::<Vec<_>>().join(","))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn finds_exe_on_path() {
        let root = std::env::temp_dir().join("wave-n-bins-li");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("aider.exe"), b"").unwrap();
        fs::write(root.join("opencode.cmd"), b"").unwrap();
        let path = root.display().to_string();
        let mut found = discover(&path, &["aider", "opencode", "missing"]);
        found.sort();
        assert_eq!(found, vec!["aider".to_string(), "opencode".to_string()]);
    }
}
