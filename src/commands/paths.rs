use crate::manifest::require_manifest_with_flake;
use crate::nix;
use anyhow::Result;

pub fn run() -> Result<()> {
    let (_, m) = require_manifest_with_flake()?;
    if m.packages.is_empty() {
        println!("(no packages in manifest)");
        return Ok(());
    }
    println!("env:     {}", m.name);
    println!("nixpkgs: {}", m.nixpkgs);
    println!();

    let mut missing = 0;
    for (attr, spec) in &m.packages {
        let rev = match &spec.input {
            None => m.nixpkgs.as_str(),
            Some(k) => m
                .extra_inputs
                .get(k)
                .map(|i| i.nixpkgs.as_str())
                .unwrap_or(m.nixpkgs.as_str()),
        };
        let flake_ref = format!("github:NixOS/nixpkgs/{rev}#{attr}");
        let out = nix::command()
            .args(["eval", "--raw", &format!("{flake_ref}.outPath")])
            .output()?;
        if !out.status.success() {
            println!("  {attr:<24} ✗ not resolvable");
            missing += 1;
            continue;
        }
        let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let present = std::path::Path::new(&path).exists();
        let marker = if present { "✓" } else { "·" };
        println!("  {attr:<24} {marker} {path}");
    }

    println!();
    println!("✓ = present in /nix/store   · = not built yet (will be fetched on `builds shell`)");
    if missing > 0 {
        anyhow::bail!("{missing} package(s) could not be resolved");
    }
    Ok(())
}
