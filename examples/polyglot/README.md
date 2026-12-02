# polyglot

Everything in one project: Node + Go + Python (pinned), environment variables, a long-
running service, and a custom shell hook that prints tool versions on entry.

## Try it

```
cd examples/polyglot
builds list
builds shell                       # prints a greeting with tool versions
```

Inside the shell:
```
node --version
go version
python3 --version                  # 3.11.x from nixos-24.05
echo $API_PORT                     # 8080
```

Then try the service:
```
builds up                          # starts the api placeholder
builds down
```

And the OCI image:
```
builds containerize                # produces polyglot.tar.gz
```
