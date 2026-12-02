# microservices

Postgres + Redis running as managed processes inside the dev shell. No Docker, no
Homebrew services — just `builds up`.

## Try it

```
cd examples/microservices
builds list                        # see packages and services
builds up                          # starts both processes in the foreground
```

In another terminal:
```
builds run -- pgcli -h /tmp
builds run -- redis-cli -p 6380 ping
```

Shut everything down:
```
builds down
```

## How it works

- `[services.*]` entries are rendered into `.builds/process-compose.yaml` on `builds up`.
- `process-compose` is auto-added to the dev shell's packages whenever services exist.
- Both the services and the clients (`pgcli`, `redis-cli`) are only on PATH while you're
  in the dev shell — nothing is installed globally.
