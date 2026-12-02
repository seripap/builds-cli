mod bootstrap;
mod cache;
mod commands;
mod flake;
mod importers;
mod manifest;
mod nix;
mod resolver;
mod templates;

use anyhow::Result;
use clap::{Parser, Subcommand};
use clap_complete::Shell;
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "builds",
    version,
    about = "A better way to manage development environments"
)]
pub struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Scaffold builds.toml + flake.nix in the current directory
    Init {
        #[arg(long)]
        name: Option<String>,
        /// Starter template: node, python, rust, go
        #[arg(long, short)]
        template: Option<String>,
        #[arg(long)]
        force: bool,
    },
    /// Add one or more packages
    Add {
        packages: Vec<String>,
        /// Skip nixpkgs existence check
        #[arg(long)]
        no_verify: bool,
        /// Resolve against a declared [inputs.<name>] instead of the default
        #[arg(long)]
        input: Option<String>,
    },
    /// Remove packages
    Rm { packages: Vec<String> },
    /// List packages (and services) in this environment
    #[command(alias = "ls")]
    List,
    /// Search nixpkgs
    Search {
        query: String,
        #[arg(long)]
        no_cache: bool,
        #[arg(long)]
        limit: Option<usize>,
    },
    /// Show details about a single package
    Info { name: String },
    /// Refresh flake.lock (all inputs). Use `upgrade <pkg>` to target one.
    Update,
    /// Upgrade one package's input (or all with no argument)
    Upgrade { package: Option<String> },
    /// Show lock changes vs the committed HEAD
    Diff,
    /// Enter the dev shell
    Shell,
    /// Run a command inside the dev shell
    Run {
        #[arg(trailing_var_arg = true, required = true)]
        args: Vec<String>,
    },
    /// Start services defined in [services.*]
    Up {
        /// Run detached in the background
        #[arg(long)]
        detach: bool,
    },
    /// Stop services started with `up`
    Down,
    /// Build an OCI image containing all packages
    Containerize {
        /// Output file (defaults to <name>.tar.gz)
        #[arg(long, short)]
        output: Option<PathBuf>,
        /// Also run `docker load -i <output>` after building
        #[arg(long)]
        load: bool,
    },
    /// Reverse-lookup which nixpkgs attribute provides a binary
    Which { binary: String },
    /// Emit a direnv .envrc (prints; use --write to save)
    Envrc {
        #[arg(long)]
        write: bool,
    },
    /// Show /nix/store paths for each package
    Paths,
    /// Regenerate flake.nix from builds.toml (useful after hand-editing)
    Regen,
    /// Run environment checks (--fix downloads Mozilla CA bundle if missing)
    Doctor {
        #[arg(long)]
        fix: bool,
    },
    /// Generate shell completions
    Completions { shell: Shell },
    /// Convert flox / devbox / mise / asdf / .nvmrc to builds.toml
    Import {
        /// Source format (auto-detected if omitted): flox, devbox, mise, asdf, nvmrc
        #[arg(long)]
        from: Option<String>,
        /// Explicit path to the source file (requires --from)
        path: Option<PathBuf>,
        /// Overwrite builds.toml if it already exists
        #[arg(long)]
        force: bool,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    if needs_nix(&cli.cmd) {
        bootstrap::ensure_nix()?;
    }
    match cli.cmd {
        Cmd::Init {
            name,
            template,
            force,
        } => commands::init::run(name, template, force),
        Cmd::Add {
            packages,
            no_verify,
            input,
        } => commands::add::run(packages, no_verify, input),
        Cmd::Rm { packages } => commands::rm::run(packages),
        Cmd::List => commands::list::run(),
        Cmd::Search {
            query,
            no_cache,
            limit,
        } => commands::search::run(query, no_cache, limit),
        Cmd::Info { name } => commands::info::run(name),
        Cmd::Update => commands::update::run(),
        Cmd::Upgrade { package } => commands::upgrade::run(package),
        Cmd::Diff => commands::diff::run(),
        Cmd::Shell => commands::shell::run(),
        Cmd::Run { args } => commands::run::run(args),
        Cmd::Up { detach } => commands::up::run(detach),
        Cmd::Down => commands::down::run(),
        Cmd::Containerize { output, load } => commands::containerize::run(output, load),
        Cmd::Which { binary } => commands::which_cmd::run(binary),
        Cmd::Envrc { write } => commands::envrc::run(write),
        Cmd::Paths => commands::paths::run(),
        Cmd::Regen => commands::regen::run(),
        Cmd::Doctor { fix } => commands::doctor::run(fix),
        Cmd::Completions { shell } => commands::completions::run(shell),
        Cmd::Import { from, path, force } => commands::import_cmd::run(from, path, force),
    }
}

fn needs_nix(cmd: &Cmd) -> bool {
    !matches!(
        cmd,
        Cmd::Init { .. }
            | Cmd::Doctor { .. }
            | Cmd::Completions { .. }
            | Cmd::Import { .. }
            | Cmd::Envrc { .. }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn clap_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn nix_free_commands_do_not_require_nix() {
        assert!(!needs_nix(&Cmd::Init {
            name: None,
            template: None,
            force: false
        }));
        assert!(!needs_nix(&Cmd::Doctor { fix: false }));
        assert!(!needs_nix(&Cmd::Completions { shell: Shell::Bash }));
        assert!(!needs_nix(&Cmd::Import {
            from: None,
            path: None,
            force: false,
        }));
        assert!(!needs_nix(&Cmd::Envrc { write: false }));
    }

    #[test]
    fn nix_dependent_commands_require_nix() {
        assert!(needs_nix(&Cmd::Add {
            packages: vec![],
            no_verify: false,
            input: None
        }));
        assert!(needs_nix(&Cmd::Rm { packages: vec![] }));
        assert!(needs_nix(&Cmd::List));
        assert!(needs_nix(&Cmd::Search {
            query: "x".into(),
            no_cache: false,
            limit: None
        }));
        assert!(needs_nix(&Cmd::Info { name: "x".into() }));
        assert!(needs_nix(&Cmd::Update));
        assert!(needs_nix(&Cmd::Upgrade { package: None }));
        assert!(needs_nix(&Cmd::Diff));
        assert!(needs_nix(&Cmd::Shell));
        assert!(needs_nix(&Cmd::Run { args: vec![] }));
        assert!(needs_nix(&Cmd::Up { detach: false }));
        assert!(needs_nix(&Cmd::Down));
        assert!(needs_nix(&Cmd::Containerize {
            output: None,
            load: false
        }));
        assert!(needs_nix(&Cmd::Which { binary: "x".into() }));
        assert!(needs_nix(&Cmd::Paths));
        assert!(needs_nix(&Cmd::Regen));
    }
}
