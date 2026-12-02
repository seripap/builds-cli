use crate::flake;
use crate::manifest::{require_manifest, FLAKE_FILENAME};
use anyhow::Result;

pub fn run(packages: Vec<String>) -> Result<()> {
    let (manifest_path, mut m) = require_manifest()?;
    if packages.is_empty() {
        anyhow::bail!("specify at least one package");
    }

    let mut removed = Vec::new();
    for name in &packages {
        if m.remove_package(name) {
            println!("✓ removed {name}");
            removed.push(name.clone());
        } else {
            println!("· {name} not in manifest");
        }
    }

    if removed.is_empty() {
        return Ok(());
    }

    m.save(&manifest_path)?;
    let flake_path = manifest_path
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join(FLAKE_FILENAME);
    std::fs::write(&flake_path, flake::render(&m))?;
    println!("→ updated builds.toml, regenerated flake.nix");
    Ok(())
}
