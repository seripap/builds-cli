use crate::manifest::require_manifest_with_flake;
use anyhow::Result;

pub fn run() -> Result<()> {
    require_manifest_with_flake()?;
    println!("✓ regenerated flake.nix");
    Ok(())
}
