use crate::manifest::{require_manifest_with_flake, Manifest};
use crate::nix;
use anyhow::Result;

const PROCESS_COMPOSE_FILE: &str = ".builds/process-compose.yaml";

pub fn run(detach: bool) -> Result<()> {
    let (manifest_path, m) = require_manifest_with_flake()?;
    if m.services.is_empty() {
        anyhow::bail!("no services defined — add a [services.<name>] block in builds.toml");
    }
    let dir = manifest_path.parent().unwrap();
    let compose_path = dir.join(PROCESS_COMPOSE_FILE);
    std::fs::create_dir_all(compose_path.parent().unwrap())?;
    std::fs::write(&compose_path, render_process_compose(&m))?;
    println!("→ wrote {}", compose_path.display());

    let flake_ref = nix::local_flake_ref(dir);
    let mut cmd = nix::command();
    cmd.args(["develop", &flake_ref, "--command", "process-compose", "up"])
        .args(["--config"])
        .arg(&compose_path);
    if detach {
        cmd.arg("--detached");
    }
    let status = cmd.status()?;
    std::process::exit(status.code().unwrap_or(1));
}

fn render_process_compose(m: &Manifest) -> String {
    let mut out = String::from("version: \"0.5\"\nprocesses:\n");
    for (name, s) in &m.services {
        out.push_str(&format!("  {name}:\n"));
        out.push_str(&format!("    command: {}\n", yaml_escape(&s.command)));
        if s.is_tty {
            out.push_str("    is_tty: true\n");
        }
    }
    out
}

fn yaml_escape(s: &str) -> String {
    if s.contains(':') || s.contains('#') || s.contains('"') || s.contains('\'') {
        let escaped = s.replace('\\', "\\\\").replace('"', "\\\"");
        format!("\"{escaped}\"")
    } else {
        s.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::Service;

    #[test]
    fn renders_two_services() {
        let mut m = Manifest::new("x");
        m.services.insert(
            "pg".into(),
            Service {
                command: "postgres -D ./.data".into(),
                is_tty: false,
            },
        );
        m.services.insert(
            "redis".into(),
            Service {
                command: "redis-server".into(),
                is_tty: false,
            },
        );
        let out = render_process_compose(&m);
        assert!(out.contains("pg:"));
        assert!(out.contains("redis:"));
        assert!(out.contains("postgres -D"));
    }

    #[test]
    fn is_tty_flag_present() {
        let mut m = Manifest::new("x");
        m.services.insert(
            "shell".into(),
            Service {
                command: "sh".into(),
                is_tty: true,
            },
        );
        let out = render_process_compose(&m);
        assert!(out.contains("is_tty: true"));
    }

    #[test]
    fn yaml_escapes_colons() {
        assert_eq!(yaml_escape("http://x"), "\"http://x\"");
        assert_eq!(yaml_escape("simple"), "simple");
    }
}
