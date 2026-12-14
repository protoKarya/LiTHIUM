//! Shared JSON and nest lookup. No second registry.
use std::env;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub const VERSION: &str = "0.2.0";
pub const CONTRACT: &str = "lithium.cli.v1";
pub const PIN: &str = "qwen3:8b";

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

pub fn json_str(raw: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let idx = raw.find(&needle)?;
    let rest = raw[idx + needle.len()..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                '/' => out.push('/'),
                other => out.push(other),
            },
            c => out.push(c),
        }
    }
    None
}

pub fn json_strings(raw: &str, key: &str) -> Vec<String> {
    let mut out = Vec::new();
    let needle = format!("\"{key}\"");
    let mut search = raw;
    while let Some(idx) = search.find(&needle) {
        let rest = &search[idx + needle.len()..];
        if let Some(v) = json_str(&format!("{needle}{rest}"), key) {
            if !v.is_empty() && !out.contains(&v) {
                out.push(v);
            }
        }
        search = &search[idx + needle.len()..];
    }
    out
}

pub fn toml_str(raw: &str, key: &str) -> Option<String> {
    let needle = format!("{key} = \"");
    let i = raw.find(&needle)?;
    let rest = &raw[i + needle.len()..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

/// Gaia nest (data/gut) and the LiTHIUM tree under it.
pub fn roots() -> (PathBuf, PathBuf) {
    if let Ok(nest) = env::var("LITHIUM_NEST") {
        let nest = PathBuf::from(nest);
        let lith = nest.join("protoKarya").join("LiTHIUM");
        if lith.join("packages").is_dir() {
            return (nest, lith);
        }
        if nest.join("packages").is_dir() {
            return (nest.clone(), nest);
        }
    }
    let mut cands = Vec::new();
    if let Ok(cwd) = env::current_dir() {
        cands.push(cwd);
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(p) = exe.parent() {
            cands.push(p.to_path_buf());
        }
    }
    for start in cands {
        let mut p = start;
        for _ in 0..8 {
            if p.join("data").join("gut").is_dir() {
                let lith = p.join("protoKarya").join("LiTHIUM");
                if lith.join("packages").is_dir() {
                    return (p.clone(), lith);
                }
            }
            if p.join("packages").is_dir() && p.join("Cargo.toml").is_file() {
                if let Some(parent) = p.parent().and_then(|x| x.parent()) {
                    if parent.join("data").join("gut").is_dir() {
                        return (parent.to_path_buf(), p);
                    }
                }
            }
            if let Some(up) = p.parent() {
                p = up.to_path_buf();
            } else {
                break;
            }
        }
    }
    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    (cwd.clone(), cwd)
}

pub fn gate_name() -> String {
    env::var("GAIA_GATE")
        .or_else(|_| env::var("COMPUTERNAME"))
        .or_else(|_| env::var("HOSTNAME"))
        .unwrap_or_else(|_| "local".into())
}

pub fn gpu_sample() -> String {
    let out = std::process::Command::new("nvidia-smi")
        .args(["--query-gpu=memory.used,utilization.gpu,power.draw", "--format=csv,noheader"])
        .output();
    match out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        _ => String::new(),
    }
}

pub fn emit(json_mode: bool, human: &str, obj: &str, ok: bool) -> std::process::ExitCode {
    if json_mode {
        println!("{obj}");
    } else if ok {
        println!("{human}");
    } else {
        eprintln!("{human}");
    }
    if ok {
        std::process::ExitCode::SUCCESS
    } else if obj.contains("capability_unavailable") {
        std::process::ExitCode::from(2)
    } else {
        std::process::ExitCode::from(1)
    }
}

pub fn unavailable(json_mode: bool, capability: &str, hint: &str) -> std::process::ExitCode {
    let obj = format!(
        "{{\"ok\":false,\"contract\":\"{CONTRACT}\",\"status\":\"capability_unavailable\",\"capability\":\"{}\",\"hint\":\"{}\",\"cloud\":\"refused\"}}",
        esc(capability),
        esc(hint)
    );
    emit(
        json_mode,
        &format!("capability_unavailable: {capability} — {hint}"),
        &obj,
        false,
    )
}

