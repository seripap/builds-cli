use crate::cache;
use crate::manifest::require_manifest;
use crate::resolver::{NixResolver, Resolver, SearchHit};
use anyhow::Result;

pub fn run(query: String, no_cache: bool, limit: Option<usize>) -> Result<()> {
    let (_, m) = require_manifest()?;
    let hits = search_with_resolver(&NixResolver, &m.nixpkgs, &query, no_cache)?;
    print_hits(&hits, limit.unwrap_or(25));
    Ok(())
}

pub fn search_with_resolver(
    resolver: &dyn Resolver,
    nixpkgs: &str,
    query: &str,
    no_cache: bool,
) -> Result<Vec<SearchHit>> {
    let key = cache_key(nixpkgs, query);
    if !no_cache {
        if let Some(cached) = cache::read(&key) {
            if let Ok(hits) = serde_json::from_str::<Vec<SearchHitSer>>(&cached) {
                return Ok(hits.into_iter().map(Into::into).collect());
            }
        }
    }
    let hits = resolver.search(nixpkgs, query)?;
    let ser: Vec<SearchHitSer> = hits.iter().map(SearchHitSer::from).collect();
    let _ = cache::write(&key, &serde_json::to_string(&ser)?);
    Ok(hits)
}

fn cache_key(nixpkgs: &str, query: &str) -> String {
    format!("search-{}-{}.json", slug(nixpkgs), slug(query))
}

fn slug(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

fn print_hits(hits: &[SearchHit], limit: usize) {
    if hits.is_empty() {
        println!("(no matches)");
        return;
    }
    let total = hits.len();
    for h in hits.iter().take(limit) {
        let v = h.version.as_deref().unwrap_or("");
        let d = h.description.as_deref().unwrap_or("");
        println!("{:<28} {:<12} {}", h.attr, v, d);
    }
    if total > limit {
        println!("... ({} more — use --limit N to see more)", total - limit);
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct SearchHitSer {
    attr: String,
    version: Option<String>,
    description: Option<String>,
}

impl From<&SearchHit> for SearchHitSer {
    fn from(h: &SearchHit) -> Self {
        Self {
            attr: h.attr.clone(),
            version: h.version.clone(),
            description: h.description.clone(),
        }
    }
}

impl From<SearchHitSer> for SearchHit {
    fn from(h: SearchHitSer) -> Self {
        Self {
            attr: h.attr,
            version: h.version,
            description: h.description,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resolver::test_support::FakeResolver;

    #[test]
    fn slug_handles_slashes_and_dots() {
        assert_eq!(slug("nixos-unstable"), "nixos_unstable");
        assert_eq!(slug("a.b/c"), "a_b_c");
    }

    #[test]
    fn search_delegates_to_resolver() {
        let r = FakeResolver::new()
            .with("ripgrep", "14.1.0", "fast grep")
            .with("ripgrep-all", "0.10.0", "ripgrep plus pdf etc");
        let hits = search_with_resolver(&r, "nixos-unstable", "ripgrep", true).unwrap();
        assert_eq!(hits.len(), 2);
    }
}
