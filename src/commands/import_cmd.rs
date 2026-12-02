use crate::flake;
use crate::importers::{self, ImportResult, Source};
use crate::manifest::{Manifest, FLAKE_FILENAME, MANIFEST_FILENAME};
use anyhow::{Context, Result};
use std::path::PathBuf;

pub fn run(from: Option<String>, path: Option<PathBuf>, force: bool) -> Result<()> {
    let cwd = std::env::current_dir()?;

    let manifest_path = cwd.join(MANIFEST_FILENAME);
    if manifest_path.exists() && !force {
        anyhow::bail!("builds.toml already exists here (use --force to overwrite)");
    }

    let (source, source_path) = resolve_source(from.as_deref(), path.as_deref(), &cwd)?;
    println!(
        "→ importing from {} ({})",
        source_name(source),
        source_path.display()
    );
    let r = importers::parse(source, &source_path)?;

    let env_name = cwd
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("env")
        .to_string();

    let m = build_manifest(&env_name, &r);
    m.save(&manifest_path)?;
    std::fs::write(cwd.join(FLAKE_FILENAME), flake::render(&m))?;
    ensure_gitignore(&cwd)?;

    print_summary(&r);
    Ok(())
}

fn resolve_source(
    from: Option<&str>,
    path: Option<&std::path::Path>,
    cwd: &std::path::Path,
) -> Result<(Source, PathBuf)> {
    if let Some(name) = from {
        let src: Source = name.parse()?;
        let p = match path {
            Some(p) => p.to_path_buf(),
            None => default_path_for(src, cwd),
        };
        if !p.exists() {
            anyhow::bail!("no {} at {}", source_name(src), p.display());
        }
        return Ok((src, p));
    }
    if let Some(p) = path {
        anyhow::bail!(
            "need --from <source> when passing a path explicitly: {}",
            p.display()
        );
    }
    importers::autodetect(cwd)
        .with_context(|| "no supported manifest found (looked for manifest.toml, devbox.json, .mise.toml, .tool-versions, .nvmrc)".to_string())
}

fn default_path_for(src: Source, cwd: &std::path::Path) -> PathBuf {
    let name = match src {
        Source::Flox => ".flox/env/manifest.toml",
        Source::Devbox => "devbox.json",
        Source::Mise => "mise.toml",
        Source::Asdf => ".tool-versions",
        Source::Nvmrc => ".nvmrc",
    };
    cwd.join(name)
}

fn source_name(s: Source) -> &'static str {
    match s {
        Source::Flox => "flox manifest",
        Source::Devbox => "devbox.json",
        Source::Mise => "mise.toml",
        Source::Asdf => ".tool-versions",
        Source::Nvmrc => ".nvmrc",
    }
}

fn build_manifest(env_name: &str, r: &ImportResult) -> Manifest {
    let mut m = Manifest::new(env_name);
    let mut seen = std::collections::HashSet::new();
    for (attr, _input) in &r.packages {
        if seen.insert(attr.clone()) {
            m.add_package(attr, "*");
        }
    }
    m.set_env_vars(&r.env_vars);
    m.set_services(&r.services);
    m.set_shell_hook(&r.shell_hook);
    m
}

fn ensure_gitignore(cwd: &std::path::Path) -> Result<()> {
    let gi = cwd.join(".gitignore");
    let existing = std::fs::read_to_string(&gi).unwrap_or_default();
    let needed = [".env.local", ".builds/"];
    let missing: Vec<&&str> = needed
        .iter()
        .filter(|e| !existing.lines().any(|l| l.trim() == **e))
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    let mut new = existing.clone();
    if !new.is_empty() && !new.ends_with('\n') {
        new.push('\n');
    }
    for e in &missing {
        new.push_str(e);
        new.push('\n');
    }
    std::fs::write(&gi, new)?;
    Ok(())
}

fn print_summary(r: &ImportResult) {
    println!();
    println!(
        "✓ wrote builds.toml ({} packages, {} env vars, {} services)",
        r.packages.len(),
        r.env_vars.len(),
        r.services.len()
    );
    println!("✓ wrote flake.nix");
    if !r.warnings.is_empty() {
        println!();
        println!("notes:");
        for w in &r.warnings {
            println!("  · {w}");
        }
    }
    println!();
    println!("Next: `builds shell`");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::importers::ImportResult;

    #[test]
    fn build_manifest_dedupes_packages() {
        let r = ImportResult {
            source: "x",
            source_path: PathBuf::new(),
            packages: vec![
                ("ripgrep".into(), None),
                ("fd".into(), None),
                ("ripgrep".into(), None),
            ],
            ..Default::default()
        };
        let m = build_manifest("x", &r);
        assert_eq!(m.packages.len(), 2);
    }

    #[test]
    fn build_manifest_merges_env_vars_and_services() {
        let mut r = ImportResult {
            source: "x",
            source_path: PathBuf::new(),
            ..Default::default()
        };
        r.env_vars.insert("PORT".into(), "3000".into());
        r.services.insert(
            "pg".into(),
            crate::manifest::Service {
                command: "postgres".into(),
                is_tty: false,
            },
        );
        r.shell_hook = "echo hi".into();
        let m = build_manifest("x", &r);
        assert_eq!(m.env_vars["PORT"], "3000");
        assert!(m.services.contains_key("pg"));
        assert_eq!(m.shell_hook, "echo hi");
    }
}
