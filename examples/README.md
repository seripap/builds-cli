# Examples

Each subfolder is a complete `builds` project you can drop into and exercise. Only
`builds.toml` is checked in — `flake.nix` and `flake.lock` are generated when you first
run a command inside the folder.

| Folder | What it demonstrates |
| --- | --- |
| [`node-webapp/`](./node-webapp) | Node toolchain, `env.vars`, `.env.local` autoload |
| [`python-pinned/`](./python-pinned) | Second nixpkgs input for a specific-version pin |
| [`microservices/`](./microservices) | Postgres + Redis via `[services.*]`, `builds up`/`down` |
| [`polyglot/`](./polyglot) | Multi-input, env vars, services, custom shell hook — everything combined |

## Running an example

```
cd examples/node-webapp
builds list                        # see what's declared
builds shell                       # enter the dev shell (first run fetches packages)
builds paths                       # see where everything lives in /nix/store
```

Each example also has its own `README.md` with a short walkthrough.

## Resetting an example

If you want to start fresh:

```
rm -f flake.nix flake.lock
rm -rf .builds
```

Then any `builds` command will regenerate `flake.nix` from `builds.toml`.
