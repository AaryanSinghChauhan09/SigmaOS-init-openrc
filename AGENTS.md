# AGENTS — SigmaOS-init-openrc

openrc init system component for SigmaOS.

Automated agents working on this component must:
- Maintain compatibility with openrc service management.
- Keep all documentation SigmaOS-native.
- Keep `COMPONENT.toml`, `README.md` (`## See Also`), and `tools-sigmaos.sh` up to date.

## Build & Test

```sh
# Test service scripts
openrc --version
# Validate service files
rc-service --list
rc-update show
```

## Rules

- GPL-3.0-or-later license.
- No hardcoded secrets.
- Component manifest: `COMPONENT.toml`.
