# Changelog

## 0.1.0-rc.2 — Quality & Compatibility (unreleased)

- Commit the actual RC.1 CI-generated Cargo.lock (112 packages; only the workspace package version changes); require locked metadata, tests and release builds.
- Add Android ARM64 cross-target type checking, isolated installer lifecycle checks and RustSec dependency audit workflow.
- Accept successful empty Android package inventory/crash logs; reject malformed package inventory and ambiguous installed state in recovery preflight.
- Accept upper/lowercase workstation shortcuts and constrain report scroll to displayed content.
- RC.1 CI passed 39 tests. RC.2 checks and manual device acceptance pending.

## 0.1.0-rc.1 — Foundation Stabilization (unreleased)

- Harden SSH invocation: no local commands, password prompts or automatic host key updates.
- Reject non-regular/symlink profile files; prevent stale result export after new TUI jobs and improve compact hints.
- Record aborted recovery intent when journal directory sync fails; serialize reports before creating outputs.
- Add dedicated unprivileged Termux install/uninstall scripts, srv alias and local acceptance script.
- Add lock generation/artifact to CI and use locked builds/tests. Committing the generated lockfile is a release gate.
- Alpha.10 CI passed; real-device acceptance remains pending.

## 0.1.0-alpha.10 — Interactive Terminal Workstation (unreleased)

- Add Ratatui/Crossterm interactive device selection, connection checks, diagnostics and advisory plans.
- Run read-only jobs asynchronously with cancellation and display assessment coverage, warnings and escaped JSON evidence.
- Add local backup verification, bounded JSON/JSONL viewers and no-overwrite report export.
- Add terminal restoration guard, small-screen fallback and rendering tests. Recovery execution, profile changes and backup creation remain CLI-only.
- Alpha.9 CI passed. New UI and actual Termux behavior remain pending.

## 0.1.0-alpha.9 — Recovery Execution Engine (unreleased)

- Add read-only preview and explicit confirmation for one allowlisted operation: force-stop a verified third-party Android app for active user 0.
- Bind confirmation to reported hardware serial, configured ADB serial, device ID, package, version and stopped state; repeat preflight before dispatch.
- Require a new private JSONL journal with durable approval and dispatch records, and verify reported stopped state afterward.
- Distinguish verified stopped state, inconclusive verification and unknown execution outcome; never automatically retry or claim fault resolution.
- Add parser and mock ADB tests for preview, invalid confirmation, existing journal and verified state. Alpha.8 CI passed; actual device testing deferred.

## 0.1.0-alpha.8 — Data Rescue Foundation (unreleased)

- Add single-file binary rescue from explicitly selected Linux SSH or Android ADB targets into a new private local directory.
- Stream with bounded memory, per-command timeout and configurable 1–1024 MiB limit (default 64 MiB).
- Verify remote SHA-256 before and after transfer, streamed checksum and stored payload; write completion manifest only after checks match.
- Add offline backup-verify and mock SSH integration tests for corruption, source mismatch and no-overwrite behavior.
- No resume, recursive copies, Windows transfer, metadata preservation or restore yet. Alpha.7 CI passed; manual tests deferred.

## 0.1.0-alpha.7 — Unified Diagnostic Engine (unreleased)

- Consolidate ten platform rules in a typed, versioned catalog with shared evidence evaluation and warning representation.
- Distinguish triggered, not triggered, unknown, not applicable and not requested rules; track expected, available, missing and conditional probes.
- Add rules and cross-platform advisory plan commands. Preserve legacy platform plan commands.
- Diagnostic exit code 2 now includes incomplete rule evidence, even if subprocesses exited successfully. Warnings alone do not fail the command.
- Add unit coverage for missing, duplicate and conditional evidence. Alpha.6 CI passed; real devices remain pending.

## 0.1.0-alpha.6 — Linux Rescue Foundation (unreleased)

- Add dedicated Linux collectors for OS, kernel, uptime, memory, load, root filesystem blocks and inodes, interface count and init system.
- Collect failed systemd units only when systemd is PID 1; distinguish a valid empty result from command failure.
- Add bounded opt-in journal metadata, package-tool detection and advisory-only recovery plans.
- Add Linux warning rules and parser validation, including overflow-safe memory ratios.
- Add unit tests; alpha.5 CI passed. Manual target testing remains deferred.

## 0.1.0-alpha.5 — Windows Rescue Foundation (unreleased)

- Add Windows-specific structured OS, memory, system volume, selected services and servicing reboot marker collectors.
- Add bounded opt-in System event summaries (last 24 hours, up to 50 critical/error records, no messages).
- Add advisory-only Windows recovery plans and evidence-based utilization/reboot warnings.
- Validate Windows JSON responses, use UTF-8 PowerShell output, retain strict SSH host verification.
- Add parser and findings tests. Alpha.4 Linux CI passed; alpha.5 CI and real devices remain pending.

## 0.1.0-alpha.4 — Android Application & Recovery Toolkit (unreleased)

- Repair alpha.3 compiler error (corrupted diagnostics test module, CI E0762).
- Add explicit per-package inspection with version metadata and requested permission declarations; runtime grants are not inferred.
- Add advisory-only recovery plans for verified third-party packages, no device mutations.
- Add read-only capability checks, with package names omitted from capability output.
- Strict package name validation, bounded subprocess output, and minimal selected metadata.
- Extend unit and mocked ADB integration coverage. Real-device validation remains pending.

## 0.1.0-alpha.3 — Android Rescue Foundation (unreleased)

- Add read-only Android battery, memory and verified boot state probes.
- Add deterministic low-battery, elevated-temperature and high-storage-utilization findings; thresholds are advisory, not a complete health verdict.
- Add explicit third-party package inventory and bounded crash-buffer log collection; both may contain sensitive information.
- Harden Windows PowerShell invocation with UTF-16LE encoded fixed scripts; fail on PowerShell errors.
- Prevent profile edits from exceeding the load size limit and simplify terminal escaping.
- Add parser, findings and mocked ADB integration coverage.
- Alpha.2 Linux CI passed. Alpha.3 and actual remote devices require validation.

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
