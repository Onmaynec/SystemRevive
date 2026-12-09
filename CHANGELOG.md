# Changelog

## 0.1.0-alpha.2 — Transport & Diagnostics Hardening (unreleased)

- Add typed subprocess errors, best-effort SSH/ADB error classification and per-process timeout (1–120 seconds).
- Add local ADB inventory and validated profile add/remove/validate commands with cooperative locking and atomic replacement.
- Expand read-only Android and Linux probes; add Windows disk/memory probes.
- Human-readable escaped output, optional JSON export with no overwrite, additive JSON error codes.
- CI and real-device remote transport acceptance remain release gates.

## 0.1.0-alpha.1 — Foundation prototype (unreleased)

- Rust workspace and CLI with doctor, devices, check and diagnose.
- TOML profiles and explicit target selection.
- SSH with strict host-key checking and authorized ADB transport.
- Fixed read-only identity and basic system probes.
- Versioned JSON, bounded process output and timeout, cancellation.
- Unit tests and Termux setup instructions.
- No release or hardware compatibility claim; CI and real-device validation pending.
