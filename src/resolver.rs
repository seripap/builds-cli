use crate::nix;
use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub attr: String,
    pub version: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub attr: String,
    pub version: Option<String>,
    pub description: Option<String>,
}

pub trait Resolver {
    fn resolve(&self, nixpkgs: &str, name: &str) -> Result<Resolved>;
    fn search(&self, nixpkgs: &str, query: &str) -> Result<Vec<SearchHit>>;
}

pub struct NixResolver;

#[derive(Deserialize)]
struct SearchEntry {
    #[serde(default)]
    pname: Option<String>,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    description: Option<String>,
}

impl Resolver for NixResolver {
    fn resolve(&self, nixpkgs: &str, name: &str) -> Result<Resolved> {
        let flake_ref = format!("github:NixOS/nixpkgs/{nixpkgs}#{name}");
        let out = nix::command()
            .args(["eval", "--json", &format!("{flake_ref}.meta")])
            .output()
            .context("running `nix eval` — is nix installed?")?;

        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            if stderr.contains("does not provide attribute")
                || stderr.contains("attribute") && stderr.contains("missing")
            {
                anyhow::bail!(
                    "package `{name}` not found in nixpkgs ({nixpkgs}). Try `builds search {name}` for suggestions."
                );
            }
            anyhow::bail!("nix eval failed: {}", stderr.trim());
        }

        #[derive(Deserialize)]
        struct Meta {
            #[serde(default)]
            description: Option<String>,
        }

        let meta: Meta = serde_json::from_slice(&out.stdout).unwrap_or(Meta { description: None });

        let version = nix::command()
            .args(["eval", "--raw", &format!("{flake_ref}.version")])
            .output()
            .ok()
            .and_then(|o| {
                if o.status.success() {
                    Some(String::from_utf8_lossy(&o.stdout).to_string())
                } else {
                    None
                }
            });

        Ok(Resolved {
            attr: name.to_string(),
            version,
            description: meta.description,
        })
    }

    fn search(&self, nixpkgs: &str, query: &str) -> Result<Vec<SearchHit>> {
        let flake_ref = format!("github:NixOS/nixpkgs/{nixpkgs}");
        let out = nix::command()
            .args(["search", "--json", &flake_ref, query])
            .output()
            .context("running `nix search`")?;
        if !out.status.success() {
            anyhow::bail!(
                "nix search failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            );
        }
        let map: BTreeMap<String, SearchEntry> =
            serde_json::from_slice(&out.stdout).context("parsing nix search output")?;
        Ok(map
            .into_iter()
            .map(|(k, v)| SearchHit {
                attr: strip_legacy_prefix(&k),
                version: v.version,
                description: v.description.or(v.pname.clone()),
            })
            .collect())
    }
}

fn strip_legacy_prefix(k: &str) -> String {
    // `nix search` returns keys like "legacyPackages.aarch64-darwin.ripgrep"
    k.rsplit('.').next().unwrap_or(k).to_string()
}

#[cfg(test)]
pub mod test_support {
    use super::*;
    use std::collections::HashMap;

    pub struct FakeResolver {
        pub known: HashMap<String, Resolved>,
        pub search_hits: HashMap<String, Vec<SearchHit>>,
    }

    impl FakeResolver {
        pub fn new() -> Self {
            Self {
                known: HashMap::new(),
                search_hits: HashMap::new(),
            }
        }
        pub fn with(mut self, name: &str, version: &str, desc: &str) -> Self {
            self.known.insert(
                name.to_string(),
                Resolved {
                    attr: name.to_string(),
                    version: Some(version.to_string()),
                    description: Some(desc.to_string()),
                },
            );
            self
        }
    }

    impl Resolver for FakeResolver {
        fn resolve(&self, _nixpkgs: &str, name: &str) -> Result<Resolved> {
            self.known
                .get(name)
                .cloned()
                .ok_or_else(|| anyhow::anyhow!("package `{name}` not found"))
        }
        fn search(&self, _nixpkgs: &str, query: &str) -> Result<Vec<SearchHit>> {
            Ok(self.search_hits.get(query).cloned().unwrap_or_else(|| {
                self.known
                    .values()
                    .filter(|r| r.attr.contains(query))
                    .map(|r| SearchHit {
                        attr: r.attr.clone(),
                        version: r.version.clone(),
                        description: r.description.clone(),
                    })
                    .collect()
            }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_prefix_handles_legacy_key() {
        assert_eq!(
            strip_legacy_prefix("legacyPackages.aarch64-darwin.ripgrep"),
            "ripgrep"
        );
        assert_eq!(strip_legacy_prefix("ripgrep"), "ripgrep");
    }

    #[test]
    fn fake_resolver_round_trip() {
        use test_support::FakeResolver;
        let r = FakeResolver::new().with("ripgrep", "14.1.0", "fast grep");
        let res = r.resolve("nixos-unstable", "ripgrep").unwrap();
        assert_eq!(res.attr, "ripgrep");
        assert_eq!(res.version.as_deref(), Some("14.1.0"));
        let miss = r.resolve("nixos-unstable", "not-a-pkg");
        assert!(miss.is_err());
    }
}
