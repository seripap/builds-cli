# builds

A better way to manage development environments. Builds is an open source abstraction for `nix`.

`builds.toml` is the source of truth; `flake.nix` is a generated artifact. 

```
builds init --template node        # scaffold builds.toml + flake.nix
builds add ripgrep fd              # resolve against nixpkgs, update manifest, regen flake
builds shell                       # drop into the dev environment
builds run -- npm test             # run a command inside it
builds search postgres             # cached nixpkgs search
builds envrc --write               # emit a direnv .envrc for auto-activation
builds update                      # bump flake.lock
```

## Requirements

- macOS or Linux
- [Nix](https://nixos.org/download) with flakes enabled (the CLI passes
  `--extra-experimental-features 'nix-command flakes'` so it works without opting in globally)
- A working CA bundle for `nix` to verify GitHub's TLS cert. If `NIX_SSL_CERT_FILE` and
  `SSL_CERT_FILE` are both unset, `builds` auto-points nix at a known-good system bundle
  (`/etc/ssl/cert.pem` on macOS, `/etc/ssl/certs/ca-certificates.crt` on Linux)

## Install

### Build from source

```
cargo build --release
cp target/release/builds /usr/local/bin/
```

### Homebrew (planned)

```
brew tap builds-org/builds
brew install builds
```

## How it works

Every project gets two files, both checked into git:

**`builds.toml`** — hand-friendly manifest:

```toml
[env]
name = "myproj"
nixpkgs = "nixos-unstable"

[packages]
nodejs_22 = "*"
ripgrep   = "*"

[shell]
hook = ""
```

**`flake.nix`** — generated from the manifest. Don't hand-edit; it gets rewritten on every
`builds add`/`builds rm`.

Behind the scenes, every command shells out to `nix` — `add` verifies with `nix eval`,
`search` wraps `nix search`, `shell`/`run` wrap `nix develop`. If `builds` ever gets in
your way, you can delete it and keep working with the flake directly.

## Commands

| Command | What it does |
| --- | --- |
| `builds init [--template T] [--name N] [--force]` | Scaffold files. Templates: `node`, `python`, `rust`, `go`. |
| `builds add <pkg>... [--no-verify]` | Resolve against nixpkgs, append to manifest, regenerate flake. |
| `builds rm <pkg>...` | Remove packages, regenerate flake. |
| `builds list` (alias: `ls`) | List packages in this environment. |
| `builds search <query> [--no-cache] [--limit N]` | Search nixpkgs; results cached per rev. |
| `builds info <pkg>` | Version, description, nixpkgs rev. |
| `builds update` | Refresh `flake.lock`. |
| `builds shell` | Enter the dev shell (`nix develop`). |
| `builds run -- <cmd>` | Run `<cmd>` inside the dev shell. |
| `builds envrc [--write]` | Print (or write) a direnv `.envrc`. |
| `builds up [--detach]` / `builds down` | Run services from `[services.*]` via process-compose. |
| `builds containerize [--output F] [--load]` | Build an OCI image containing all packages. |
| `builds which <bin>` | Reverse-lookup which nixpkgs package provides a binary (needs `nix-index`). |
| `builds upgrade [pkg]` | Bump a single input (or all with no arg). |
| `builds diff` | Show lock changes vs the committed HEAD. |
| `builds paths` | Show `/nix/store` paths for each package. |
| `builds doctor [--fix]` | Environment checks; `--fix` downloads Mozilla's CA bundle. |
| `builds completions <shell>` | Emit zsh/bash/fish completions. |
| `builds import [--from X] [path]` | Convert flox / devbox / mise / asdf / .nvmrc to builds.toml. |

## Migrating from another tool

`builds import` auto-detects the source and converts it to `builds.toml` + `flake.nix`:

| From | File it looks for |
| --- | --- |
| **flox** | `.flox/env/manifest.toml` or `manifest.toml` |
| **devbox** | `devbox.json` |
| **mise** / rtx | `.mise.toml` or `mise.toml` |
| **asdf** | `.tool-versions` |
| **nvm** | `.nvmrc` |

Example (from a project already using flox):

```
cd my-flox-project
builds import           # reads manifest.toml, writes builds.toml + flake.nix
builds shell            # same env, now driven by builds
```

Things that don't translate 1:1 (version constraints, flox-specific profile hooks,
devbox scripts, unknown mise tools) show up as notes in the import output so you can
address them manually.

## Advanced manifest

```toml
[env]
name = "myapp"
nixpkgs = "nixos-unstable"

[env.vars]
PORT = "3000"

# Pin a second nixpkgs rev; package `python311` below resolves against it.
[inputs.stable]
nixpkgs = "nixos-24.05"

[packages]
nodejs_22 = "*"
python311 = { input = "stable" }

[services.postgres]
command = "postgres -D ./.data"

[services.redis]
command = "redis-server --port 6380"
```

`.env.local` is auto-sourced on `builds shell` (both `.env.local` and `.builds/` are added
to `.gitignore` by `builds init`).

## Examples

Ready-to-run projects live in [`examples/`](./examples) — `node-webapp`, `python-pinned`,
`microservices`, `polyglot`. Each ships just `builds.toml`; `cd` in and run
`builds shell` to try it.

## Development

```
cargo test              # unit + e2e tests
cargo build --release
```
