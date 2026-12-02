use anyhow::{Context, Result};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use toml_edit::{value, DocumentMut, InlineTable, Item, Table};

pub const MANIFEST_FILENAME: &str = "builds.toml";
pub const FLAKE_FILENAME: &str = "flake.nix";
pub const DEFAULT_INPUT: &str = "nixpkgs";
pub const DEFAULT_NIXPKGS: &str = "nixos-unstable";

#[derive(Debug, Clone)]
pub struct PackageSpec {
    pub input: Option<String>,
    pub version: String,
}

#[derive(Debug, Clone)]
pub struct Input {
    pub nixpkgs: String,
}

#[derive(Debug, Clone)]
pub struct Service {
    pub command: String,
    pub is_tty: bool,
}

#[derive(Debug, Clone)]
pub struct Manifest {
    pub name: String,
    pub nixpkgs: String,
    pub packages: Vec<(String, PackageSpec)>,
    pub extra_inputs: BTreeMap<String, Input>,
    pub env_vars: BTreeMap<String, String>,
    pub services: BTreeMap<String, Service>,
    pub shell_hook: String,
    doc: DocumentMut,
}

impl Manifest {
    pub fn new(name: &str) -> Self {
        let header = "# builds.toml — managed by `builds`\n\
                      # Edit [packages] by hand or use `builds add <pkg>`.\n\n";
        let mut doc: DocumentMut = header.parse().expect("builtin header is valid toml");

        let mut env = Table::new();
        env["name"] = value(name);
        env["nixpkgs"] = value(DEFAULT_NIXPKGS);
        doc["env"] = Item::Table(env);

        doc["packages"] = Item::Table(Table::new());

        let mut shell = Table::new();
        shell["hook"] = value("");
        doc["shell"] = Item::Table(shell);

        Self {
            name: name.to_string(),
            nixpkgs: DEFAULT_NIXPKGS.to_string(),
            packages: vec![],
            extra_inputs: BTreeMap::new(),
            env_vars: BTreeMap::new(),
            services: BTreeMap::new(),
            shell_hook: String::new(),
            doc,
        }
    }

