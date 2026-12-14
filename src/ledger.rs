//! Same session files and experiment ledger HUD already reads.
use crate::util::{self, esc};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub fn session_path(nest: &Path, id: &str) -> PathBuf {
    let safe: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(64).collect();
    nest.join("data").join("gut").join("gaia-sessions").join(format!("{safe}.json"))
}

pub fn runs_path(nest: &Path) -> PathBuf {
    nest.join("data").join("gut").join("experiment-runs.jsonl")
}

pub fn append_turn(nest: &Path, sid: &str, provider: &str, model: &str, prompt: &str, response: &str, workload_id: &str) {
    let path = session_path(nest, sid);
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let turn = format!(
        "{{\"ts\":{},\"provider\":\"{}\",\"model\":\"{}\",\"prompt\":\"{}\",\"thinking\":\"\",\"response\":\"{}\",\"workload_id\":\"{}\",\"source\":\"lithium\"}}",
        util::now(),
        esc(provider),
        esc(model),
        esc(prompt),
        esc(&clip(response, 8000)),
        esc(workload_id)
    );
    let mut hist = fs::read_to_string(&path).unwrap_or_else(|_| {
        format!(
            "{{\"ok\":true,\"id\":\"{}\",\"source\":\"lithium\",\"contract\":\"{}\",\"turns\":[]}}",
            esc(sid),
            util::CONTRACT
        )
    });
    if !hist.contains("\"turns\"") {
        hist = format!(
            "{{\"ok\":true,\"id\":\"{}\",\"source\":\"lithium\",\"turns\":[]}}",
            esc(sid)
        );
    }
    let hist = if let Some(i) = hist.rfind(']') {
        let (a, b) = hist.split_at(i);
        let comma = if a.contains("\"prompt\"") { "," } else { "" };
        format!("{a}{comma}{turn}{b}")
    } else {
        format!(
            "{{\"ok\":true,\"id\":\"{}\",\"source\":\"lithium\",\"turns\":[{turn}]}}",
            esc(sid)
        )
    };
    let _ = fs::write(&path, hist);
}

/// Earlier import of the same file. Historical lines are left as they are.
pub fn existing_import(nest: &Path, path: &str) -> Option<String> {
    let marker = format!("\"imported\":\"{}\"", esc(path));
    let raw = fs::read_to_string(runs_path(nest)).unwrap_or_default();
    raw.lines().rev().find(|line| line.contains(&marker)).and_then(|line| {
        let key = "\"id\":\"";
        let start = line.find(key)? + key.len();
        let rest = &line[start..];
        let end = rest.find('"')?;
        Some(rest[..end].to_string())
    })
}

pub fn append_run(nest: &Path, kind: &str, interaction: &str, seconds: f64, params: &str, result: &str) -> String {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let id = format!("lithium-{ms}-{}", kind.chars().take(12).collect::<String>());
    let path = runs_path(nest);
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let line = format!(
        "{{\"id\":\"{}\",\"ts\":{},\"gate\":\"{}\",\"lab\":\"lithium\",\"kind\":\"{}\",\"source\":\"lithium-cli\",\"interaction\":\"{}\",\"seed\":\"\",\"seconds\":{:.3},\"params\":{},\"result\":{}}}\n",
        esc(&id),
        util::now(),
        esc(&util::gate_name()),
        esc(kind),
        esc(interaction),
        seconds,
        if params.trim_start().starts_with('{') { params.to_string() } else { "{}".into() },
        if result.trim_start().starts_with('{') { result.to_string() } else { "{}".into() }
    );
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = f.write_all(line.as_bytes());
    }
    id
}

pub fn recent_lithium(nest: &Path, limit: usize) -> Vec<String> {
    let raw = fs::read_to_string(runs_path(nest)).unwrap_or_default();
    let mut lines: Vec<String> = raw
        .lines()
        .filter(|l| l.contains("\"lab\":\"lithium\"") || l.contains("\"lab\": \"lithium\""))
        .map(|s| s.to_string())
        .collect();
    if lines.len() > limit {
        lines = lines.split_off(lines.len() - limit);
    }
    lines.reverse();
    lines
}

fn clip(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_import_finds_the_first_line() {
        let dir = std::env::temp_dir().join(format!("lithium-import-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = "N:/wave-o-work/qwen3-single.json";
        let params = format!("{{\"imported\":\"{}\"}}", esc(path));
        let id1 = append_run(&dir, "code-loop", "agent", 0.0, &params, r#"{"ok":false}"#);
        assert_eq!(existing_import(&dir, path).as_deref(), Some(id1.as_str()));
        let _ = fs::remove_dir_all(&dir);
    }
}
