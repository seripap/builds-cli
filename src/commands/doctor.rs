use crate::{bootstrap, nix};
use anyhow::{Context, Result};
use std::process::Command;

pub fn run(fix: bool) -> Result<()> {
    let mut ok = true;

    print!("nix:          ");
    match nix_version() {
        Some(v) => {
            let installed = parse_version(&v);
            match (installed, latest_nix_version()) {
                (Some(cur), Some(latest)) if version_lt(&cur, &latest) => {
                    let latest_str: Vec<String> = latest.iter().map(|n| n.to_string()).collect();
                    println!(
                        "↑ {v}  (latest upstream: {}; see https://nixos.org/download)",
                        latest_str.join(".")
                    );
                }
                _ => println!("✓ {v}"),
            }
        }
        None => {
            println!("✗ not on PATH");
            ok = false;
            println!();
            bootstrap::offer_nix_install(fix)?;
            if let Some(v) = nix_version() {
                println!("              ✓ nix installed: {v}");
                ok = true;
            }
        }
    }

    print!("curl:         ");
    if has_cmd("curl") {
        println!("✓");
    } else {
        println!("✗ (needed for `--fix` to download CA bundle)");
    }

    print!("CA bundle:    ");
    match nix::resolved_cert_file() {
        Some(p) => println!("✓ {}", p.display()),
        None => {
            println!("✗ none found");
            ok = false;
            if fix {
                download_bundle()?;
                ok = true;
            } else if has_cmd("curl") {
                println!("              run `builds doctor --fix` to download Mozilla's bundle");
            }
        }
    }

    print!("nixpkgs:      ");
    match reach_nixpkgs() {
        Ok(()) => println!("✓ can reach nixpkgs"),
        Err(e) => {
            println!("✗ {}", e.to_string().lines().next().unwrap_or(""));
            ok = false;
        }
    }

    println!();
    if ok {
        println!("All checks passed.");
        Ok(())
    } else {
        anyhow::bail!("one or more checks failed");
    }
}

fn nix_version() -> Option<String> {
    let out = Command::new("nix").arg("--version").output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn parse_version(s: &str) -> Option<Vec<u64>> {
    // Pull the first "X.Y[.Z[.W]]" run of digits+dots from the string.
    let mut digits = String::new();
    let mut started = false;
    for c in s.chars() {
        if c.is_ascii_digit() || c == '.' {
            digits.push(c);
            started = true;
        } else if started {
            break;
        }
    }
    let parts: Vec<u64> = digits.split('.').filter_map(|p| p.parse().ok()).collect();
    if parts.is_empty() {
        None
    } else {
        Some(parts)
    }
}

fn version_lt(a: &[u64], b: &[u64]) -> bool {
    let n = a.len().max(b.len());
    for i in 0..n {
        let ai = a.get(i).copied().unwrap_or(0);
        let bi = b.get(i).copied().unwrap_or(0);
        if ai != bi {
            return ai < bi;
        }
    }
    false
}

fn latest_nix_version() -> Option<Vec<u64>> {
    // NixOS/nix publishes git tags but doesn't cut GitHub Releases, so
    // /releases/latest returns 404. Use the tags endpoint, which is
    // newest-first by default.
    let out = Command::new("curl")
        .args([
            "-fsSL",
            "-H",
            "Accept: application/vnd.github+json",
            "https://api.github.com/repos/NixOS/nix/tags?per_page=20",
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let body = String::from_utf8_lossy(&out.stdout);
    // Each entry has `"name": "X.Y.Z"`. Pick the highest numeric version
    // among the first page (handles the rare case a prerelease sneaks in).
    body.split("\"name\"")
        .skip(1)
        .filter_map(|chunk| chunk.split('"').nth(1).map(str::to_string))
        .filter_map(|tag| parse_version(tag.trim_start_matches('v')))
        .max_by(|a, b| version_cmp(a, b))
}

fn version_cmp(a: &[u64], b: &[u64]) -> std::cmp::Ordering {
    let n = a.len().max(b.len());
    for i in 0..n {
        let ai = a.get(i).copied().unwrap_or(0);
        let bi = b.get(i).copied().unwrap_or(0);
        match ai.cmp(&bi) {
            std::cmp::Ordering::Equal => continue,
            other => return other,
        }
    }
    std::cmp::Ordering::Equal
}

fn has_cmd(name: &str) -> bool {
    Command::new(name)
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn reach_nixpkgs() -> Result<()> {
    let out = nix::command()
        .args([
            "flake",
            "metadata",
            "--json",
            "github:NixOS/nixpkgs/nixos-unstable",
        ])
        .output()
        .context("running nix flake metadata")?;
    if !out.status.success() {
        anyhow::bail!("{}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(())
}

fn download_bundle() -> Result<()> {
    let dest = nix::user_bundle_path().context("no user data dir on this platform")?;
    std::fs::create_dir_all(dest.parent().unwrap())?;
    println!("              → downloading {}", nix::MOZILLA_BUNDLE_URL);
    let status = Command::new("curl")
        .args(["-fsSL", "--output"])
        .arg(&dest)
        .arg(nix::MOZILLA_BUNDLE_URL)
        .status()
        .context("running curl")?;
    if !status.success() {
        anyhow::bail!("curl failed");
    }
    println!("              ✓ wrote {}", dest.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_versions_from_messy_strings() {
        assert_eq!(parse_version("nix (Nix) 2.28.3"), Some(vec![2, 28, 3]));
        assert_eq!(parse_version("2.35.4"), Some(vec![2, 35, 4]));
        assert_eq!(parse_version("v1.2"), Some(vec![1, 2]));
        assert_eq!(parse_version("no numbers"), None);
    }

    #[test]
    fn version_lt_compares_segments_numerically() {
        assert!(version_lt(&[2, 28, 3], &[2, 35, 4]));
        assert!(version_lt(&[2, 9], &[2, 10]));
        assert!(!version_lt(&[3, 0], &[2, 99]));
        assert!(!version_lt(&[2, 28, 3], &[2, 28, 3]));
    }

    #[test]
    fn version_cmp_handles_shorter_sides() {
        use std::cmp::Ordering::*;
        assert_eq!(version_cmp(&[2, 35, 0], &[2, 35]), Equal);
        assert_eq!(version_cmp(&[2, 35, 1], &[2, 35]), Greater);
        assert_eq!(version_cmp(&[2, 34], &[2, 35]), Less);
    }
}
