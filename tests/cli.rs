use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;

fn builds(dir: &std::path::Path) -> Command {
    let mut c = Command::cargo_bin("builds").unwrap();
    c.current_dir(dir);
    c
}

#[test]
fn init_creates_manifest_and_flake() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path())
        .arg("init")
        .assert()
        .success()
        .stdout(predicate::str::contains("created builds.toml"))
        .stdout(predicate::str::contains("created flake.nix"));
    assert!(dir.path().join("builds.toml").exists());
    assert!(dir.path().join("flake.nix").exists());
}

#[test]
fn init_refuses_overwrite() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    builds(dir.path())
        .arg("init")
        .assert()
        .failure()
        .stderr(predicate::str::contains("already exists"));
}

#[test]
fn init_force_overwrites() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    builds(dir.path())
        .args(["init", "--force"])
        .assert()
        .success();
}

#[test]
fn init_with_template_node_adds_packages() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path())
        .args(["init", "--template", "node"])
        .assert()
        .success()
        .stdout(predicate::str::contains("applied template: node"));
    let manifest = fs::read_to_string(dir.path().join("builds.toml")).unwrap();
    assert!(manifest.contains("nodejs_22"));
    assert!(manifest.contains("pnpm"));
    let flake = fs::read_to_string(dir.path().join("flake.nix")).unwrap();
    assert!(flake.contains("pkgs.nodejs_22"));
}

#[test]
fn init_unknown_template_errors() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path())
        .args(["init", "--template", "whatever"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("unknown template"));
}

#[test]
fn add_no_verify_appends_and_regenerates() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    builds(dir.path())
        .args(["add", "--no-verify", "ripgrep", "fd"])
        .assert()
        .success();
    let manifest = fs::read_to_string(dir.path().join("builds.toml")).unwrap();
    assert!(manifest.contains("ripgrep"));
    assert!(manifest.contains("fd"));
    let flake = fs::read_to_string(dir.path().join("flake.nix")).unwrap();
    assert!(flake.contains("pkgs.ripgrep"));
    assert!(flake.contains("pkgs.fd"));
}

#[test]
fn add_without_manifest_errors() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path())
        .args(["add", "--no-verify", "ripgrep"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("no builds.toml"));
}

#[test]
fn rm_removes_and_regenerates() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    builds(dir.path())
        .args(["add", "--no-verify", "ripgrep", "fd"])
        .assert()
        .success();
    builds(dir.path())
        .args(["rm", "ripgrep"])
        .assert()
        .success()
        .stdout(predicate::str::contains("removed ripgrep"));
    let manifest = fs::read_to_string(dir.path().join("builds.toml")).unwrap();
    assert!(!manifest.contains("ripgrep"));
    assert!(manifest.contains("fd"));
}

#[test]
fn rm_unknown_package_is_soft_fail() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    builds(dir.path())
        .args(["rm", "not-there"])
        .assert()
        .success()
        .stdout(predicate::str::contains("not in manifest"));
}

#[test]
fn list_shows_packages() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    builds(dir.path())
        .args(["add", "--no-verify", "ripgrep"])
        .assert()
        .success();
    builds(dir.path())
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains("ripgrep"));
}

#[test]
fn list_alias_ls() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    builds(dir.path()).arg("ls").assert().success();
}

#[test]
fn list_empty_message() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    builds(dir.path())
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains("no packages"));
}

#[test]
fn envrc_prints_use_flake() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    builds(dir.path())
        .arg("envrc")
        .assert()
        .success()
        .stdout(predicate::str::contains("use flake"));
}

#[test]
fn envrc_write_creates_file() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    builds(dir.path())
        .args(["envrc", "--write"])
        .assert()
        .success();
    let envrc = fs::read_to_string(dir.path().join(".envrc")).unwrap();
    assert!(envrc.contains("use flake"));
    builds(dir.path())
        .args(["envrc", "--write"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("already exists"));
}

#[test]
fn help_lists_all_commands() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path())
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("init"))
        .stdout(predicate::str::contains("add"))
        .stdout(predicate::str::contains("rm"))
        .stdout(predicate::str::contains("list"))
        .stdout(predicate::str::contains("search"))
        .stdout(predicate::str::contains("info"))
        .stdout(predicate::str::contains("update"))
        .stdout(predicate::str::contains("shell"))
        .stdout(predicate::str::contains("run"))
        .stdout(predicate::str::contains("envrc"))
        .stdout(predicate::str::contains("up"))
        .stdout(predicate::str::contains("down"))
        .stdout(predicate::str::contains("containerize"))
        .stdout(predicate::str::contains("which"))
        .stdout(predicate::str::contains("upgrade"))
        .stdout(predicate::str::contains("diff"))
        .stdout(predicate::str::contains("completions"))
        .stdout(predicate::str::contains("import"));
}

#[test]
fn init_adds_gitignore_entries() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    let gi = fs::read_to_string(dir.path().join(".gitignore")).unwrap();
    assert!(gi.contains(".env.local"));
    assert!(gi.contains(".builds/"));
}

