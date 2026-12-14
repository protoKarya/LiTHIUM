//! Live probes of seats the mesh already publishes. Not a new registry.
use crate::http;
use crate::util::{self, CONTRACT};
use std::time::Duration;

#[derive(Clone, Copy)]
pub struct Seat {
    pub id: &'static str,
    pub host: &'static str,
    pub port: u16,
    pub probe: &'static str,
    pub dialect: &'static str,
    pub role: &'static str,
    pub timeout_ms: u64,
}

pub const SEATS: &[Seat] = &[
    Seat { id: "hud", host: "127.0.0.1", port: 8095, probe: "/api/healthz", dialect: "hud", role: "expression", timeout_ms: 400 },
    Seat { id: "ollama", host: "127.0.0.1", port: 11434, probe: "/api/tags", dialect: "ollama", role: "chair-inference", timeout_ms: 500 },
    Seat { id: "fleet", host: "127.0.0.1", port: 11435, probe: "/api/tags", dialect: "ollama", role: "fleet-mouth", timeout_ms: 400 },
    Seat { id: "atomic", host: "127.0.0.1", port: 7780, probe: "/v1/models", dialect: "openai", role: "atomic-mouth", timeout_ms: 400 },
    Seat { id: "basalt", host: "127.0.0.1", port: 18080, probe: "/v1/models", dialect: "openai", role: "basalt-inference", timeout_ms: 500 },
    Seat { id: "comfyui", host: "127.0.0.1", port: 8188, probe: "/system_stats", dialect: "comfy", role: "image", timeout_ms: 400 },
    Seat { id: "qdrant", host: "127.0.0.1", port: 6333, probe: "/readyz", dialect: "retrieval", role: "embeddings", timeout_ms: 400 },
    Seat { id: "biomeGate", host: "192.168.4.114", port: 11434, probe: "/api/tags", dialect: "ollama", role: "hpc-probe", timeout_ms: 700 },
    Seat { id: "biome-hpc", host: "192.168.4.114", port: 8097, probe: "/", dialect: "hpc", role: "hpc-backend", timeout_ms: 800 },
    Seat { id: "eastGate", host: "192.168.4.248", port: 11436, probe: "/api/tags", dialect: "ollama", role: "execution-probe", timeout_ms: 700 },
    Seat { id: "eastGate-pulse", host: "192.168.4.248", port: 8443, probe: "/pulse", dialect: "gate", role: "execution-seat", timeout_ms: 700 },
];

pub fn seat(id: &str) -> Option<&'static Seat> {
    SEATS.iter().find(|s| s.id.eq_ignore_ascii_case(id))
}

pub fn alive(s: &Seat) -> bool {
    http::probe(s.host, s.port, s.probe, s.timeout_ms)
}

pub fn snapshot() -> Vec<(&'static Seat, bool)> {
    SEATS.iter().map(|s| (s, alive(s))).collect()
}

pub fn provider_array(rows: &[(&Seat, bool)]) -> String {
    let body = rows
        .iter()
        .map(|(s, up)| {
            format!(
                "{{\"id\":\"{}\",\"alive\":{},\"layer\":\"{}\",\"dialect\":\"{}\",\"role\":\"{}\",\"url\":\"http://{}:{}\",\"probe\":\"{}\"}}",
                s.id,
                up,
                if *up { "reachable" } else { "capability_unavailable" },
                s.dialect,
                s.role,
                s.host,
                s.port,
                s.probe
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    format!("[{body}]")
}

pub fn json_providers(rows: &[(&Seat, bool)]) -> String {
    format!(
        "{{\"ok\":true,\"contract\":\"{CONTRACT}\",\"cmd\":\"discover\",\"law\":\"live probe · no silent cloud · no new registry\",\"production_pin\":\"{}\",\"providers\":{}}}",
        util::PIN,
        provider_array(rows)
    )
}

pub fn human_providers(rows: &[(&Seat, bool)]) -> String {
    let mut lines = vec![format!("LiTHIUM discover · pin {} · live seats", util::PIN)];
    for (s, up) in rows {
        let mark = if *up { "up" } else { "capability_unavailable" };
        lines.push(format!("  {:<16} {mark:<24} http://{}:{}{}", s.id, s.host, s.port, s.probe));
    }
    lines.join("\n")
}

pub fn models_for(s: &Seat) -> Result<Vec<String>, String> {
    let reply = http::get(s.host, s.port, s.probe, Duration::from_millis(s.timeout_ms.max(1500)))?;
    if reply.status != 200 {
        return Err(format!("HTTP {}", reply.status));
    }
    let key = if s.dialect == "openai" { "id" } else { "name" };
    Ok(util::json_strings(&reply.body, key))
}

pub fn first_model(s: &Seat) -> Result<String, String> {
    let models = models_for(s)?;
    models.into_iter().next().ok_or_else(|| "no models listed".into())
}

