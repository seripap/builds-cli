use crate::manifest::require_manifest_with_flake;
use crate::nix;
use anyhow::{Context, Result};

pub fn run() -> Result<()> {
    let (path, _) = require_manifest_with_flake()?;
    let dir = path.parent().unwrap_or_else(|| std::path::Path::new("."));
    println!("→ nix flake update");
    let status = nix::command()
        .args(["flake", "update", "--flake", &nix::local_flake_ref(dir)])
        .status()
        .context("running `nix flake update`")?;
    if !status.success() {
        anyhow::bail!("flake update failed");
    }
    println!("✓ flake.lock refreshed");
    Ok(())
}
