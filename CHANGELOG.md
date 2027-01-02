# Changelog

## Unreleased

### Added

- systemd-style unit parser, OpenRC service-script translator
  (`/etc/init.d/` script plus runlevel membership links), atomic
  runlevel enable-state management with `enable`/`disable`/`is-enabled`
  CLI, `--json` and `--dry-run` modes, and `-V/--version` handling before
  subcommand dispatch (2027-01-02)
- AAA test suite: 9 library tests and 6 CLI contract tests covering happy
  paths plus malformed-unit, bad `Restart=`, traversal-shaped service and
  runlevel names, missing `ExecStart`, dry-run, and enable-state failure paths
- overlay packaging parity: deterministic `SOURCE_DATE_EPOCH`, clamped staged
  mtimes, lintian-oriented manpage and permission normalization, and a
  `.buildinfo` record per build
- DEP-8 autopkgtest metadata (`debian/tests/control` + offline
  `debian/tests/smoke`) plus CI gates running it and the byte-identical
  double-build reproducibility check
- replace stub with OpenRC service script renderer and validator (2026-12-19, `1c73654`)
- Add CONTRIBUTING.md (2026-12-02, `af24bd8`)
- Add SECURITY.md (2026-12-02, `890a3ed`)
- Add docs directory (2026-12-02, `1181917`)
- Add CHANGELOG.md (2026-12-02, `ab8d3f4`)
- Add shell CI workflow (2026-11-30, `9be5daa`)
- Add missing component files (2026-11-30, `1d72b7e`)
- add tools-sigmaos.sh interconnect tool (2026-11-29, `5421ed8`)
- Implement SigmaOS-init-openrc init system component (2026-11-29, `12c379d`)

### Changed

- add set -u and guard positional args (2026-12-07, `7132f8c`)
- Update COMPONENT.toml with detailed metadata (2026-11-29, `a65f009`)
