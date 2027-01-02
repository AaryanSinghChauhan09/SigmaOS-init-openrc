# SigmaOS-init-openrc

OpenRC service-script generator, unit translator, and runlevel enable-state manager for SigmaOS.

**Status:** Implemented · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `init-openrc`, `unit-to-openrc-translation`, `openrc-runlevel-links`
- **Depends on:** none declared
- **Test evidence:** 9 library AAA tests + 6 CLI contract tests; clippy/fmt clean; DEP-8 smoke and reproducible `.deb` double-build tests pass
- **Next milestone:** init-freedom CI matrix coverage alongside systemd/runit/s6 adapters

## Overview

SigmaOS ships more than one supervision model. This component owns the
OpenRC side: it converts systemd-style unit files into `openrc-run`
service scripts, records runlevel memberships, and keeps enable-state
bookkeeping that maintainer scripts can call during install, upgrade,
and purge.

## Features

- **Unit translation** — `openrc-run` script with foreground command,
  credential and directory policy, supervision or background/pidfile
  policy derived from `Restart=`, environment exports, and a `depend()`
  block translated from `After=` ordering.
- **Runlevel enable-state** — atomic runlevel membership symlinks with
  `enable`/`disable`/`is-enabled`, traversal-safe identities, and
  idempotent no-op reporting.
- **Scripting parity** — `--json`, `--dry-run`, help/version handled
  before subcommand dispatch; usage errors exit 2.

## Usage

```sh
sigmaos-init-openrc convert --unit sigma-agent.service --out /etc
sigmaos-init-openrc enable --unit sigma-agent.service --target multi-user.target
sigmaos-init-openrc is-enabled --unit sigma-agent.service --target multi-user.target
sigmaos-init-openrc render-script sigma-demo /usr/bin/sigma-demo 'Demo service'
```

## Verification

```sh
cargo fmt --all -- --check
cargo clippy --offline --all-targets --all-features -- -D warnings
cargo build --offline
cargo test --offline
bash tests/dep8_smoke.sh
bash tests/reproducible-deb.sh
```

## See Also

- [SigmaOS-init-systemd](https://github.com/AaryanSinghChauhan09/SigmaOS-init-systemd) — systemd adapter
- [SigmaOS-init-runit](https://github.com/AaryanSinghChauhan09/SigmaOS-init-runit) — runit adapter
- [SigmaOS-init-s6](https://github.com/AaryanSinghChauhan09/SigmaOS-init-s6) — s6 adapter
- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet registry

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-init-openrc)
- [Component guide](init-openrc_Wiki.md)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
