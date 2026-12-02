# python-pinned

Shows how to mix nixpkgs channels: tools (`uv`, `ruff`) track `nixos-unstable`, but
`python311` is pulled from `nixos-24.05` for reproducibility of the interpreter.

## Try it

```
cd examples/python-pinned
builds list
```

Expected output:
```
inputs:
  stable     nixpkgs=nixos-24.05

  uv         *  (nixpkgs)
  ruff       *  (nixpkgs)
  python311  *  (stable)
```

Then:
```
builds run -- python3 --version
builds paths                       # python311 outPath comes from 24.05
```

### Upgrading just the pinned input

```
builds upgrade python311           # equivalent to `nix flake update stable`
# Other packages are untouched; `builds upgrade` without args updates everything.
```
