use crate::flake;
use crate::manifest::{require_manifest, FLAKE_FILENAME};
use crate::resolver::{NixResolver, Resolver};
use anyhow::Result;

pub fn run(packages: Vec<String>, no_verify: bool, input: Option<String>) -> Result<()> {
    let (manifest_path, mut m) = require_manifest()?;
    let resolver = NixResolver;
    run_with_resolver(
        &resolver,
        &manifest_path,
        &mut m,
        packages,
        no_verify,
        input,
    )
}

pub fn run_with_resolver(
    resolver: &dyn Resolver,
    manifest_path: &std::path::Path,
    m: &mut crate::manifest::Manifest,
    packages: Vec<String>,
    no_verify: bool,
    input: Option<String>,
) -> Result<()> {
    if packages.is_empty() {
        anyhow::bail!("specify at least one package");
    }

    if let Some(i) = &input {
        if i != crate::manifest::DEFAULT_INPUT && !m.extra_inputs.contains_key(i) {
            anyhow::bail!(
                "input `{i}` is not declared — add `[inputs.{i}] nixpkgs = \"<rev>\"` to builds.toml first"
            );
        }
    }

    let resolve_rev = match &input {
        None => m.nixpkgs.clone(),
        Some(i) if i == crate::manifest::DEFAULT_INPUT => m.nixpkgs.clone(),
        Some(i) => m.extra_inputs[i].nixpkgs.clone(),
    };

    let mut added = Vec::new();
    for name in &packages {
        if m.has_package(name) {
            println!("· {name} already present");
            continue;
        }
        if !no_verify {
            let res = resolver.resolve(&resolve_rev, name)?;
            let v = res.version.as_deref().unwrap_or("");
            let d = res.description.as_deref().unwrap_or("");
            let suffix = input.as_deref().unwrap_or("");
            let tag = if suffix.is_empty() {
                String::new()
            } else {
                format!("[{suffix}] ")
            };
            println!("✓ {tag}{name:<24} {v:<10} {d}");
        } else {
            println!("✓ {name:<24} (unverified)");
        }
        match &input {
            None => m.add_package(name, "*"),
            Some(i) if i == crate::manifest::DEFAULT_INPUT => m.add_package(name, "*"),
            Some(i) => m.add_package_from_input(name, i),
        }
        added.push(name.clone());
    }

    m.save(manifest_path)?;
    let flake_path = manifest_path
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join(FLAKE_FILENAME);
    std::fs::write(&flake_path, flake::render(m))?;

    if !added.is_empty() {
        println!("→ updated builds.toml, regenerated flake.nix");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::Manifest;
    use crate::resolver::test_support::FakeResolver;

    #[test]
    fn add_adds_and_regenerates_flake() {
        let dir = tempfile::tempdir().unwrap();
        let manifest = dir.path().join("builds.toml");
        let flake = dir.path().join("flake.nix");
        Manifest::new("x").save(&manifest).unwrap();

        let r = FakeResolver::new().with("ripgrep", "14.1.0", "fast grep");
        let mut m = Manifest::load(&manifest).unwrap();
        run_with_resolver(
            &r,
            &manifest,
            &mut m,
            vec!["ripgrep".to_string()],
            false,
            None,
        )
        .unwrap();

        let m = Manifest::load(&manifest).unwrap();
        assert!(m.has_package("ripgrep"));
        let flake_text = std::fs::read_to_string(&flake).unwrap();
        assert!(flake_text.contains("pkgs.ripgrep"));
    }

    #[test]
    fn add_errors_on_unknown_package_when_verified() {
        let dir = tempfile::tempdir().unwrap();
        let manifest = dir.path().join("builds.toml");
        Manifest::new("x").save(&manifest).unwrap();
        let r = FakeResolver::new();
        let mut m = Manifest::load(&manifest).unwrap();
        let res = run_with_resolver(&r, &manifest, &mut m, vec!["nope".to_string()], false, None);
        assert!(res.is_err());
    }

    #[test]
    fn add_no_verify_skips_resolution() {
        let dir = tempfile::tempdir().unwrap();
        let manifest = dir.path().join("builds.toml");
        Manifest::new("x").save(&manifest).unwrap();
        let r = FakeResolver::new();
        let mut m = Manifest::load(&manifest).unwrap();
        run_with_resolver(
            &r,
            &manifest,
            &mut m,
            vec!["anything".to_string()],
            true,
            None,
        )
        .unwrap();
        let m = Manifest::load(&manifest).unwrap();
        assert!(m.has_package("anything"));
    }

    #[test]
    fn add_is_idempotent() {
        let dir = tempfile::tempdir().unwrap();
        let manifest = dir.path().join("builds.toml");
        Manifest::new("x").save(&manifest).unwrap();
        let r = FakeResolver::new().with("ripgrep", "14.1.0", "fast grep");
        let mut m = Manifest::load(&manifest).unwrap();
        run_with_resolver(
            &r,
            &manifest,
            &mut m,
            vec!["ripgrep".to_string()],
            false,
            None,
        )
        .unwrap();
        let mut m = Manifest::load(&manifest).unwrap();
        run_with_resolver(
            &r,
            &manifest,
            &mut m,
            vec!["ripgrep".to_string()],
            false,
            None,
        )
        .unwrap();
        let m = Manifest::load(&manifest).unwrap();
        assert_eq!(m.packages.len(), 1);
    }

    #[test]
    fn add_with_undeclared_input_errors() {
        let dir = tempfile::tempdir().unwrap();
        let manifest = dir.path().join("builds.toml");
        Manifest::new("x").save(&manifest).unwrap();
        let r = FakeResolver::new();
        let mut m = Manifest::load(&manifest).unwrap();
        let res = run_with_resolver(
            &r,
            &manifest,
            &mut m,
            vec!["python311".to_string()],
            true,
            Some("stable".to_string()),
        );
        assert!(res.is_err());
    }

    #[test]
    fn add_with_declared_input_writes_inline_table() {
        let dir = tempfile::tempdir().unwrap();
        let manifest = dir.path().join("builds.toml");
        std::fs::write(
            &manifest,
            r#"
[env]
name = "x"
nixpkgs = "nixos-unstable"
[inputs.stable]
nixpkgs = "nixos-24.05"
[packages]
"#,
        )
        .unwrap();
        let r = FakeResolver::new().with("python311", "3.11", "python");
        let mut m = Manifest::load(&manifest).unwrap();
        run_with_resolver(
            &r,
            &manifest,
            &mut m,
            vec!["python311".to_string()],
            false,
            Some("stable".to_string()),
        )
        .unwrap();
        let m = Manifest::load(&manifest).unwrap();
        assert_eq!(m.package_input("python311"), Some("stable"));
        let flake = std::fs::read_to_string(manifest.parent().unwrap().join("flake.nix")).unwrap();
        assert!(flake.contains("stablePkgs.python311"));
    }
}
