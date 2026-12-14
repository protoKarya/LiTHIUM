//! Read-only placement. Does not load, unload, or kill anything.
use crate::discover;
use crate::http;
use crate::ledger;
use crate::util::{self, esc, CONTRACT};
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

pub fn show(nest: &Path, mode: &str, json: bool) -> std::process::ExitCode {
    let mode = if mode.is_empty() { "interactive" } else { mode };
    let advice = match mode {
        "interactive" | "development" | "gaming" | "scientific" | "batch" | "idle" => mode,
        _ => {
            return util::emit(
                json,
                "lithium profile [interactive|gaming|development|scientific|batch|idle]",
                &format!("{{\"ok\":false,\"contract\":\"{CONTRACT}\",\"status\":\"error\",\"error\":\"unknown profile\"}}"),
                false,
            );
        }
    };
    let rows = discover::snapshot();
    let basalt_up = rows.iter().any(|(s, up)| s.id == "basalt" && *up);
    let biome_up = rows.iter().any(|(s, up)| s.id == "biomeGate" && *up);
    let gpu = gpu_line();
    let ctx = basalt_ctx();
    let place = match advice {
        "gaming" | "batch" | "scientific" => "biomeGate ollama :11434 · live plate :8097 · CPU knee 32 physical threads · 5060 is the accelerator · do not load a Northgate model",
        "development" => "OpenCode via config/opencode.basalt.json · do not load qwen3.6 · do not load qwen4 while a game holds the 5090",
        "idle" => "change nothing · do not load a model",
        _ => "chair stays interactive · Basalt qwen4 only if the game-share lease is free · no new model load",
    };
    let started = Instant::now();
    let id = ledger::append_run(
        nest,
        "profile",
        "agent",
        started.elapsed().as_secs_f64(),
        &format!("{{\"profile\":\"{advice}\",\"place\":\"{}\"}}", esc(place)),
        &format!("{{\"ok\":true,\"changed\":false}}"),
    );
    let obj = format!(
        "{{\"ok\":true,\"contract\":\"{CONTRACT}\",\"cmd\":\"profile\",\"profile\":\"{advice}\",\"changed\":false,\"basalt_up\":{basalt_up},\"biomeGate_up\":{biome_up},\"basalt_context\":\"{}\",\"gpu\":\"{}\",\"place\":\"{}\",\"workload_id\":\"{}\",\"qwen36\":\"not_loaded\",\"unload_qwen4\":\"requires_authorization\"}}",
        esc(&ctx),
        esc(&gpu),
        esc(place),
        esc(&id)
    );
    let human = format!(
        "profile {advice} · no process changes\n{place}\nbasalt {basalt_up} · context {ctx}\nbiomeGate {biome_up}\ngpu {gpu}"
    );
    util::emit(json, &human, &obj, true)
}

fn gpu_line() -> String {
    let out = Command::new("nvidia-smi")
        .args(["--query-gpu=memory.used,memory.total,utilization.gpu", "--format=csv,noheader"])
        .output();
    match out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        _ => "unavailable".into(),
    }
}

fn basalt_ctx() -> String {
    match http::get("127.0.0.1", 18080, "/v1/models", Duration::from_millis(800)) {
        Ok(r) if r.body.contains("\"id\": \"qwen4\"") || r.body.contains("\"id\":\"qwen4\"") => {
            if let Some(i) = r.body.find("\"context_length\":") {
                let rest = &r.body[i + 17..];
                let n: String = rest.chars().skip_while(|c| c.is_whitespace()).take_while(|c| c.is_ascii_digit()).collect();
                if n.is_empty() { "qwen4".into() } else { format!("qwen4 {n}") }
            } else {
                "qwen4".into()
            }
        }
        Ok(_) => "up, qwen4 not listed".into(),
        Err(_) => "down".into(),
    }
}