    pub fn load(path: &Path) -> Result<Self> {
        let text =
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        let doc: DocumentMut = text
            .parse()
            .with_context(|| format!("parsing {}", path.display()))?;

        let env = doc
            .get("env")
            .and_then(Item::as_table)
            .context("missing [env] table")?;
        let name = env
            .get("name")
            .and_then(|i| i.as_str())
            .context("missing env.name")?
            .to_string();
        let nixpkgs = env
            .get("nixpkgs")
            .and_then(|i| i.as_str())
            .unwrap_or(DEFAULT_NIXPKGS)
            .to_string();

        let env_vars = env
            .get("vars")
            .and_then(Item::as_table)
            .map(|t| {
                t.iter()
                    .filter_map(|(k, v)| v.as_str().map(|s| (k.to_string(), s.to_string())))
                    .collect()
            })
            .unwrap_or_default();

        let extra_inputs: BTreeMap<String, Input> = doc
            .get("inputs")
            .and_then(Item::as_table)
            .map(|t| {
                t.iter()
                    .filter_map(|(k, v)| {
                        let inner = v.as_table_like()?;
                        let rev = inner.get("nixpkgs")?.as_str()?.to_string();
                        Some((k.to_string(), Input { nixpkgs: rev }))
                    })
                    .collect()
            })
            .unwrap_or_default();

        let packages: Vec<(String, PackageSpec)> = doc
            .get("packages")
            .and_then(Item::as_table)
            .map(|t| {
                t.iter()
                    .filter_map(|(k, v)| {
                        let spec = parse_package_spec(v)?;
                        Some((k.to_string(), spec))
                    })
                    .collect()
            })
            .unwrap_or_default();

        let services: BTreeMap<String, Service> = doc
            .get("services")
            .and_then(Item::as_table)
            .map(|t| {
                t.iter()
                    .filter_map(|(k, v)| {
                        let inner = v.as_table_like()?;
                        let cmd = inner.get("command")?.as_str()?.to_string();
                        let is_tty = inner
                            .get("is_tty")
                            .and_then(|i| i.as_bool())
                            .unwrap_or(false);
                        Some((
                            k.to_string(),
                            Service {
                                command: cmd,
                                is_tty,
                            },
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();

        let shell_hook = doc
            .get("shell")
            .and_then(Item::as_table)
            .and_then(|t| t.get("hook"))
            .and_then(|i| i.as_str())
            .unwrap_or("")
            .to_string();

        Ok(Self {
            name,
            nixpkgs,
            packages,
            extra_inputs,
            env_vars,
            services,
            shell_hook,
            doc,
        })
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        std::fs::write(path, self.doc.to_string())
            .with_context(|| format!("writing {}", path.display()))?;
        Ok(())
    }

    pub fn add_package(&mut self, name: &str, version: &str) {
        let packages = self.ensure_packages_table();
        packages[name] = value(version);
        self.refresh_packages();
    }

    pub fn add_package_from_input(&mut self, name: &str, input: &str) {
        let packages = self.ensure_packages_table();
        let mut inline = InlineTable::new();
        inline.insert("input", value(input).into_value().unwrap());
        packages[name] = Item::Value(inline.into());
        self.refresh_packages();
    }

    pub fn remove_package(&mut self, name: &str) -> bool {
        let Some(packages) = self.doc.get_mut("packages").and_then(Item::as_table_mut) else {
            return false;
        };
        let existed = packages.remove(name).is_some();
        self.refresh_packages();
        existed
    }

    pub fn has_package(&self, name: &str) -> bool {
        self.packages.iter().any(|(k, _)| k == name)
    }

    pub fn set_env_vars(&mut self, vars: &BTreeMap<String, String>) {
        self.env_vars = vars.clone();
        let env = self
            .doc
            .entry("env")
            .or_insert(Item::Table(Table::new()))
            .as_table_mut()
            .expect("env is a table");
        if vars.is_empty() {
            env.remove("vars");
        } else {
            let mut t = Table::new();
            for (k, v) in vars {
                t[k] = value(v);
            }
            env["vars"] = Item::Table(t);
        }
    }

    pub fn set_shell_hook(&mut self, hook: &str) {
        self.shell_hook = hook.to_string();
        let shell = self
            .doc
            .entry("shell")
            .or_insert(Item::Table(Table::new()))
            .as_table_mut()
            .expect("shell is a table");
        shell["hook"] = value(hook);
    }

    pub fn set_services(&mut self, services: &BTreeMap<String, Service>) {
        self.services = services.clone();
        if services.is_empty() {
            self.doc.remove("services");
            return;
        }
        let mut root = Table::new();
        for (name, s) in services {
            let mut inner = Table::new();
            inner["command"] = value(&s.command);
            if s.is_tty {
                inner["is_tty"] = value(true);
            }
            root[name] = Item::Table(inner);
        }
        self.doc["services"] = Item::Table(root);
    }

    #[allow(dead_code)]
    pub fn add_input(&mut self, name: &str, nixpkgs_rev: &str) {
        self.extra_inputs.insert(
            name.to_string(),
            Input {
                nixpkgs: nixpkgs_rev.to_string(),
            },
        );
        let inputs = self
            .doc
            .entry("inputs")
            .or_insert(Item::Table(Table::new()))
            .as_table_mut()
            .expect("inputs is a table");
        let mut inner = Table::new();
        inner["nixpkgs"] = value(nixpkgs_rev);
        inputs[name] = Item::Table(inner);
    }

    pub fn package_input(&self, name: &str) -> Option<&str> {
        self.packages
            .iter()
            .find(|(k, _)| k == name)
            .and_then(|(_, s)| s.input.as_deref())
    }

    pub fn all_inputs(&self) -> Vec<(String, String)> {
        let mut out = vec![(DEFAULT_INPUT.to_string(), self.nixpkgs.clone())];
        for (k, v) in &self.extra_inputs {
            out.push((k.clone(), v.nixpkgs.clone()));
        }
        out
    }

    fn ensure_packages_table(&mut self) -> &mut Table {
        if !self.doc.contains_key("packages") {
            self.doc["packages"] = Item::Table(Table::new());
        }
        self.doc["packages"]
            .as_table_mut()
            .expect("packages is a table")
    }

    fn refresh_packages(&mut self) {
        self.packages = self
            .doc
            .get("packages")
            .and_then(Item::as_table)
            .map(|t| {
                t.iter()
                    .filter_map(|(k, v)| Some((k.to_string(), parse_package_spec(v)?)))
                    .collect()
            })
            .unwrap_or_default();
    }
}

fn parse_package_spec(item: &Item) -> Option<PackageSpec> {
    if let Some(s) = item.as_str() {
        return Some(PackageSpec {
            input: None,
            version: s.to_string(),
        });
    }
    let t = item.as_table_like()?;
    let input = t.get("input").and_then(|i| i.as_str()).map(str::to_string);
    let version = t
        .get("version")
        .and_then(|i| i.as_str())
        .unwrap_or("*")
        .to_string();
    Some(PackageSpec { input, version })
}

pub fn find_manifest_in(cwd: &Path) -> Option<PathBuf> {
    let p = cwd.join(MANIFEST_FILENAME);
    if p.exists() {
        Some(p)
    } else {
        None
    }
}

pub fn require_manifest() -> Result<(PathBuf, Manifest)> {
    let cwd = std::env::current_dir()?;
    let path = find_manifest_in(&cwd)
        .with_context(|| "no builds.toml here — run `builds init` first".to_string())?;
    let m = Manifest::load(&path)?;
    Ok((path, m))
}

/// Load the manifest and ensure `flake.nix` on disk reflects it.
/// Rewrites the flake if it's missing or its contents don't match what we'd generate.
pub fn require_manifest_with_flake() -> Result<(PathBuf, Manifest)> {
    let (path, m) = require_manifest()?;
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let flake_path = dir.join(FLAKE_FILENAME);
    let expected = crate::flake::render(&m);
    let needs_write = match std::fs::read_to_string(&flake_path) {
        Ok(current) => current != expected,
        Err(_) => true,
    };
    if needs_write {
        std::fs::write(&flake_path, expected)
            .with_context(|| format!("writing {}", flake_path.display()))?;
    }
    Ok((path, m))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_manifest_has_expected_defaults() {
        let m = Manifest::new("myproj");
        assert_eq!(m.name, "myproj");
        assert_eq!(m.nixpkgs, DEFAULT_NIXPKGS);
        assert!(m.packages.is_empty());
    }

    #[test]
    fn roundtrip_preserves_comments() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("builds.toml");
        let m = Manifest::new("x");
        m.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# builds.toml — managed by `builds`"));
    }

    #[test]
    fn new_handles_names_with_quotes() {
        let m = Manifest::new(r#"na"me"#);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("builds.toml");
        m.save(&path).unwrap();
        let loaded = Manifest::load(&path).unwrap();
        assert_eq!(loaded.name, r#"na"me"#);
    }

    #[test]
    fn add_and_remove_package() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("builds.toml");
        Manifest::new("x").save(&path).unwrap();

        let mut m = Manifest::load(&path).unwrap();
        m.add_package("ripgrep", "*");
        m.add_package("nodejs_22", "*");
        m.save(&path).unwrap();

        let m = Manifest::load(&path).unwrap();
        assert!(m.has_package("ripgrep"));
        assert!(m.has_package("nodejs_22"));
        assert_eq!(m.packages.len(), 2);

        let mut m = Manifest::load(&path).unwrap();
        assert!(m.remove_package("ripgrep"));
        assert!(!m.remove_package("not-there"));
        m.save(&path).unwrap();

        let m = Manifest::load(&path).unwrap();
        assert!(!m.has_package("ripgrep"));
        assert!(m.has_package("nodejs_22"));
    }

    #[test]
    fn comments_survive_add() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("builds.toml");
        Manifest::new("x").save(&path).unwrap();

        let mut m = Manifest::load(&path).unwrap();
        m.add_package("ripgrep", "*");
        m.save(&path).unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# builds.toml — managed by `builds`"));
        assert!(text.contains("ripgrep"));
    }

    #[test]
    fn parses_extra_inputs_and_pinned_packages() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("builds.toml");
        std::fs::write(
            &path,
            r#"
[env]
name = "x"
nixpkgs = "nixos-unstable"

[inputs.stable]
nixpkgs = "nixos-24.05"

[packages]
nodejs_22 = "*"
python311 = { input = "stable" }
"#,
        )
        .unwrap();
        let m = Manifest::load(&path).unwrap();
        assert_eq!(m.extra_inputs.len(), 1);
        assert_eq!(m.extra_inputs["stable"].nixpkgs, "nixos-24.05");
        assert_eq!(m.package_input("python311"), Some("stable"));
        assert_eq!(m.package_input("nodejs_22"), None);
    }

    #[test]
    fn parses_env_vars_and_services() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("builds.toml");
        std::fs::write(
            &path,
            r#"
[env]
name = "x"
nixpkgs = "nixos-unstable"

[env.vars]
PORT = "3000"

[services.postgres]
command = "postgres -D ./.data"
"#,
        )
        .unwrap();
        let m = Manifest::load(&path).unwrap();
        assert_eq!(m.env_vars["PORT"], "3000");
        assert_eq!(m.services["postgres"].command, "postgres -D ./.data");
        assert!(!m.services["postgres"].is_tty);
    }

    #[test]
    fn comments_survive_multiple_mutations() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("builds.toml");
        std::fs::write(
            &path,
            "# user comment one\n[env]\nname = \"x\"\nnixpkgs = \"nixos-unstable\"\n\n# before packages\n[packages]\n# inline comment\nripgrep = \"*\"\n",
        )
        .unwrap();
        let mut m = Manifest::load(&path).unwrap();
        m.add_package("fd", "*");
        m.remove_package("ripgrep");
        m.add_package("jq", "*");
        m.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# user comment one"));
        assert!(text.contains("# before packages"));
        assert!(text.contains("fd"));
        assert!(text.contains("jq"));
        assert!(!text.contains("ripgrep"));
    }

    #[test]
    fn round_trips_package_names_with_special_chars() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("builds.toml");
        Manifest::new("x").save(&path).unwrap();
        let mut m = Manifest::load(&path).unwrap();
        m.add_package("nodePackages.pnpm", "*");
        m.save(&path).unwrap();
        let m = Manifest::load(&path).unwrap();
        assert!(m.has_package("nodePackages.pnpm"));
    }

    #[test]
    fn add_is_idempotent_on_duplicate() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("builds.toml");
        Manifest::new("x").save(&path).unwrap();
        let mut m = Manifest::load(&path).unwrap();
        m.add_package("ripgrep", "*");
        m.add_package("ripgrep", "*");
        m.save(&path).unwrap();
        let m = Manifest::load(&path).unwrap();
        assert_eq!(m.packages.iter().filter(|(k, _)| k == "ripgrep").count(), 1);
    }

