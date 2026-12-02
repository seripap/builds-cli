use super::{split_at_version, ImportResult};
use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Deserialize)]
struct DevboxFile {
    #[serde(default)]
    packages: PackagesField,
    #[serde(default)]
    env: BTreeMap<String, String>,
    #[serde(default)]
    shell: Shell,
    #[serde(default)]
    include: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(untagged)]
enum PackagesField {
    #[default]
    None,
    List(Vec<String>),
    Map(BTreeMap<String, serde_json::Value>),
}

#[derive(Deserialize, Default)]
struct Shell {
    #[serde(default)]
    init_hook: HookField,
    #[serde(default)]
    scripts: BTreeMap<String, serde_json::Value>,
}

#[derive(Deserialize, Default)]
#[serde(untagged)]
enum HookField {
    #[default]
    None,
    One(String),
    Many(Vec<String>),
}

pub fn parse(path: &Path) -> Result<ImportResult> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let dev: DevboxFile =
        serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;

    let mut r = ImportResult {
        source: "devbox",
        source_path: path.to_path_buf(),
        ..Default::default()
    };

    match dev.packages {
        PackagesField::None => {}
        PackagesField::List(items) => {
            for raw in items {
                let (name, version) = split_at_version(&raw);
                let attr = devbox_name_to_attr(name, version);
                if version.is_some() && attr == name {
                    r.warnings.push(format!(
                        "devbox `{raw}`: version suffix dropped — `{name}` resolves to whatever nixpkgs ships"
                    ));
                }
                r.packages.push((attr, None));
            }
        }
        PackagesField::Map(map) => {
            // devbox's newer "packages": { "nodejs": { "version": "22" } } form
            for (name, v) in map {
                let version = v
                    .get("version")
                    .and_then(|x| x.as_str())
                    .map(str::to_string);
                let attr = devbox_name_to_attr(&name, version.as_deref());
                r.packages.push((attr, None));
            }
        }
    }

    for (k, v) in dev.env {
        r.env_vars.insert(k, v);
    }

    let hook = match dev.shell.init_hook {
        HookField::None => String::new(),
        HookField::One(s) => s,
        HookField::Many(xs) => xs.join("\n"),
    };
    if !hook.is_empty() {
        r.shell_hook = hook;
    }
    if !dev.shell.scripts.is_empty() {
        r.warnings.push(format!(
            "devbox shell.scripts ({} entries) not imported — add them to your package.json/justfile",
            dev.shell.scripts.len()
        ));
    }
    if !dev.include.is_empty() {
        r.warnings
            .push("devbox `include` composition is not supported".into());
    }

    Ok(r)
}

/// Devbox uses nixpkgs attribute paths with an `@version` suffix. Translate the
/// common cases where the version maps cleanly to a different attribute name
/// (`nodejs@22` → `nodejs_22`, `python@3.11` → `python311`), and otherwise fall
/// back to the plain attribute.
fn devbox_name_to_attr(name: &str, version: Option<&str>) -> String {
    let v = version.unwrap_or("").trim_start_matches(['v', 'V']);
    let major = v.split('.').next().unwrap_or("");
    let minor = v.split('.').nth(1).unwrap_or("");
    match (name, major, minor) {
        ("nodejs" | "node", maj, _) if !maj.is_empty() => format!("nodejs_{maj}"),
        ("python" | "python3", maj, min) if !maj.is_empty() && !min.is_empty() => {
            format!("python{maj}{min}")
        }
        ("ruby", maj, min) if !maj.is_empty() && !min.is_empty() => {
            format!("ruby_{maj}_{min}")
        }
        ("php", maj, min) if !maj.is_empty() && !min.is_empty() => format!("php{maj}{min}"),
        ("java" | "jdk" | "openjdk", maj, _) if !maj.is_empty() => format!("openjdk{maj}"),
        // devbox attribute paths can include dots (`nodePackages.pnpm`); keep them intact.
        _ => name.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_list_packages_and_env() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("devbox.json");
        std::fs::write(
            &p,
            r#"{
                "packages": ["nodejs@22", "python@3.11", "ripgrep"],
                "env": {"PORT": "3000"},
                "shell": {"init_hook": "echo hi"}
            }"#,
        )
        .unwrap();
        let r = parse(&p).unwrap();
        let names: Vec<&str> = r.packages.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"nodejs_22"));
        assert!(names.contains(&"python311"));
        assert!(names.contains(&"ripgrep"));
        assert_eq!(r.env_vars["PORT"], "3000");
        assert_eq!(r.shell_hook, "echo hi");
    }

    #[test]
    fn parses_map_packages() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("devbox.json");
        std::fs::write(
            &p,
            r#"{
                "packages": {
                    "nodejs": {"version": "22"},
                    "ripgrep": {}
                }
            }"#,
        )
        .unwrap();
        let r = parse(&p).unwrap();
        let names: Vec<&str> = r.packages.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"nodejs_22"));
        assert!(names.contains(&"ripgrep"));
    }

    #[test]
    fn warns_on_scripts_and_include() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("devbox.json");
        std::fs::write(
            &p,
            r#"{
                "packages": [],
                "shell": {"scripts": {"start": "npm run dev", "test": "npm test"}},
                "include": ["github:other/repo"]
            }"#,
        )
        .unwrap();
        let r = parse(&p).unwrap();
        assert!(r
            .warnings
            .iter()
            .any(|w| w.contains("scripts") && w.contains("2 entries")));
        assert!(r.warnings.iter().any(|w| w.contains("include")));
    }

    #[test]
    fn errors_on_invalid_json() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("devbox.json");
        std::fs::write(&p, "{not valid json").unwrap();
        assert!(parse(&p).is_err());
    }

    #[test]
    fn empty_file_errors() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("devbox.json");
        std::fs::write(&p, "").unwrap();
        assert!(parse(&p).is_err());
    }

    #[test]
    fn missing_packages_field_ok() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("devbox.json");
        std::fs::write(&p, r#"{"env": {"X": "1"}}"#).unwrap();
        let r = parse(&p).unwrap();
        assert!(r.packages.is_empty());
        assert_eq!(r.env_vars["X"], "1");
    }

    #[test]
    fn version_suffix_dropped_warns() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("devbox.json");
        std::fs::write(&p, r#"{"packages": ["ripgrep@13"]}"#).unwrap();
        let r = parse(&p).unwrap();
        assert!(r
            .warnings
            .iter()
            .any(|w| w.contains("ripgrep") && w.contains("version")));
    }

    #[test]
    fn init_hook_can_be_array() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("devbox.json");
        std::fs::write(
            &p,
            r#"{"packages":[], "shell": {"init_hook": ["echo a", "echo b"]}}"#,
        )
        .unwrap();
        let r = parse(&p).unwrap();
        assert!(r.shell_hook.contains("echo a"));
        assert!(r.shell_hook.contains("echo b"));
    }
}
