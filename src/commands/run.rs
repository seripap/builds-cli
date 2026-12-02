use crate::manifest::require_manifest_with_flake;
use crate::nix;
use anyhow::Result;

pub fn run(args: Vec<String>) -> Result<()> {
    let (path, _) = require_manifest_with_flake()?;
    if args.is_empty() {
        anyhow::bail!("missing command — try `builds run -- <cmd>`");
    }
    let dir = path.parent().unwrap_or_else(|| std::path::Path::new("."));
    let status = nix::command()
        .args(["develop", &nix::local_flake_ref(dir), "--command"])
        .args(&args)
        .status()?;
    std::process::exit(status.code().unwrap_or(1));
}
