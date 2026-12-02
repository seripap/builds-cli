use crate::manifest::require_manifest;
use anyhow::Result;
use std::path::PathBuf;

const ENVRC: &str = "if ! has nix_direnv_version || ! nix_direnv_version 3.0.0; then\n  source_url \"https://raw.githubusercontent.com/nix-community/nix-direnv/3.0.0/direnvrc\" \"sha256-21TMnI2xWX7HkSTjFFri2UaohXVj854mgvWapWrxRXk=\"\nfi\nuse flake\n";

pub fn run(write: bool) -> Result<()> {
    require_manifest()?;
    if write {
        let path = PathBuf::from(".envrc");
        if path.exists() {
            anyhow::bail!(".envrc already exists — remove it first");
        }
        std::fs::write(&path, ENVRC)?;
        println!("✓ wrote .envrc");
        println!();
        println!("Next: `direnv allow` to activate the environment on cd.");
    } else {
        print!("{ENVRC}");
    }
    Ok(())
}
