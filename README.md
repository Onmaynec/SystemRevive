# SystemRevive

**Diagnose. Repair. Revive.**

An open-source system diagnostics and recovery platform designed for Android / Termux as a portable technical workstation.

> Status: v0.1.0-rc.1 release candidate (source; not yet released). Source code is available; builds and real-device tests must be verified before release. Features in the planned section are not all implemented.

## Vision

Use an Android phone to diagnose and maintain authorized Windows, Linux and Android devices over existing, authenticated connections. SystemRevive aims to turn collected evidence into understandable findings and reviewable recovery plans, rather than merely wrap shell commands.

## Planned capabilities

- Device inventory and connection management (SSH and ADB).
- Read-only diagnostics, structured evidence and explainable findings.
- Explicitly approved recovery plans, verification and supported rollback.
- Resumable file rescue and integrity verification.
- Local-first reports, session history and a mobile-friendly terminal interface.
- Extensible platform adapters and diagnostic rules.

## Proposed first milestone

**v0.1.0 — Foundation:** a Rust CLI with local device profiles, transport capability checks, authenticated SSH and wireless ADB, initial read-only diagnostics, JSON output and automated tests.

No root is assumed on the controlling phone. Target privileges depend on the operation. ADB authorization and SSH access must already be available or configured by the device owner. Offline or unbootable computers require a separate recovery environment; USB OTG and fastboot are hardware-dependent and not guaranteed.

## Design documents

- [Architecture and scope](docs/architecture.md)
- [Development roadmap](docs/roadmap.md)

## Safety

Only operate on systems you own or have explicit permission to administer. Diagnostics are read-only by default. Repairs must be previewed and explicitly approved. The project will not bypass device authentication or bootloader locks.

## License

Proposed: MIT. Final license selection is pending.


## Alpha quick start

See [Termux setup](docs/termux.md) and [changelog](CHANGELOG.md). Current commands: doctor, devices, check, diagnose, discover-adb, profile, android-packages, android-logs, android-app, android-app-plan, android-capabilities, windows-events, windows-plan, linux-events, linux-packages, linux-plan, rules, plan, backup, backup-verify, recovery-preview, recovery-apply and tui. Diagnostics remain read-only. Alpha.9 adds one explicitly approved Android force-stop operation; it does not establish overall health or guarantee repair.

Alpha.8 adds [single-file data rescue](docs/data-rescue.md) for Linux SSH and Android ADB. Windows file rescue, recursive backups, restore and resume are not implemented.

See [Recovery Execution](docs/recovery.md) for the first restricted write operation and safety requirements.

Launch the [interactive workstation](docs/workstation.md) with `systemrevive tui` in an interactive terminal.

See [RC acceptance checklist](docs/acceptance.md) and [Termux installation](docs/installation.md). Do not treat this candidate as stable before completing the release gates.
