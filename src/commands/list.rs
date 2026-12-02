use crate::manifest::require_manifest;
use anyhow::Result;

pub fn run() -> Result<()> {
    let (_, m) = require_manifest()?;
    if m.packages.is_empty() && m.services.is_empty() {
        println!("(no packages — try `builds add <name>`)");
        return Ok(());
    }
    println!("env:     {}", m.name);
    println!("nixpkgs: {}", m.nixpkgs);
    if !m.extra_inputs.is_empty() {
        println!("inputs:");
        for (k, v) in &m.extra_inputs {
            println!("  {k:<10} nixpkgs={}", v.nixpkgs);
        }
    }
    if !m.packages.is_empty() {
        println!();
        for (k, spec) in &m.packages {
            let input = spec.input.as_deref().unwrap_or("nixpkgs");
            println!("  {k:<24} {}  ({input})", spec.version);
        }
    }
    if !m.services.is_empty() {
        println!();
        println!("services:");
        for (k, s) in &m.services {
            println!("  {k:<24} {}", s.command);
        }
    }
    Ok(())
}
