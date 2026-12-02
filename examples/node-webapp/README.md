# node-webapp

Node 22 + pnpm + a couple of CLI utilities. Shows how `[env.vars]` and `.env.local`
flow into your shell.

## Try it

```
cd examples/node-webapp
builds list
builds shell                       # Node + pnpm versions print via the shell hook
```

Inside the shell:
```
echo $PORT                         # 3000, from [env.vars]
echo $NODE_ENV                     # development
```

### Secrets

Create a `.env.local` next to `builds.toml` — it's already in `.gitignore`:

```
echo 'DATABASE_URL=postgres://localhost/dev' > .env.local
builds shell
echo $DATABASE_URL                 # autoloaded on shell entry
```
