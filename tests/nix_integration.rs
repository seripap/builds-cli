//! Validates that every flavor of generated `flake.nix` parses as valid Nix.
//!
//! These tests shell out to `nix-instantiate --parse`. On machines without nix
//! on PATH they're skipped (the whole suite becomes no-ops), so they don't block
//! hermetic CI runs. The `nix-integration` GitHub Actions job installs nix and
//! runs them for real.
//!
//! Run locally with:  cargo test --test nix_integration

use assert_cmd::Command;
use std::fs;
use std::path::Path;

fn nix_available() -> bool {
    std::process::Command::new("nix-instantiate")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn builds(dir: &Path) -> Command {
    let mut c = Command::cargo_bin("builds").unwrap();
    c.current_dir(dir);
    c
}

fn assert_flake_parses(dir: &Path) {
    let flake = dir.join("flake.nix");
    assert!(
        flake.exists(),
        "flake.nix should exist in {}",
        dir.display()
    );
    let out = std::process::Command::new("nix-instantiate")
        .arg("--parse")
        .arg(&flake)
        .output()
        .expect("running nix-instantiate");
    assert!(
        out.status.success(),
        "nix-instantiate --parse failed for {}:\n--- stderr ---\n{}\n--- flake.nix ---\n{}",
        flake.display(),
        String::from_utf8_lossy(&out.stderr),
        fs::read_to_string(&flake).unwrap_or_default()
    );
}

#[test]
fn empty_flake_parses() {
    if !nix_available() {
        eprintln!("skipping: nix-instantiate not on PATH");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    assert_flake_parses(dir.path());
}

#[test]
fn flake_with_packages_parses() {
    if !nix_available() {
        eprintln!("skipping: nix-instantiate not on PATH");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    builds(dir.path())
        .args(["add", "--no-verify", "ripgrep", "fd", "jq", "nodejs_22"])
        .assert()
        .success();
    assert_flake_parses(dir.path());
}

#[test]
fn flake_with_env_vars_parses() {
    if !nix_available() {
        eprintln!("skipping: nix-instantiate not on PATH");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    let mp = dir.path().join("builds.toml");
    let text = fs::read_to_string(&mp).unwrap();
    fs::write(
        &mp,
        format!("{text}\n[env.vars]\nPORT = \"3000\"\nDB_URL = \"postgres://x\"\n"),
    )
    .unwrap();
    builds(dir.path())
        .args(["add", "--no-verify", "ripgrep"])
        .assert()
        .success();
    assert_flake_parses(dir.path());
}

#[test]
fn flake_with_services_parses() {
    if !nix_available() {
        eprintln!("skipping: nix-instantiate not on PATH");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    let mp = dir.path().join("builds.toml");
    let text = fs::read_to_string(&mp).unwrap();
    fs::write(
        &mp,
        format!(
            "{text}\n[services.pg]\ncommand = \"postgres\"\n\n[services.redis]\ncommand = \"redis-server\"\n"
        ),
    )
    .unwrap();
    builds(dir.path())
        .args(["add", "--no-verify", "ripgrep"])
        .assert()
        .success();
    assert_flake_parses(dir.path());
}

#[test]
fn flake_with_multi_input_pinned_package_parses() {
    if !nix_available() {
        eprintln!("skipping: nix-instantiate not on PATH");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    let mp = dir.path().join("builds.toml");
    fs::write(
        &mp,
        r#"[env]
name = "multi"
nixpkgs = "nixos-unstable"

[inputs.stable]
nixpkgs = "nixos-24.05"

[packages]
nodejs_22 = "*"
python311 = { input = "stable" }
"#,
    )
    .unwrap();
    // Trigger regeneration by removing a nonexistent pkg.
    builds(dir.path()).args(["regen"]).assert().success();
    assert_flake_parses(dir.path());
}

#[test]
fn flake_with_shell_hook_parses() {
    if !nix_available() {
        eprintln!("skipping: nix-instantiate not on PATH");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let mp = dir.path().join("builds.toml");
    fs::write(
        &mp,
        r#"[env]
name = "hook-test"
nixpkgs = "nixos-unstable"

[packages]
nodejs_22 = "*"

[shell]
hook = """
echo entering
node --version
"""
"#,
    )
    .unwrap();
    builds(dir.path()).args(["regen"]).assert().success();
    assert_flake_parses(dir.path());
}

#[test]
fn flake_for_each_template_parses() {
    if !nix_available() {
        eprintln!("skipping: nix-instantiate not on PATH");
        return;
    }
    for tpl in ["node", "python", "rust", "go"] {
        let dir = tempfile::tempdir().unwrap();
        builds(dir.path())
            .args(["init", "--template", tpl])
            .assert()
            .success();
        assert_flake_parses(dir.path());
    }
}

#[test]
fn flake_with_everything_parses() {
    if !nix_available() {
        eprintln!("skipping: nix-instantiate not on PATH");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    let mp = dir.path().join("builds.toml");
    fs::write(
        &mp,
        r#"[env]
name = "everything"
nixpkgs = "nixos-unstable"

[env.vars]
PORT = "3000"
APP_ENV = "development"

[inputs.stable]
nixpkgs = "nixos-24.05"

[packages]
nodejs_22 = "*"
ripgrep = "*"
python311 = { input = "stable" }

[services.api]
command = "node server.js"

[shell]
hook = """
echo hi
"""
"#,
    )
    .unwrap();
    builds(dir.path()).args(["regen"]).assert().success();
    assert_flake_parses(dir.path());
}
