# Architecture proposal

Status: draft, pending owner review and real-device tests.

## Scope

Android ARM64 / Termux is the primary controller. Windows and Linux targets use authenticated SSH; Android targets use authorized wireless ADB. Linux desktop is a secondary development and testing controller. Root on the controller is not assumed. USB OTG, fastboot and bootable PC recovery are later feasibility tracks, not guaranteed capabilities.

## Proposed stack

Rust Cargo workspace, clap, serde, Tokio for bounded asynchronous work, TOML profiles. SQLite for later session history; Ratatui for a later TUI. Initial transport adapters invoke installed OpenSSH and ADB without a local shell. Use explicit argument arrays and fixed remote command templates; never interpolate untrusted input. Retain SSH host-key verification and user-authorized ADB pairing; credentials stay with platform tools.

## Components

- CLI: argument parsing, JSON/text output and exit codes.
- Core: device identity, capabilities, sessions and structured errors.
- Transport: SSH/ADB, cancellation, bounded output and timeouts.
- Diagnostics: read-only probes, normalized evidence and deterministic rules.
- Recovery (later): planning, approval, execution, verification and supported rollback.
- Storage (later): reports, session history and backup manifests.

Start as logical modules; split crates where boundaries justify the overhead.

## Data contracts

Versioned JSON with device ID, platform, transport, capabilities, probe ID, timestamp, status (ok, warning, failed, unavailable), evidence references, finding ID, severity, confidence and suggested next step. Unknown or denied access must never appear healthy. Reports omit secrets and minimize personal information.

Proposed SystemRevive Rules format: version, platform, required capabilities, typed predicates, evidence references and remediation references. No arbitrary commands embedded in downloaded rules. Initial rules are built in and reviewed.

## Safety

- Explicit target selection and authorization; no authentication or bootloader bypass.
- Read-only by default; verify host identity.
- Repair plans bind to target identity and evidence, revalidate before use, and require explicit approval.
- Destructive operations disabled by default; backup and rollback only where supported.
- Bound time, output and concurrency; provide cancellation, audit records and secret redaction.
- No plaintext password storage or exposed services by default.

## Foundation acceptance

Linux CI and build/run on real ARM64 Termux. Verify authenticated SSH and wireless ADB with authorized devices. Test timeouts, missing tools, unauthorized devices, changed host keys, malformed output and cancellation. Document schema version, stable exit codes, setup and limitations. No automated repair in v0.1.0.
