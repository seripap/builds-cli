use crate::manifest::require_manifest;
use crate::resolver::{NixResolver, Resolver};
use anyhow::Result;

pub fn run(name: String) -> Result<()> {
    let (_, m) = require_manifest()?;
    let res = NixResolver.resolve(&m.nixpkgs, &name)?;
    println!("attr:        {}", res.attr);
    if let Some(v) = &res.version {
        println!("version:     {v}");
    }
    if let Some(d) = &res.description {
        println!("description: {d}");
    }
    println!("nixpkgs:     {}", m.nixpkgs);
    Ok(())
}
