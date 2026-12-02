use crate::manifest::require_manifest_with_flake;
use crate::nix;
use anyhow::Result;

pub fn run(target: Option<String>) -> Result<()> {
    let (path, m) = require_manifest_with_flake()?;

    let input = match target {
        None => None,
        Some(name) => match m.package_input(&name) {
            Some(input) => Some(input.to_string()),
            None if m.has_package(&name) => Some(crate::manifest::DEFAULT_INPUT.to_string()),
            None => {
                anyhow::bail!(
                    "`{name}` is not in this environment — use `builds add {name}` first"
                );
            }
        },
    };

    let dir = path.parent().unwrap_or_else(|| std::path::Path::new("."));
    let mut cmd = nix::command();
    cmd.args(["flake", "update", "--flake", &nix::local_flake_ref(dir)]);
    if let Some(i) = &input {
        cmd.arg(i);
        println!("→ nix flake update {i}");
    } else {
        println!("→ nix flake update (all inputs)");
    }
    let status = cmd.status()?;
    if !status.success() {
        anyhow::bail!("flake update failed");
    }
    println!("✓ flake.lock refreshed");
    Ok(())
}