#[test]
fn init_preserves_existing_gitignore() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(".gitignore"), "target/\n").unwrap();
    builds(dir.path()).arg("init").assert().success();
    let gi = fs::read_to_string(dir.path().join(".gitignore")).unwrap();
    assert!(gi.contains("target/"));
    assert!(gi.contains(".env.local"));
}

#[test]
fn list_shows_services() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    let mp = dir.path().join("builds.toml");
    let text = fs::read_to_string(&mp).unwrap();
    fs::write(
        &mp,
        format!("{text}\n[services.postgres]\ncommand = \"postgres -D ./.data\"\n"),
    )
    .unwrap();
    builds(dir.path())
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains("services:"))
        .stdout(predicate::str::contains("postgres"));
}

#[test]
fn flake_adds_process_compose_when_services_present() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    let mp = dir.path().join("builds.toml");
    let text = fs::read_to_string(&mp).unwrap();
    fs::write(
        &mp,
        format!("{text}\n[services.pg]\ncommand = \"postgres\"\n"),
    )
    .unwrap();
    // Trigger regeneration by adding a dummy pkg
    builds(dir.path())
        .args(["add", "--no-verify", "ripgrep"])
        .assert()
        .success();
    let flake = fs::read_to_string(dir.path().join("flake.nix")).unwrap();
    assert!(flake.contains("pkgs.process-compose"));
}

#[test]
fn env_vars_appear_in_flake_shell_hook() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    let mp = dir.path().join("builds.toml");
    let text = fs::read_to_string(&mp).unwrap();
    fs::write(&mp, format!("{text}\n[env.vars]\nPORT = \"3000\"\n")).unwrap();
    builds(dir.path())
        .args(["add", "--no-verify", "ripgrep"])
        .assert()
        .success();
    let flake = fs::read_to_string(dir.path().join("flake.nix")).unwrap();
    assert!(flake.contains("export PORT=\"3000\""));
}

#[test]
fn completions_prints_zsh_script() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path())
        .args(["completions", "zsh"])
        .assert()
        .success()
        .stdout(predicate::str::contains("_builds"));
}

#[test]
fn completions_prints_bash_script() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path())
        .args(["completions", "bash"])
        .assert()
        .success()
        .stdout(predicate::str::contains("builds"));
}

#[test]
fn up_without_services_errors() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    builds(dir.path())
        .arg("up")
        .assert()
        .failure()
        .stderr(predicate::str::contains("no services"));
}

#[test]
fn diff_without_lock_errors() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    builds(dir.path())
        .arg("diff")
        .assert()
        .failure()
        .stderr(predicate::str::contains("no flake.lock"));
}

#[test]
fn containerize_without_packages_errors() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    builds(dir.path())
        .arg("containerize")
        .assert()
        .failure()
        .stderr(predicate::str::contains("no packages"));
}

#[test]
fn upgrade_unknown_package_errors() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    builds(dir.path())
        .args(["upgrade", "nothere"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("not in this environment"));
}

#[test]
fn import_flox_manifest() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("manifest.toml"),
        r#"
[install]
hello.pkg-path = "hello"
nodejs.pkg-path = "nodejs_22"

[vars]
PORT = "3000"
"#,
    )
    .unwrap();
    builds(dir.path())
        .arg("import")
        .assert()
        .success()
        .stdout(predicate::str::contains("flox manifest"));
    let m = fs::read_to_string(dir.path().join("builds.toml")).unwrap();
    assert!(m.contains("nodejs_22"));
    assert!(m.contains("hello"));
    assert!(m.contains("PORT"));
}

#[test]
fn import_devbox_translates_name_and_version() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("devbox.json"),
        r#"{"packages": ["nodejs@22", "ripgrep"]}"#,
    )
    .unwrap();
    builds(dir.path()).arg("import").assert().success();
    let m = fs::read_to_string(dir.path().join("builds.toml")).unwrap();
    assert!(m.contains("nodejs_22"));
    assert!(m.contains("ripgrep"));
}

#[test]
fn import_tool_versions_handles_unknowns() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join(".tool-versions"),
        "nodejs 22\npulumi 3.100.0\n",
    )
    .unwrap();
    builds(dir.path())
        .arg("import")
        .assert()
        .success()
        .stdout(predicate::str::contains("pulumi"));
    let m = fs::read_to_string(dir.path().join("builds.toml")).unwrap();
    assert!(m.contains("nodejs_22"));
    assert!(!m.contains("pulumi"));
}

#[test]
fn import_nvmrc() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(".nvmrc"), "20\n").unwrap();
    builds(dir.path()).arg("import").assert().success();
    let m = fs::read_to_string(dir.path().join("builds.toml")).unwrap();
    assert!(m.contains("nodejs_20"));
}

#[test]
fn import_refuses_when_builds_toml_exists() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    fs::write(dir.path().join(".nvmrc"), "20").unwrap();
    builds(dir.path())
        .arg("import")
        .assert()
        .failure()
        .stderr(predicate::str::contains("already exists"));
}

