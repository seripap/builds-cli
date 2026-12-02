use super::{tool_name_to_nixpkgs, ImportResult};
use anyhow::{Context, Result};
use std::path::Path;

pub fn parse(path: &Path) -> Result<ImportResult> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let mut r = ImportResult {
        source: "nvmrc",
        source_path: path.to_path_buf(),
        ..Default::default()
    };
    let version = text.trim();
    if version.is_empty() {
        r.warnings
            .push(".nvmrc is empty — nothing to import".into());
        return Ok(r);
    }
    let attrs = tool_name_to_nixpkgs("node", Some(version));
    for a in attrs {
        r.packages.push((a, None));
    }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nvmrc_with_major_version() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join(".nvmrc");
        std::fs::write(&p, "22\n").unwrap();
        let r = parse(&p).unwrap();
        assert_eq!(r.packages, vec![("nodejs_22".to_string(), None)]);
    }

    #[test]
    fn empty_nvmrc_warns() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join(".nvmrc");
        std::fs::write(&p, "   \n").unwrap();
        let r = parse(&p).unwrap();
        assert!(r.packages.is_empty());
        assert!(r.warnings.iter().any(|w| w.contains("empty")));
    }

    #[test]
    fn missing_file_errors() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join(".nvmrc-missing");
        assert!(parse(&p).is_err());
    }

    #[test]
    fn parses_nvmrc_with_v_prefix() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join(".nvmrc");
        std::fs::write(&p, "v20.11.1").unwrap();
        let r = parse(&p).unwrap();
        assert_eq!(r.packages, vec![("nodejs_20".to_string(), None)]);
    }
}
