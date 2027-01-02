# SigmaOS-init-openrc — Component Guide

OpenRC adapter for the SigmaOS init-freedom family: systemd-style units in,
`openrc-run` service scripts and runlevel memberships out.

## Architecture

- `src/lib.rs` — pure mechanism: unit parsing, OpenRC translation,
  atomic script/link writes, and runlevel enable-state queries. Typed
  errors (`InitOpenrcError`), zero third-party dependencies.
- `src/main.rs` — policy/CLI layer: `convert`, `enable`, `disable`,
  `is-enabled`, plus the standalone `render-script`, `validate`, and
  `default-runlevel` commands.

## Translation rules

| Unit field | OpenRC emission |
|------------|-----------------|
| `Description=` | `description="…"` |
| `ExecStart=` | `command="…"` plus `command_args="…"` with per-argument shell quoting |
| `User=` | `command_user='…'` |
| `WorkingDirectory=` | `directory='…'` |
| `Restart=` (not `no`) | `supervisor=supervise-daemon` |
| `Restart=no` | `command_background=true` plus a `/run/<svc>.pid` pidfile |
| `Environment=` | `export KEY='VALUE'` lines |
| `After=` | `depend() { need … }` (`network.target` maps to `net`) |
| `WantedBy=` | `runlevels/<mapped-runlevel>/<service>` membership links |

Target mapping: `multi-user`, `graphical`, and `default` targets enable in
the `default` runlevel; `network`, `network-online`, `boot`, and `sysinit`
targets enable in the `boot` runlevel; any other validated target keeps a
stem-derived runlevel.

## Enable-state semantics

`enable`/`disable`/`is-enabled` operate on runlevel membership symlinks
(`<state>/<runlevel>/<service>` → `/etc/init.d/<service>`), written
atomically through a temporary symlink plus rename, and skipped under
`--dry-run`. `is-enabled` exits nonzero when the unit is not enabled, so
maintainer scripts can gate on it directly.

## Packaging

`scripts/build-deb.sh` produces `sigmaos-init-openrc` `.deb` payloads with
pinned `SOURCE_DATE_EPOCH`, normalized permissions and mtimes, generated
manpages, and a `.buildinfo` record. `debian/tests/{control,smoke}` carry
the DEP-8 contract exercised locally by `tests/dep8_smoke.sh`.

## Verification

See the fleet verification gate in `AGENTS.md`; the reproducibility proof
lives in `tests/reproducible-deb.sh`.
