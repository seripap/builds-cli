use crate::manifest::require_manifest;
use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::BTreeMap;

pub fn run() -> Result<()> {
    let (manifest_path, _m) = require_manifest()?;
    let dir = manifest_path.parent().unwrap();
    let lock_path = dir.join("flake.lock");
    if !lock_path.exists() {
        anyhow::bail!("no flake.lock yet — run `builds shell` or `builds update` first");
    }

    let current = std::fs::read_to_string(&lock_path)
        .with_context(|| format!("reading {}", lock_path.display()))?;
    let head = git_show_head(dir, "flake.lock")?;

    if head.is_none() {
        println!("flake.lock not yet committed to git; nothing to diff against.");
        return Ok(());
    }
    let head = head.unwrap();
    if head == current {
        println!("no changes since HEAD.");
        return Ok(());
    }

    let old: Lock = serde_json::from_str(&head).context("parsing HEAD flake.lock")?;
    let new: Lock = serde_json::from_str(&current).context("parsing current flake.lock")?;

    let mut printed = 0;
    for (name, new_node) in &new.nodes {
        let new_rev = new_node.locked.as_ref().and_then(|l| l.rev.clone());
        let old_rev = old
            .nodes
            .get(name)
            .and_then(|n| n.locked.as_ref())
            .and_then(|l| l.rev.clone());
        if new_rev != old_rev {
            printed += 1;
            println!(
                "{name}: {} → {}",
                short(old_rev.as_deref()),
                short(new_rev.as_deref())
            );
        }
    }
    for name in old.nodes.keys() {
        if !new.nodes.contains_key(name) {
            printed += 1;
            println!("{name}: removed");
        }
    }
    if printed == 0 {
        println!("no input revs changed (metadata-only differences).");
    }
    Ok(())
}

fn git_show_head(dir: &std::path::Path, relpath: &str) -> Result<Option<String>> {
    let out = std::process::Command::new("git")
        .current_dir(dir)
        .args(["show", &format!("HEAD:./{relpath}")])
        .output()?;
    if !out.status.success() {
        return Ok(None);
    }
    Ok(Some(String::from_utf8_lossy(&out.stdout).to_string()))
}

fn short(rev: Option<&str>) -> String {
    match rev {
        Some(s) => s.chars().take(8).collect(),
        None => "—".into(),
    }
}

#[derive(Deserialize)]
struct Lock {
    nodes: BTreeMap<String, Node>,
}

#[derive(Deserialize)]
struct Node {
    #[serde(default)]
    locked: Option<Locked>,
}

#[derive(Deserialize)]
struct Locked {
    rev: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_handles_none_and_long() {
        assert_eq!(short(None), "—");
        assert_eq!(short(Some("abcdef1234567890")), "abcdef12");
    }
}
