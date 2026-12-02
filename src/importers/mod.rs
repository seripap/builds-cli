pub mod asdf;
pub mod devbox;
pub mod flox;
pub mod mise;
pub mod nvmrc;

use crate::manifest::Service;
use anyhow::Result;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
pub struct ImportResult {
    #[allow(dead_code)]
    pub source: &'static str,
    #[allow(dead_code)]
    pub source_path: PathBuf,
    /// (attr, optional input name)
    pub packages: Vec<(String, Option<String>)>,
    pub env_vars: BTreeMap<String, String>,
    pub services: BTreeMap<String, Service>,
    pub shell_hook: String,
    pub warnings: Vec<String>,
}

/// Explicit source selector for `builds import --from <name>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Flox,
    Devbox,
    Mise,
    Asdf,
    Nvmrc,
}

impl std::str::FromStr for Source {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self> {
        match s.to_ascii_lowercase().as_str() {
            "flox" => Ok(Self::Flox),
            "devbox" => Ok(Self::Devbox),
            "mise" | "rtx" => Ok(Self::Mise),
            "asdf" => Ok(Self::Asdf),
            "nvmrc" | "nvm" => Ok(Self::Nvmrc),
            other => anyhow::bail!(
                "unknown source `{other}` (expected: flox, devbox, mise, asdf, nvmrc)"
            ),
        }
    }
}

pub fn parse(source: Source, path: &Path) -> Result<ImportResult> {
    match source {
        Source::Flox => flox::parse(path),
        Source::Devbox => devbox::parse(path),
        Source::Mise => mise::parse(path),
        Source::Asdf => asdf::parse(path),
        Source::Nvmrc => nvmrc::parse(path),
    }
}

/// Try each known source and return the first one that finds a readable file.
pub fn autodetect(dir: &Path) -> Option<(Source, PathBuf)> {
    let candidates: &[(Source, &[&str])] = &[
        (Source::Flox, &[".flox/env/manifest.toml", "manifest.toml"]),
        (Source::Devbox, &["devbox.json"]),
        (Source::Mise, &[".mise.toml", "mise.toml"]),
        (Source::Asdf, &[".tool-versions"]),
        (Source::Nvmrc, &[".nvmrc"]),
    ];
    for (src, names) in candidates {
        for name in *names {
            let p = dir.join(name);
            if p.exists() {
                return Some((*src, p));
            }
        }
    }
    None
}

/// Translate a tool-manager package name (`node`, `python`, …) plus optional
/// semver-ish version string into the nixpkgs attribute(s) that cover it.
/// Returns an empty vec if the tool is unknown.
pub fn tool_name_to_nixpkgs(tool: &str, version: Option<&str>) -> Vec<String> {
    let v = version.unwrap_or("");
    let trimmed = v.trim_start_matches(['v', 'V']);
    let major = trimmed.split('.').next().unwrap_or("");
    let minor = trimmed.split('.').nth(1).unwrap_or("");
    match tool.to_ascii_lowercase().as_str() {
        "node" | "nodejs" => vec![if major.is_empty() {
            "nodejs".to_string()
        } else {
            format!("nodejs_{major}")
        }],
        "python" => {
            if !major.is_empty() && !minor.is_empty() {
                vec![format!("python{major}{minor}")]
            } else {
                vec!["python3".to_string()]
            }
        }
        "ruby" => {
            if !major.is_empty() && !minor.is_empty() {
                vec![format!("ruby_{major}_{minor}")]
            } else {
                vec!["ruby".to_string()]
            }
        }
        "go" | "golang" => vec!["go".to_string()],
        "rust" | "rustc" => vec!["rustc".to_string(), "cargo".to_string()],
        "java" | "jdk" | "openjdk" => vec![if major.is_empty() {
            "jdk".to_string()
        } else {
            format!("openjdk{major}")
        }],
        "php" => {
            if !major.is_empty() && !minor.is_empty() {
                vec![format!("php{major}{minor}")]
            } else {
                vec!["php".to_string()]
            }
        }
        "deno" => vec!["deno".to_string()],
        "bun" => vec!["bun".to_string()],
        "elixir" => vec!["elixir".to_string()],
        "erlang" => vec!["erlang".to_string()],
        "terraform" | "tf" => vec!["terraform".to_string()],
        "kubectl" => vec!["kubectl".to_string()],
        "pnpm" => vec!["pnpm".to_string()],
        "yarn" => vec!["yarn".to_string()],
        "zig" => vec!["zig".to_string()],
        _ => vec![],
    }
}

/// Shared helper: `nodejs@22` → ("nodejs", Some("22")).
pub fn split_at_version(s: &str) -> (&str, Option<&str>) {
    match s.split_once('@') {
        Some((n, v)) => (n, Some(v)),
        None => (s, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_known_tool_versions() {
        assert_eq!(
            tool_name_to_nixpkgs("node", Some("22.9.0")),
            vec!["nodejs_22"]
        );
        assert_eq!(
            tool_name_to_nixpkgs("nodejs", Some("v20")),
            vec!["nodejs_20"]
        );
        assert_eq!(
            tool_name_to_nixpkgs("python", Some("3.11.5")),
            vec!["python311"]
        );
        assert_eq!(tool_name_to_nixpkgs("python", None), vec!["python3"]);
        assert_eq!(
            tool_name_to_nixpkgs("rust", None),
            vec!["rustc".to_string(), "cargo".to_string()]
        );
    }

    #[test]
    fn unknown_tool_returns_empty() {
        assert!(tool_name_to_nixpkgs("not-a-thing", None).is_empty());
    }

    #[test]
    fn split_at_version_handles_both() {
        assert_eq!(split_at_version("nodejs@22"), ("nodejs", Some("22")));
        assert_eq!(split_at_version("ripgrep"), ("ripgrep", None));
    }
}
