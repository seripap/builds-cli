use crate::manifest::require_manifest_with_flake;
use crate::nix;
use anyhow::{Context, Result};
use std::path::PathBuf;

pub fn run(output: Option<PathBuf>, load: bool) -> Result<()> {
    let (mpath, m) = require_manifest_with_flake()?;
    if m.packages.is_empty() {
        anyhow::bail!("no packages in manifest — nothing to containerize");
    }
    let dir = mpath.parent().unwrap_or_else(|| std::path::Path::new("."));
    let name = &m.name;
    let out = output.unwrap_or_else(|| PathBuf::from(format!("{name}.tar.gz")));

    println!("→ building OCI image (name={name}:latest)");
    let target = format!("{}#container", nix::local_flake_ref(dir));
    let mut nix_cmd = nix::command();
    nix_cmd.args(["build", &target, "--print-out-paths", "--no-link"]);
    let built = nix_cmd.output().context("running nix build")?;
    if !built.status.success() {
        anyhow::bail!(
            "nix build failed: {}",
            String::from_utf8_lossy(&built.stderr).trim()
        );
    }
    let drv = String::from_utf8_lossy(&built.stdout).trim().to_string();
    if drv.is_empty() {
        anyhow::bail!("nix build produced no output path");
    }

    println!("→ streaming image to {}", out.display());
    let stream = std::process::Command::new(&drv)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .context("running streamLayeredImage output")?;
    let stdout = stream.stdout.context("no stdout")?;

    let gzip = std::process::Command::new("gzip")
        .arg("-c")
        .stdin(stdout)
        .stdout(std::fs::File::create(&out)?)
        .status()
        .context("piping through gzip")?;
    if !gzip.success() {
        anyhow::bail!("gzip failed");
    }
    println!("✓ wrote {}", out.display());

    if load {
        println!("→ docker load");
        let status = std::process::Command::new("docker")
            .args(["load", "-i"])
            .arg(&out)
            .status()
            .context("running docker load")?;
        if !status.success() {
            anyhow::bail!("docker load failed");
        }
    }
    Ok(())
}
