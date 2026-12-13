# Development roadmap

Draft milestones; no release published. Scope may change after hardware tests.

| Version | Milestone | Outcome |
| --- | --- | --- |
| 0.1.0 | Foundation | CLI, profiles, capability checks, authorized SSH/ADB, basic read-only probes, JSON and tests |
| 0.2.0 | Android Rescue | Android diagnostics, logs, package inventory, USB OTG feasibility and accessible file backup |
| 0.3.0 | Windows Rescue | Read-only PowerShell probes for services, events, storage and integrity |
| 0.4.0 | Linux Rescue | systemd, storage, package and network diagnostics |
| 0.5.0 | Diagnostic Engine | Versioned rules, evidence correlation and explainable findings |
| 0.6.0 | Recovery Engine | Reviewable plans, approval, verification and supported rollback |
| 0.7.0 | Data Rescue | Resumable transfers, checksums and backup manifests |
| 0.8.0 | Rescue Workstation | Mobile-friendly TUI, session history and reports |
| 0.9.0 | Extensibility | Reviewed rule packs and scoped plugin API |
| 1.0.0 | Stable Release | Compatibility matrix, documentation, security review and real-device acceptance |
| 2.x | Beyond the OS | Research a separate bootable PC recovery environment |

## Foundation work packages

1. Decide license, workspace structure and minimum Android/Termux versions.
2. CLI skeleton, doctor, profile validation, JSON and exit-code contract.
3. Process runner, capability checks and mock tests.
4. Authenticated SSH/ADB connection checks and explicit device selection.
5. Basic platform identification and read-only diagnostics.
6. Real-device setup and testing on ARM64 Termux, Windows, Linux and authorized Android targets.
7. CI, security checks and reproducible build instructions.

Release gate: no unsupported hardware claims, no automatic repair without explicit approval, sensitive reports kept private, no release tag before tests are verified. The RC acceptance checklist is in [acceptance.md](acceptance.md).