#[test]
fn import_errors_when_no_source() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path())
        .arg("import")
        .assert()
        .failure()
        .stderr(predicate::str::contains("no supported manifest"));
}

#[test]
fn regen_is_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    builds(dir.path())
        .args(["add", "--no-verify", "ripgrep", "fd"])
        .assert()
        .success();
    let flake_path = dir.path().join("flake.nix");
    let before = fs::read_to_string(&flake_path).unwrap();
    builds(dir.path()).arg("regen").assert().success();
    let after = fs::read_to_string(&flake_path).unwrap();
    assert_eq!(before, after);
    builds(dir.path()).arg("regen").assert().success();
    let after2 = fs::read_to_string(&flake_path).unwrap();
    assert_eq!(after, after2);
}

#[test]
fn rm_last_package_leaves_valid_manifest() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    builds(dir.path())
        .args(["add", "--no-verify", "ripgrep"])
        .assert()
        .success();
    builds(dir.path())
        .args(["rm", "ripgrep"])
        .assert()
        .success();
    let m = fs::read_to_string(dir.path().join("builds.toml")).unwrap();
    assert!(m.contains("[packages]"));
    assert!(!m.contains("ripgrep"));
    let f = fs::read_to_string(dir.path().join("flake.nix")).unwrap();
    assert!(f.contains("# (empty"));
    // Subsequent list still works
    builds(dir.path())
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains("no packages"));
}

#[test]
fn add_is_idempotent_across_runs() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    builds(dir.path())
        .args(["add", "--no-verify", "ripgrep"])
        .assert()
        .success();
    builds(dir.path())
        .args(["add", "--no-verify", "ripgrep"])
        .assert()
        .success();
    let m = fs::read_to_string(dir.path().join("builds.toml")).unwrap();
    assert_eq!(m.matches("ripgrep").count(), 1);
}

#[test]
fn bash_completions_are_syntactically_valid() {
    // Skip if bash isn't on PATH (unlikely on macOS/Linux CI).
    if std::process::Command::new("bash")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let out = builds(dir.path())
        .args(["completions", "bash"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let script_path = dir.path().join("comp.bash");
    fs::write(&script_path, &out).unwrap();
    let status = std::process::Command::new("bash")
        .args(["-n", script_path.to_str().unwrap()])
        .status()
        .unwrap();
    assert!(status.success(), "bash -n rejected the generated script");
}

#[test]
fn zsh_completions_are_syntactically_valid() {
    if std::process::Command::new("zsh")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let out = builds(dir.path())
        .args(["completions", "zsh"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let script_path = dir.path().join("_builds");
    fs::write(&script_path, &out).unwrap();
    let status = std::process::Command::new("zsh")
        .args(["-n", script_path.to_str().unwrap()])
        .status()
        .unwrap();
    assert!(status.success(), "zsh -n rejected the generated script");
}

#[test]
fn list_on_broken_manifest_errors() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("builds.toml"), "this = = not valid [[").unwrap();
    builds(dir.path()).arg("list").assert().failure();
}

#[test]
fn add_then_regen_matches_disk_flake() {
    // Catches drift between on-disk flake and what `render` would produce.
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path()).arg("init").assert().success();
    builds(dir.path())
        .args(["add", "--no-verify", "ripgrep"])
        .assert()
        .success();
    let a = fs::read_to_string(dir.path().join("flake.nix")).unwrap();
    builds(dir.path()).arg("regen").assert().success();
    let b = fs::read_to_string(dir.path().join("flake.nix")).unwrap();
    assert_eq!(a, b);
}

#[test]
fn import_mise_toml() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join(".mise.toml"),
        "[tools]\nnode = \"22\"\npython = \"3.11\"\n",
    )
    .unwrap();
    builds(dir.path()).arg("import").assert().success();
    let m = fs::read_to_string(dir.path().join("builds.toml")).unwrap();
    assert!(m.contains("nodejs_22"));
    assert!(m.contains("python311"));
}

#[test]
fn import_with_explicit_source_requires_path() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path())
        .args(["import", "--from", "unknown-source"])
        .assert()
        .failure();
}

#[test]
fn full_lifecycle() {
    let dir = tempfile::tempdir().unwrap();
    builds(dir.path())
        .args(["init", "--name", "lifecycle"])
        .assert()
        .success();
    builds(dir.path())
        .args(["add", "--no-verify", "ripgrep", "fd", "jq"])
        .assert()
        .success();
    builds(dir.path()).args(["rm", "fd"]).assert().success();
    let flake = fs::read_to_string(dir.path().join("flake.nix")).unwrap();
    assert!(flake.contains("pkgs.ripgrep"));
    assert!(flake.contains("pkgs.jq"));
    assert!(!flake.contains("pkgs.fd"));

    let manifest = fs::read_to_string(dir.path().join("builds.toml")).unwrap();
    assert!(manifest.contains("# builds.toml — managed by `builds`"));
    assert!(manifest.contains(r#"name = "lifecycle""#));
}
