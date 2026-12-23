# SigmaOS-init-openrc

openrc init system component for SigmaOS.

## Purpose

Provides openrc-based service management for SigmaOS system components. The installer can select this init system during setup.

## Features

- **Service management** — Start/stop SigmaOS services via openrc
- **Runlevel/target integration** — Proper boot sequence integration
- **Snapshot automation** — Scheduled Btrfs snapshot creation
- **Profile management** — System profile application at boot

## Components

- `sigmaos-profile` — Profile management service
- `sigmaos-snapshot` — Btrfs snapshot service

## Usage

Selected during installation via the TUI. Services are managed through the native openrc interface.

## What's next

- Declared next milestone: Integration with system profile
- Regression-watch: keep parity audits green, respond to fleet issues, and document behavior changes in `wiki/`.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

- [SigmaOS-system-profile](https://github.com/AaryanSinghChauhan09/SigmaOS-system-profile) — Declarative configuration
- [SigmaOS-btrfs-subvols](https://github.com/AaryanSinghChauhan09/SigmaOS-btrfs-subvols) — Snapshot management
- [SigmaOS-live-installer](https://github.com/AaryanSinghChauhan09/SigmaOS-live-installer) — Installation wizard
