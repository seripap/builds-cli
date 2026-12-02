use crate::manifest::require_manifest_with_flake;
use crate::nix;
use anyhow::Result;

pub fn run() -> Result<()> {
    let (path, _) = require_manifest_with_flake()?;
    let dir = path.parent().unwrap_or_else(|| std::path::Path::new("."));
    let status = nix::command()
        .args([
            "develop",
            &nix::local_flake_ref(dir),
            "--command",
            "process-compose",
            "down",
        ])
        .status()?;
    std::process::exit(status.code().unwrap_or(1));
}