    #[test]
    fn set_env_vars_removes_table_when_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("builds.toml");
        Manifest::new("x").save(&path).unwrap();
        let mut m = Manifest::load(&path).unwrap();
        let mut vars = BTreeMap::new();
        vars.insert("PORT".into(), "3000".into());
        m.set_env_vars(&vars);
        m.save(&path).unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().contains("PORT"));

        let mut m = Manifest::load(&path).unwrap();
        m.set_env_vars(&BTreeMap::new());
        m.save(&path).unwrap();
        assert!(!std::fs::read_to_string(&path)
            .unwrap()
            .contains("[env.vars]"));
    }

    #[test]
    fn set_services_removes_table_when_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("builds.toml");
        Manifest::new("x").save(&path).unwrap();
        let mut m = Manifest::load(&path).unwrap();
        let mut svcs = BTreeMap::new();
        svcs.insert(
            "pg".into(),
            Service {
                command: "postgres".into(),
                is_tty: false,
            },
        );
        m.set_services(&svcs);
        m.save(&path).unwrap();
        assert!(std::fs::read_to_string(&path)
            .unwrap()
            .contains("[services.pg]"));

        let mut m = Manifest::load(&path).unwrap();
        m.set_services(&BTreeMap::new());
        m.save(&path).unwrap();
        assert!(!std::fs::read_to_string(&path)
            .unwrap()
            .contains("[services"));
    }

    #[test]
    fn load_errors_on_missing_env_table() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("builds.toml");
        std::fs::write(&path, "[packages]\nripgrep = \"*\"\n").unwrap();
        let err = Manifest::load(&path).unwrap_err();
        assert!(err.to_string().contains("[env]"));
    }

    #[test]
    fn load_errors_on_invalid_toml() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("builds.toml");
        std::fs::write(&path, "this is = = not toml\n[[").unwrap();
        assert!(Manifest::load(&path).is_err());
    }

    #[test]
    fn add_package_from_input_writes_inline_table() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("builds.toml");
        Manifest::new("x").save(&path).unwrap();
        let mut m = Manifest::load(&path).unwrap();
        m.add_package_from_input("python311", "stable");
        m.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("python311 = { input = \"stable\" }"));

        let m = Manifest::load(&path).unwrap();
        assert_eq!(m.package_input("python311"), Some("stable"));
    }
}
