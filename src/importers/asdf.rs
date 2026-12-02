use super::{tool_name_to_nixpkgs, ImportResult};
use anyhow::{Context, Result};
use std::path::Path;

pub fn parse(path: &Path) -> Result<ImportResult> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let mut r = ImportResult {
        source: "asdf",
        source_path: path.to_path_buf(),
        ..Default::default()
    };
    for (lineno, line) in text.lines().enumerate() {
        let trimmed = line.split('#').next().unwrap_or("").trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split_ascii_whitespace();
        let name = parts.next().unwrap_or("");
        let version = parts.next();
        if name.is_empty() {
            continue;
        }
        let attrs = tool_name_to_nixpkgs(name, version);
        if attrs.is_empty() {
            r.warnings.push(format!(
                ".tool-versions line {}: `{name}` has no known nixpkgs mapping",
                lineno + 1
            ));
            continue;
        }
        for a in attrs {
            r.packages.push((a, None));
        }
    }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_tool_emits_warning() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join(".tool-versions");
        std::fs::write(&p, "pulumi 3.100.0\n").unwrap();
        let r = parse(&p).unwrap();
        assert!(r.packages.is_empty());
        assert!(r.warnings.iter().any(|w| w.contains("pulumi")));
    }

    #[test]
    fn comments_and_blank_lines_ok() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join(".tool-versions");
        std::fs::write(&p, "\n# comment\n   \nnodejs 20\n").unwrap();
        let r = parse(&p).unwrap();
        assert_eq!(r.packages.len(), 1);
        assert_eq!(r.packages[0].0, "nodejs_20");
    }

    #[test]
    fn missing_file_errors() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join(".tool-versions-missing");
        assert!(parse(&p).is_err());
    }

    #[test]
    fn parses_tool_versions_file() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join(".tool-versions");
        std::fs::write(
            &p,
            "# comment\nnodejs 22.9.0\npython 3.11.5\n\nrust 1.80.0\n",
        )
        .unwrap();
        let r = parse(&p).unwrap();
        let names: Vec<&str> = r.packages.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"nodejs_22"));
        assert!(names.contains(&"python311"));
        assert!(names.contains(&"rustc"));
        assert!(names.contains(&"cargo"));
    }
}
