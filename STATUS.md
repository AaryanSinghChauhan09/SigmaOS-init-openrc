# SigmaOS-init-openrc — Status, Connections & AI Agent Rules

> **Last Inspected:** 2027-01-02 · **License:** `GPL-3.0-or-later` · **Maturity:** `Implemented`

## 1. Current Working Status

- **Description:** OpenRC service-script generator, unit translator, and runlevel enable-state manager for SigmaOS
- **Category / Domain:** `init` (Init & Service Supervision)
- **Primary Language:** `Rust` · **Source Files:** 2 · **Dedicated Test Files:** 2 (library + CLI)
- **Rust Safety Guard (`#![forbid(unsafe_code)]`):** Yes · **Dependencies:** none (offline gate set)

## 2. Connections

- **Provides:** `init-openrc`, `unit-to-openrc-translation`, `openrc-runlevel-links`
- **Depends On:** none declared

## 3. AI Agent Rules & Competitor Parity

- Read `.agents/skills/sigmaos-init-openrc-maintenance/SKILL.md` and `skills/sigmaos-init-openrc-maintenance/SKILL.md` before making changes.
- **Comparable Open-Source OS Benchmarks:** OpenRC runlevel memberships and `openrc-run` script format, systemd unit enable-state helpers, runit/s6 supervision layouts.
- Follow SigmaOS engineering standards: no stubs, SigmaOS identity only, single `main` branch, zero hardcoded secrets, AAA + FIRST tests.

## 4. Verification Evidence (2027-01-02)

- `cargo fmt --all -- --check`, `cargo clippy --offline --all-targets --all-features -- -D warnings`, `cargo build --offline`, `cargo test --offline` (8 library + 6 CLI tests) — all pass.
- `tests/dep8_smoke.sh` runs the shipped DEP-8 smoke against the release binary; `tests/reproducible-deb.sh` proves byte-identical `.deb` double builds with a matching `.buildinfo` record.

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `Implemented`
- **Next milestone:** Wire OpenRC runlevel membership into the SigmaOS init-freedom CI matrix alongside systemd/runit/s6 adapters
- **Test evidence:** see section 4 above
- Extend the translator with `ExecStop`/`ExecReload` handling and `rc.conf` service-variable emission.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->
