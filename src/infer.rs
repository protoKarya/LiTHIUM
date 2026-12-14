//! Consume an already-discovered runtime. No failover to cloud. No silent runtime switch.
use crate::discover::{self, Seat};
use crate::http;
use crate::ledger;
use crate::util::{self, esc, CONTRACT, PIN};
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant};

pub struct Ask {
    pub runtime: String,
    pub model: String,
    pub prompt: String,
    pub session: String,
    pub stream: bool,
    pub timeout: Duration,
    pub json: bool,
    pub kind: String,
    pub interaction: String,
}

pub fn ask(nest: &Path, opts: Ask) -> ExitCode {
    if opts.prompt.trim().is_empty() {
        return util::unavailable(opts.json, "prompt", "pass words after the command or --prompt");
    }
    let runtime = if opts.runtime.is_empty() { "ollama".into() } else { opts.runtime.clone() };
    let Some(seat) = discover::seat(&runtime) else {
        return util::unavailable(opts.json, &runtime, "unknown runtime · lithium runtime list");
    };
    if seat.dialect != "ollama" && seat.dialect != "openai" {
        return util::unavailable(opts.json, seat.id, "seat is not an inference runtime");
    }
    if !discover::alive(seat) {
        let _ = record(nest, &opts, seat.id, "", false, "capability_unavailable", 0.0, "", "");
        return util::unavailable(
            opts.json,
            seat.id,
            &format!("http://{}:{} {} · no silent failover", seat.host, seat.port, seat.probe),
        );
    }
    let model = match resolve_model(seat, &opts.model) {
        Ok(m) => m,
        Err(e) => return util::unavailable(opts.json, seat.id, &e),
    };
    let gpu_before = util::gpu_sample();
    let t0 = Instant::now();
    let inferred = complete(seat, &model, &opts.prompt, opts.stream && !opts.json, opts.timeout);
    let seconds = t0.elapsed().as_secs_f64();
    let gpu_after = util::gpu_sample();
    match inferred {
        Ok(text) => {
            let wid = record(nest, &opts, seat.id, &model, true, "ok", seconds, &gpu_before, &gpu_after);
            ledger::append_turn(nest, &opts.session, seat.id, &model, &opts.prompt, &text, &wid);
            let shown = if text.trim().is_empty() { "(empty response)".into() } else { text.clone() };
            let obj = format!(
                "{{\"ok\":true,\"contract\":\"{CONTRACT}\",\"cmd\":\"{}\",\"workload_id\":\"{}\",\"session_id\":\"{}\",\"runtime\":\"{}\",\"model\":\"{}\",\"seconds\":{:.3},\"response\":\"{}\",\"gpu_before\":\"{}\",\"gpu_after\":\"{}\",\"history\":\"/api/gaia/session?id={}\",\"ledger\":\"/api/experiments/runs\"}}",
                esc(&opts.kind),
                esc(&wid),
                esc(&opts.session),
                seat.id,
                esc(&model),
                seconds,
                esc(&shown),
                esc(&gpu_before),
                esc(&gpu_after),
                esc(&opts.session)
            );
            if opts.json {
                println!("{obj}");
            } else if !(opts.stream) {
                println!("{shown}");
            } else if text.trim().is_empty() {
                println!("(empty response)");
            }
            if !opts.json {
                let _ = std::io::Write::flush(&mut std::io::stdout());
                eprintln!("workload {wid} · session {} · {seconds:.1}s · {model}", opts.session);
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            let cancelled = e == "cancelled";
            let _ = record(
                nest,
                &opts,
                seat.id,
                &model,
                false,
                if cancelled { "cancelled" } else { "error" },
                seconds,
                &gpu_before,
                &gpu_after,
            );
            if cancelled {
                let obj = format!(
                    "{{\"ok\":false,\"contract\":\"{CONTRACT}\",\"status\":\"cancelled\",\"capability\":\"{}\",\"model\":\"{}\",\"seconds\":{:.3}}}",
                    seat.id,
                    esc(&model),
                    seconds
                );
                if opts.json {
                    println!("{obj}");
                } else {
                    eprintln!("cancelled: {seat_id} after {seconds:.1}s", seat_id = seat.id);
                }
                return ExitCode::from(3);
            }
            let obj = format!(
                "{{\"ok\":false,\"contract\":\"{CONTRACT}\",\"status\":\"error\",\"capability\":\"{}\",\"model\":\"{}\",\"error\":\"{}\",\"seconds\":{:.3}}}",
                seat.id,
                esc(&model),
                esc(&e),
                seconds
            );
            util::emit(opts.json, &format!("error: {e}"), &obj, false)
        }
    }
}

fn resolve_model(seat: &Seat, requested: &str) -> Result<String, String> {
    if seat.dialect == "ollama" {
        if requested.is_empty() {
            return Ok(PIN.to_string());
        }
        if requested.starts_with("gaia-tissue") {
            return Err(format!("{requested} is archived and is not rewritten to {PIN}"));
        }
        return Ok(requested.to_string());
    }
    if !requested.is_empty() {
        return Ok(requested.to_string());
    }
    discover::first_model(seat).map_err(|e| format!("model enumeration failed: {e}"))
}

fn complete(seat: &Seat, model: &str, prompt: &str, stream: bool, timeout: Duration) -> Result<String, String> {
    if seat.dialect == "ollama" && stream {
        let body = format!(
            "{{\"model\":\"{}\",\"prompt\":\"{}\",\"stream\":true,\"options\":{{\"num_predict\":256}}}}",
            esc(model),
            esc(prompt)
        );
        let mut acc = String::new();
        let end = http::post_lines(seat.host, seat.port, "/api/generate", &body, timeout, |line| {
            if let Some(piece) = util::json_str(line, "response") {
                print!("{piece}");
                let _ = std::io::Write::flush(&mut std::io::stdout());
                acc.push_str(&piece);
            }
        })?;
        println!();
        if end.timed_out {
            return Err("cancelled".into());
        }
        if end.status != 200 && acc.is_empty() {
            return Err(format!("HTTP {}", end.status));
        }
        return Ok(acc);
    }
    if seat.dialect == "ollama" {
        let body = format!(
            "{{\"model\":\"{}\",\"prompt\":\"{}\",\"stream\":false,\"options\":{{\"num_predict\":256}}}}",
            esc(model),
            esc(prompt)
        );
        let reply = http::post(seat.host, seat.port, "/api/generate", &body, timeout)?;
        if reply.status != 200 {
            return Err(format!("HTTP {} {}", reply.status, clip(&reply.body, 180)));
        }
        return Ok(util::json_str(&reply.body, "response").unwrap_or_default());
    }
    if stream {
        let body = format!(
            "{{\"model\":\"{}\",\"messages\":[{{\"role\":\"user\",\"content\":\"{}\"}}],\"max_tokens\":256,\"temperature\":0,\"stream\":true}}",
            esc(model),
            esc(prompt)
        );
        let mut acc = String::new();
        let end = http::post_lines(seat.host, seat.port, "/v1/chat/completions", &body, timeout, |line| {
            let line = line.strip_prefix("data:").unwrap_or(line).trim();
            if line.is_empty() || line == "[DONE]" {
                return;
            }
            if line.contains("\"delta\"") {
                if let Some(piece) = util::json_str(line, "content") {
                    print!("{piece}");
                    let _ = std::io::Write::flush(&mut std::io::stdout());
                    acc.push_str(&piece);
                }
            } else if acc.is_empty() {
                if let Some(piece) = util::json_str(line, "content") {
                    print!("{piece}");
                    let _ = std::io::Write::flush(&mut std::io::stdout());
                    acc.push_str(&piece);
                }
            }
        })?;
        println!();
        if end.timed_out {
            return Err("cancelled".into());
        }
        if end.status != 200 && acc.is_empty() {
            return Err(format!("HTTP {}", end.status));
        }
        return Ok(acc);
    }
    let body = format!(
        "{{\"model\":\"{}\",\"messages\":[{{\"role\":\"user\",\"content\":\"{}\"}}],\"max_tokens\":256,\"temperature\":0,\"stream\":false}}",
        esc(model),
        esc(prompt)
    );
    let reply = http::post(seat.host, seat.port, "/v1/chat/completions", &body, timeout)?;
    if reply.status != 200 {
        return Err(format!("HTTP {} {}", reply.status, clip(&reply.body, 180)));
    }
    Ok(util::json_str(&reply.body, "content").unwrap_or_default())
}

fn record(
    nest: &Path,
    opts: &Ask,
    runtime: &str,
    model: &str,
    ok: bool,
    status: &str,
    seconds: f64,
    gpu_before: &str,
    gpu_after: &str,
) -> String {
    let params = format!(
        "{{\"runtime\":\"{}\",\"model\":\"{}\",\"session\":\"{}\",\"kind\":\"{}\"}}",
        esc(runtime),
        esc(model),
        esc(&opts.session),
        esc(&opts.kind)
    );
    let result = format!(
        "{{\"ok\":{},\"status\":\"{}\",\"gpu_before\":\"{}\",\"gpu_after\":\"{}\"}}",
        ok,
        esc(status),
        esc(gpu_before),
        esc(gpu_after)
    );
    ledger::append_run(nest, &opts.kind, &opts.interaction, seconds, &params, &result)
}

fn clip(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

#[cfg(test)]
mod tests {
    use super::resolve_model;
    use crate::discover::Seat;

    fn ollama() -> Seat {
        Seat {
            id: "ollama",
            host: "127.0.0.1",
            port: 11434,
            probe: "/api/tags",
            dialect: "ollama",
            role: "test",
            timeout_ms: 1,
        }
    }

    #[test]
    fn omitted_model_uses_the_pin() {
        assert_eq!(resolve_model(&ollama(), "").unwrap(), "qwen3:8b");
    }

    #[test]
    fn a_named_model_is_not_replaced() {
        assert_eq!(resolve_model(&ollama(), "qwen3.5:2b").unwrap(), "qwen3.5:2b");
        assert_eq!(resolve_model(&ollama(), "hermes4:14b").unwrap(), "hermes4:14b");
    }

    #[test]
    fn archived_tissue_is_not_rewritten() {
        let err = resolve_model(&ollama(), "gaia-tissue-code:2026-12-07").unwrap_err();
        assert!(err.contains("archived"), "{err}");
        assert!(!err.contains("qwen3.5"), "{err}");
    }
}
