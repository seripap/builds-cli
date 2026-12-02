use super::{tool_name_to_nixpkgs, ImportResult};
use anyhow::{Context, Result};
use std::path::Path;
use toml_edit::{DocumentMut, Item};

pub fn parse(path: &Path) -> Result<ImportResult> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let doc: DocumentMut = text
        .parse()
        .with_context(|| format!("parsing {}", path.display()))?;

    let mut r = ImportResult {
        source: "mise",
        source_path: path.to_path_buf(),
        ..Default::default()
    };

    if let Some(tools) = doc.get("tools").and_then(Item::as_table) {
        for (name, item) in tools.iter() {
            let version = item
                .as_str()
                .map(str::to_string)
                .or_else(|| item.as_integer().map(|n| n.to_string()))
                .or_else(|| {
                    item.as_table_like()
                        .and_then(|t| t.get("version"))
                        .and_then(|v| v.as_str())
                        .map(str::to_string)
                });
            let attrs = tool_name_to_nixpkgs(name, version.as_deref());
            if attrs.is_empty() {
                r.warnings.push(format!(
                    "mise tool `{name}` has no known nixpkgs mapping — add it manually or use `builds search`"
                ));
                continue;
            }
            for a in attrs {
                r.packages.push((a, None));
            }
        }
    }

    if let Some(env) = doc.get("env").and_then(Item::as_table) {
        for (k, v) in env.iter() {
            if let Some(s) = v.as_str() {
                r.env_vars.insert(k.to_string(), s.to_string());
            }
        }
    }

    if doc.get("tasks").is_some() {
        r.warnings
            .push("mise [tasks] not imported — translate to your task runner".into());
    }

    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warns_on_tasks_section() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("mise.toml");
        std::fs::write(
            &p,
            r#"
[tools]
node = "22"

[tasks.build]
run = "cargo build"
"#,
        )
        .unwrap();
        let r = parse(&p).unwrap();
        assert!(r.warnings.iter().any(|w| w.contains("tasks")));
    }

    #[test]
    fn errors_on_invalid_toml() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("mise.toml");
        std::fs::write(&p, "[[ not valid").unwrap();
        assert!(parse(&p).is_err());
    }

    #[test]
    fn accepts_integer_version() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("mise.toml");
        std::fs::write(&p, "[tools]\nnode = 22\n").unwrap();
        let r = parse(&p).unwrap();
        let names: Vec<&str> = r.packages.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"nodejs_22"));
    }

    #[test]
    fn accepts_table_version() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("mise.toml");
        std::fs::write(
            &p,
            "[tools]\nnode = { version = \"22\", extras = [\"npm\"] }\n",
        )
        .unwrap();
        let r = parse(&p).unwrap();
        let names: Vec<&str> = r.packages.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"nodejs_22"));
    }

    #[test]
    fn parses_mise_toml() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("mise.toml");
        std::fs::write(
            &p,
            r#"
[tools]
node = "22"
python = "3.11"
# unknown tool, should warn:
pulumi = "latest"

[env]
PORT = "3000"
"#,
        )
        .unwrap();
        let r = parse(&p).unwrap();
        let names: Vec<&str> = r.packages.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"nodejs_22"));
        assert!(names.contains(&"python311"));
        assert_eq!(r.env_vars["PORT"], "3000");
        assert!(r.warnings.iter().any(|w| w.contains("pulumi")));
    }
}
