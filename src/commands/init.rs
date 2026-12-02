use crate::flake;
use crate::manifest::{Manifest, FLAKE_FILENAME, MANIFEST_FILENAME};
use crate::templates;
use anyhow::Result;
use std::path::PathBuf;

pub fn run(name: Option<String>, template: Option<String>, force: bool) -> Result<()> {
    let cwd = std::env::current_dir()?;
    let env_name = name.unwrap_or_else(|| {
        cwd.file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("env")
            .to_string()
    });

    let manifest_path: PathBuf = cwd.join(MANIFEST_FILENAME);
    let flake_path: PathBuf = cwd.join(FLAKE_FILENAME);

    if !force {
        if manifest_path.exists() {
            anyhow::bail!("builds.toml already exists (use --force to overwrite)");
        }
        if flake_path.exists() {
            anyhow::bail!("flake.nix already exists (use --force to overwrite)");
        }
    }

    let mut m = Manifest::new(&env_name);
    if let Some(tname) = &template {
        let t = templates::find(tname).ok_or_else(|| {
            anyhow::anyhow!(
                "unknown template `{tname}` (available: {})",
                templates::names().join(", ")
            )
        })?;
        for (pkg, ver) in t.packages {
            m.add_package(pkg, ver);
        }
        if !t.shell_hook.is_empty() {
            m.shell_hook = t.shell_hook.to_string();
        }
    }

    m.save(&manifest_path)?;
    std::fs::write(&flake_path, flake::render(&m))?;
    ensure_gitignore_entries(&cwd)?;

    println!("✓ created builds.toml");
    println!("✓ created flake.nix");
    if let Some(t) = template {
        println!("✓ applied template: {t}");
    }
    println!();
    println!("Next: `builds shell` to enter the dev environment.");
    Ok(())
}

fn ensure_gitignore_entries(cwd: &std::path::Path) -> Result<()> {
    let gitignore = cwd.join(".gitignore");
    let existing = std::fs::read_to_string(&gitignore).unwrap_or_default();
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
    std::fs::write(&gitignore, new)?;
    Ok(())
}
