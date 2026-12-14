//! lithium — list packages, print manifests, invoke bioinformatics rehearsal runner.
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

fn root() -> PathBuf {
    env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .and_then(|d| {
            // target/debug or release → repo root
            d.parent()
                .and_then(|p| p.parent())
                .map(|p| p.to_path_buf())
        })
        .filter(|p| p.join("packages").is_dir())
        .unwrap_or_else(|| env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

fn list_packages(root: &Path) {
    let dir = root.join("packages");
    println!("LiTHIUM packages (capability-addressed · not a new Spring):\n");
    if let Ok(rd) = fs::read_dir(&dir) {
        let mut names: Vec<_> = rd.filter_map(|e| e.ok()).collect();
        names.sort_by_key(|e| e.file_name());
        for e in names {
            let p = e.path().join("package.toml");
            if p.is_file() {
                let raw = fs::read_to_string(&p).unwrap_or_default();
                let id = field(&raw, "id").unwrap_or_else(|| e.file_name().to_string_lossy().into());
                let status = field(&raw, "status").unwrap_or_else(|| "unknown".into());
                let obj = field(&raw, "scientific_objective").unwrap_or_default();
                println!("  {id:28} [{status}]");
                if !obj.is_empty() {
                    println!("      {obj}");
                }
            }
        }
    }
    println!("\nLaw: Springs validate · primals compute · Gaia composes · HUD expresses · LiTHIUM applies.");
}

fn field(raw: &str, key: &str) -> Option<String> {
    let needle = format!("{key} = \"");
    let i = raw.find(&needle)?;
    let rest = &raw[i + needle.len()..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn show_package(root: &Path, name: &str) -> ExitCode {
    let p = root.join("packages").join(name).join("package.toml");
    match fs::read_to_string(&p) {
        Ok(s) => {
            print!("{s}");
            ExitCode::SUCCESS
        }
        Err(_) => {
            eprintln!("capability_unavailable: package {name}");
            ExitCode::FAILURE
        }
    }
}

fn run_bioinformatics(root: &Path) -> ExitCode {
    let runner = root.join("packages/bioinformatics/run.py");
    if !runner.is_file() {
        eprintln!("capability_unavailable: {}", runner.display());
        return ExitCode::FAILURE;
    }
    // Prefer python3 (LAN Linux); fall back to python (Windows / some PATH layouts).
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

fn discover_mesh() -> ExitCode {
    // Prefer HUD mesh surface when nest chair is up — never invent cloud.
    let urls = [
        "http://127.0.0.1:8095/api/mesh-capabilities",
        "http://127.0.0.1:8095/api/spring-capabilities",
        "http://127.0.0.1:8095/api/lithium",
    ];
    for u in urls {
        match std::net::TcpStream::connect_timeout(
            &"127.0.0.1:8095".parse().unwrap(),
            std::time::Duration::from_millis(400),
        ) {
            Ok(_) => {
                println!("HUD reachable · probe: {u}");
                // tiny GET via std only is awkward; print hint for humans/Gaia
            }
            Err(_) => {
                eprintln!("capability_unavailable: HUD :8095 — start gaia-hud or run package locally");
                return ExitCode::FAILURE;
            }
        }
        break;
    }
    println!("Discover via: GET /api/lithium · /api/mesh-capabilities · /api/spring-capabilities");
    println!("Place via: POST /api/capability-place {{\"workload\":\"bioinformatics\"}}");
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let root = root();
    match args.first().map(String::as_str) {
        None | Some("list") | Some("packages") => {
            list_packages(&root);
            ExitCode::SUCCESS
        }
        Some("show") => {
            let name = args.get(1).map(String::as_str).unwrap_or("bioinformatics");
            show_package(&root, name)
        }
        Some("run") | Some("bioinformatics") => run_bioinformatics(&root),
        Some("discover") | Some("mesh") => discover_mesh(),
        Some("help") | Some("-h") | Some("--help") => {
            eprintln!(
                "lithium — protoKarya applied scientific packages\n\
                 usage:\n  lithium list\n  lithium show <package>\n  lithium run          # bioinformatics rehearsal\n  lithium discover     # HUD/mesh hints\n"
            );
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("unknown command: {other}");
            ExitCode::FAILURE
        }
    }
}
