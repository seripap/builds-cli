use crate::manifest::require_manifest;
use anyhow::{Context, Result};

pub fn run(binary: String) -> Result<()> {
    let (_, m) = require_manifest()?;

    if !has_nix_locate() {
        println!("`nix-locate` is not available. Install it in your user profile with:");
        println!("    nix profile install nixpkgs#nix-index");
        println!("    nix-index          # builds the index (one-time, a few minutes)");
        println!();
        println!("Then rerun `builds which {binary}`.");
        anyhow::bail!("nix-locate not found");
    }

    let out = std::process::Command::new("nix-locate")
        .args(["--top-level", "--whole-name", "--minimal", "--at-root"])
        .arg(format!("/bin/{binary}"))
        .output()
        .context("running nix-locate")?;
    if !out.status.success() {
        anyhow::bail!(
            "nix-locate failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut hits: Vec<String> = stdout
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    hits.sort();
    hits.dedup();
    if hits.is_empty() {
        println!("no package in nixpkgs provides `/bin/{binary}`");
        return Ok(());
    }
    println!("packages providing `/bin/{binary}`:");
    for h in &hits {
        let present = m.has_package(h);
        let marker = if present { "✓ (in this env)" } else { " " };
        println!("  {h:<32} {marker}");
    }
    Ok(())
}

fn has_nix_locate() -> bool {
    std::process::Command::new("nix-locate")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}
