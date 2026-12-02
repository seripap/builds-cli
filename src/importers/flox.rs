use super::ImportResult;
use crate::manifest::Service;
use anyhow::{Context, Result};
use std::path::Path;
use toml_edit::{DocumentMut, Item};

pub fn parse(path: &Path) -> Result<ImportResult> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let doc: DocumentMut = text
        .parse()
        .with_context(|| format!("parsing {}", path.display()))?;

    let mut r = ImportResult {
        source: "flox",
        source_path: path.to_path_buf(),
        ..Default::default()
    };

    // [install.<name>] with .pkg-path = "<nixpkgs attr>" (and optional .version, .systems)
    if let Some(install) = doc.get("install").and_then(Item::as_table) {
        for (name, item) in install.iter() {
            let Some(inner) = item.as_table_like() else {
                r.warnings
                    .push(format!("install.{name}: not a table — skipped"));
                continue;
            };
            let attr = inner
                .get("pkg-path")
                .and_then(|i| i.as_str())
                .unwrap_or(name)
                .to_string();
            // Flake refs like `nixpkgs#foo.bar` → use the last segment.
            let attr = attr.rsplit('.').next().unwrap_or(&attr).to_string();
            if let Some(v) = inner.get("version").and_then(|i| i.as_str()) {
                r.warnings.push(format!(
                    "flox version constraint `{v}` on `{name}` ignored — pin by attribute name instead (e.g. `nodejs_22`)"
                ));
            }
            if inner.get("systems").is_some() {
                r.warnings.push(format!(
                    "install.{name}.systems ignored (we build for all systems by default)"
                ));
            }
            r.packages.push((attr, None));
        }
    }

    if let Some(vars) = doc.get("vars").and_then(Item::as_table) {
        for (k, v) in vars.iter() {
            if let Some(s) = v.as_str() {
                r.env_vars.insert(k.to_string(), s.to_string());
            }
        }
    }

    if let Some(hook) = doc.get("hook").and_then(Item::as_table) {
        if let Some(s) = hook.get("on-activate").and_then(|i| i.as_str()) {
            r.shell_hook = s.to_string();
        }
    }
    if doc
        .get("profile")
        .and_then(Item::as_table)
        .is_some_and(|t| !t.is_empty())
    {
        r.warnings.push(
            "flox [profile.*] (per-shell interactive hooks) is not modeled — merged into [shell.hook]"
                .into(),
        );
    }

    if let Some(services) = doc.get("services").and_then(Item::as_table) {
        for (name, item) in services.iter() {
            let Some(inner) = item.as_table_like() else {
                continue;
            };
            let Some(command) = inner.get("command").and_then(|i| i.as_str()) else {
                r.warnings
                    .push(format!("services.{name}: no command — skipped"));
                continue;
            };
            let is_tty = inner
                .get("is-daemon")
                .and_then(|i| i.as_bool())
                .map(|d| !d)
                .unwrap_or(false);
            r.services.insert(
                name.to_string(),
                Service {
                    command: command.to_string(),
                    is_tty,
                },
            );
        }
    }

    if doc.get("build").is_some() {
        r.warnings
            .push("flox [build.*] is not supported — use `builds containerize` or add a derivation to flake.nix".into());
    }
    if doc.get("include").is_some() {
        r.warnings
            .push("flox [include] composition is not supported — merge sources manually".into());
    }

    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warns_on_profile_build_and_include() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("manifest.toml");
        std::fs::write(
            &p,
            r#"
[install]

[profile]
common = "echo hi"

[build.myapp]
command = "cargo build"

[include]
environments = ["other"]
"#,
        )
        .unwrap();
        let r = parse(&p).unwrap();
        assert!(r.warnings.iter().any(|w| w.contains("profile")));
        assert!(r.warnings.iter().any(|w| w.contains("build")));
        assert!(r.warnings.iter().any(|w| w.contains("include")));
    }

    #[test]
    fn warns_on_install_systems_restriction() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("manifest.toml");
        std::fs::write(
            &p,
            r#"
[install]
hello.pkg-path = "hello"
hello.systems = ["x86_64-linux"]
"#,
        )
        .unwrap();
        let r = parse(&p).unwrap();
        assert!(r.warnings.iter().any(|w| w.contains("systems")));
    }

    #[test]
    fn errors_on_invalid_toml() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("manifest.toml");
        std::fs::write(&p, "not = = valid [[").unwrap();
        assert!(parse(&p).is_err());
    }

    #[test]
    fn skips_non_table_install_entries() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("manifest.toml");
        std::fs::write(
            &p,
            r#"
[install]
bogus = "nope"
hello.pkg-path = "hello"
"#,
        )
        .unwrap();
        let r = parse(&p).unwrap();
        let names: Vec<&str> = r.packages.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"hello"));
        assert!(!names.contains(&"bogus"));
        assert!(r.warnings.iter().any(|w| w.contains("bogus")));
    }

    #[test]
    fn empty_install_table_yields_no_packages() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("manifest.toml");
        std::fs::write(&p, "[install]\n").unwrap();
        let r = parse(&p).unwrap();
        assert!(r.packages.is_empty());
    }

    #[test]
    fn parses_representative_flox_manifest() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("manifest.toml");
        std::fs::write(
            &p,
            r#"
[install]
hello.pkg-path = "hello"
nodejs.pkg-path = "nodejs_22"
nodejs.version = "^22"

[vars]
PORT = "3000"

[hook]
on-activate = "echo hi"

[services.pg]
command = "postgres -D ./.data"
is-daemon = true
"#,
        )
        .unwrap();
        let r = parse(&p).unwrap();
        assert_eq!(r.source, "flox");
        let names: Vec<&str> = r.packages.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"hello"));
        assert!(names.contains(&"nodejs_22"));
        assert_eq!(r.env_vars["PORT"], "3000");
        assert_eq!(r.shell_hook, "echo hi");
        assert_eq!(r.services["pg"].command, "postgres -D ./.data");
        assert!(!r.services["pg"].is_tty);
        assert!(r.warnings.iter().any(|w| w.contains("version constraint")));
    }
}
