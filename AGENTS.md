# AGENTS.md

## Project overview

`builds` is a Rust 2021 CLI that provides a higher-level interface to Nix development environments.

- `builds.toml` is the user-edited source of truth.
- `flake.nix` is generated output and must not be treated as an independently editable configuration.
- The binary entry point and Clap command definitions live in `src/main.rs`.
- Command implementations live in `src/commands/`.
- Manifest parsing and mutation live in `src/manifest.rs`.
- Nix flake rendering lives in `src/flake.rs`.
- External manifest converters live in `src/importers/`.
- Nix process execution and package resolution live in `src/nix.rs` and `src/resolver.rs`.

## Development commands

Run these from the repository root:

```sh
cargo build
cargo test --locked
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

Before considering a change complete, run at least:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
```

Use `cargo fmt` to apply formatting when needed.

Useful targeted commands:

```sh
cargo test --test cli
cargo test --test nix_integration
cargo test <test_name>
cargo run -- --help
cargo run -- <subcommand> [args...]
```

`tests/nix_integration.rs` requires `nix-instantiate`. It intentionally skips when Nix is unavailable; CI runs it with Nix installed. Do not report skipped local Nix tests as equivalent to a successful Nix-enabled integration run.

## Code and architecture conventions

- Keep changes compatible with stable Rust and the 2021 edition.
- Follow existing module boundaries rather than placing command logic in `main.rs`.
- Use `anyhow::Result` and add context to filesystem/process errors where it makes failures actionable.
- Preserve deterministic output. Manifest collections use ordered structures where output order matters.
- Preserve comments and user formatting in `builds.toml`; manifest edits use `toml_edit` for this reason.
- Avoid adding dependencies unless the standard library and existing crates are insufficient.
- Keep behavior portable across Linux and macOS; both are tested in CI.
- Commands that do not require Nix must remain usable without bootstrapping Nix. Update `needs_nix` in `src/main.rs` carefully when adding commands.

## Generated flake rules

- Treat `builds.toml` as authoritative and `flake.nix` as generated output.
- Change generated Nix behavior in `src/flake.rs`, not by editing example output manually.
- Generated flakes must support all four systems currently emitted by the renderer:
  - `x86_64-linux`
  - `aarch64-linux`
  - `x86_64-darwin`
  - `aarch64-darwin`
- Escape all user-controlled values before embedding them in Nix or shell fragments.
- When changing rendering, add unit assertions in `src/flake.rs` and, when relevant, a parse case in `tests/nix_integration.rs`.

## Testing expectations

- Add unit tests beside internal implementation code under `#[cfg(test)]`.
- Add end-to-end CLI behavior tests to `tests/cli.rs` using `assert_cmd`, `predicates`, and `tempfile`.
- Tests should use temporary directories and must not depend on the developer's home directory or mutate the repository.
- Prefer `--no-verify` in CLI tests that exercise manifest mutation without specifically testing Nix resolution.
- Add Nix-dependent syntax coverage to `tests/nix_integration.rs`; retain its graceful skip behavior for machines without Nix.
- For a new CLI command, update the Clap enum and dispatch in `src/main.rs`, create its module under `src/commands/`, export it from `src/commands/mod.rs`, and add help/behavior coverage.
- If user-facing commands, manifest syntax, requirements, or workflows change, update `README.md` and relevant examples.

## Repository hygiene

- Do not edit or commit build artifacts under `target/`.
- Do not hand-edit generated `flake.nix` files as the implementation of a feature.
- Keep `Cargo.lock` committed and use `--locked` for full test runs.
- Never commit `.env.local`, `.builds/`, credentials, certificates, or other machine-local state.
- Do not modify files under `dist/` unless the task explicitly concerns release artifacts.

## CI parity

GitHub Actions validates:

1. `cargo fmt --check`
2. `cargo clippy --all-targets -- -D warnings`
3. `cargo test --locked` on stable and beta Rust, Linux and macOS
4. `cargo test --test nix_integration --release` with Nix installed
5. `cargo audit --deny warnings`

Run the closest practical subset locally and clearly note any checks that could not run because Nix or `cargo-audit` is unavailable.
