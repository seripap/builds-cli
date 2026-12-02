pub struct Template {
    pub name: &'static str,
    pub packages: &'static [(&'static str, &'static str)],
    pub shell_hook: &'static str,
}

pub const TEMPLATES: &[Template] = &[
    Template {
        name: "node",
        packages: &[("nodejs_22", "*"), ("pnpm", "*")],
        shell_hook: "",
    },
    Template {
        name: "python",
        packages: &[("python312", "*"), ("uv", "*")],
        shell_hook: "",
    },
    Template {
        name: "rust",
        packages: &[
            ("rustc", "*"),
            ("cargo", "*"),
            ("rustfmt", "*"),
            ("clippy", "*"),
        ],
        shell_hook: "",
    },
    Template {
        name: "go",
        packages: &[("go", "*"), ("gopls", "*")],
        shell_hook: "",
    },
];

pub fn find(name: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|t| t.name == name)
}

pub fn names() -> Vec<&'static str> {
    TEMPLATES.iter().map(|t| t.name).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_templates_findable() {
        for name in names() {
            assert!(find(name).is_some());
        }
    }

    #[test]
    fn unknown_template_returns_none() {
        assert!(find("whatever").is_none());
    }
}
