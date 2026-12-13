# Termux alpha quick start

This is source-only alpha software. Alpha.1 local build and seven unit tests passed on a real ARM64 Termux device. Alpha.2 Linux CI passed. Alpha.3 and remote connections still require acceptance. Install Termux from a supported distribution.

```sh
pkg update
pkg install git rust openssh android-tools
git clone https://github.com/Onmaynec/SystemRevive.git
cd SystemRevive
cargo build --release
cp examples/devices.toml devices.toml
./target/release/systemrevive doctor
./target/release/systemrevive devices
```

Edit devices.toml with your authorized targets. SSH requires a preconfigured key (or agent) and known host key: establish trust independently and verify the server fingerprint before recording it. The alpha ignores SSH config files, does not prompt for passwords and supports simple hostnames/IPv4 only. For Android, pair/connect using the installed adb utility and the target's wireless debugging UI, then set the exact serial from adb devices. The controller must be able to reach the target.

```sh
./target/release/systemrevive check linux
./target/release/systemrevive diagnose linux --json
./target/release/systemrevive diagnose phone
```

The reports contain basic remote evidence (including device model, OS version, and storage output); do not share blindly. No reports are uploaded. Optional --output creates a new local JSON report (never overwrites). No repairs, USB OTG, fastboot, network discovery, or TUI yet. Both commands report probe availability, not overall system health.

Exit codes: 0 all requested probes succeeded; 1 invalid config or target; 2 at least one unavailable probe (also clap usage errors); 130 cancelled. --json produces compact JSON for runtime reports, not clap usage errors or cancellation. Default output is human-readable with terminal controls escaped. Doctor checks both tools; missing either is reported even if only one transport is needed.

## Alpha.2 commands

```sh
systemrevive discover-adb
systemrevive profile validate
systemrevive profile add-adb test-phone SERIAL
systemrevive profile add-ssh test-pc linux 192.168.1.10 operator
systemrevive profile remove test-phone
systemrevive diagnose test-pc --timeout 30 --output report.json
```

Use the actual binary path or install it first. Profile edits rewrite TOML (comments are not preserved); existing IDs are rejected and edits cooperate via a sibling .lock file. If a crash leaves a lock, verify no writer is running before manually removing it. ADB inventory lists known targets only; it neither pairs nor scans. Errors are classified heuristically from English tool output; unknown errors retain a generic code. Timeout applies per subprocess, not the full diagnostic session. Reports may contain sensitive system information. Keep them in private storage.

## Alpha.3 Android rescue

Use an authorized ADB device and the exact serial shown by discover-adb. These commands never pair, change settings, clear logs, uninstall apps or repair devices.

```sh
systemrevive diagnose phone
systemrevive android-packages phone --json
systemrevive android-logs phone --output crash.json
```

The first command adds battery, memory and verified-boot evidence, plus advisory findings for low battery, reported temperature and /data usage when parsed successfully. Missing/malformed evidence is not proof of health. The package command lists third-party packages (not permissions or app data); crash logs are limited to the last 100 crash-buffer entries and 64 KiB per subprocess stream. Empty logs can be reported unavailable in this alpha. Package and log collection is explicit opt-in and reports can contain personal information or secrets; review before sharing. Findings are additive in schema v1, warning findings alone do not change the probe-availability exit code. Windows probes use fixed encoded PowerShell scripts; real Windows SSH shell variants remain untested.

## Alpha.4 application toolkit

```sh
systemrevive android-capabilities phone
systemrevive android-app phone com.example.app --json
systemrevive android-app-plan phone com.example.app
```

Use an actual installed package name. App inspection shows selected version metadata and declared requested permissions, not effective grants; unsupported dumpsys layouts may omit fields. The app plan checks exact third-party inventory membership and provides advice only; it never runs force-stop or clears data. Capability checks do not imply root/write access. No manual device tests were performed for alpha.2–alpha.4 yet.

## Alpha.5 Windows rescue

Use an authorized Windows SSH profile, a reachable OpenSSH server, an independently verified host key and configured key authentication. Windows PowerShell 5.1 with CIM cmdlets is expected. No administrator elevation is requested by the application. Access-denied or malformed results are unavailable, not healthy.

```sh
systemrevive diagnose windows --json
systemrevive windows-events windows --output events.json
systemrevive windows-plan windows
```

The default diagnostic collects OS/build, physical memory, the actual system volume, selected service states and two servicing reboot registry markers. Stopped services are not automatically failures (some are demand-start). The explicit event command returns up to 50 critical/error System events from the preceding 24 hours, without event messages; this is not a total count or full history. Reports can contain sensitive details. Plans are advice only: no repair, reboot, deletion, DISM, SFC, or service restart is executed. Windows evidence contracts changed from alpha.4 raw strings to validated JSON strings; schema v1 remains experimental. Actual Windows SSH compatibility is pending.

## Alpha.6 Linux rescue

Use an authorized Linux SSH profile with verified host key and configured key authentication.

```sh
systemrevive diagnose linux --json
systemrevive linux-events linux --output linux-events.json
systemrevive linux-packages linux
systemrevive linux-plan linux
```

Default diagnosis uses standard Linux /proc files, df and /etc/os-release; no root escalation. Missing or unsupported data is unavailable. Network evidence is only interface count including loopback, not connectivity or route analysis. Failed systemd units are collected only when PID 1 is systemd. Event metadata is limited to 50 journal entries of priorities 0–3 within 24 hours visible to the authenticated account; permissions and journalctl versions vary, and no entries does not prove absence of errors. No event messages are included. Package detection lists installed management tools, not package database integrity. Advisory plans perform no changes. Thresholds: root blocks/inodes >=90%, memory utilization based on MemAvailable >=95%, any failed systemd unit. Real devices remain untested.

## Alpha.7 unified diagnostics

```sh
systemrevive rules --json
systemrevive diagnose phone --output assessment.json
systemrevive plan linux --json
```

The built-in rule catalog contains ten advisory warning rules and version 1. Reports add assessment, platform, coverage, rule outcomes and verdict; existing findings and probes are retained. A check evaluates connection evidence only. A diagnostic tracks expected probes, including those not run after connection failure. Rules distinguish triggered, not_triggered, unknown, not_applicable, not_requested. Missing or malformed rule evidence is unknown, not a pass; exit 2 denotes incomplete diagnostic evidence. Non-systemd Linux skips the failed-unit rule; unknown init leaves it conditional/unknown. Coverage is limited to implemented collectors; it does not mean every possible system fault was checked. Plan is always non-executable, no target state is changed. Only built-in rules are supported, not external rule packs. Rule evaluation uses existing parsers and does not verify authenticity beyond transport guarantees.

## Alpha.8 data rescue

See [Data Rescue](data-rescue.md). Use a new destination directory in the private Termux home and explicit readable file path. Actual Linux/ADB transfers still require real-device acceptance. Do not run the examples against placeholder profiles.

## Alpha.9 recovery

See [Recovery execution](recovery.md). Manual validation is pending. Do not execute against an important app until the preview and mock/real-device acceptance have been reviewed.

## Alpha.10 interactive workstation

Run `./target/release/systemrevive tui` in Termux. See [keyboard controls](workstation.md). Manual device acceptance remains deferred.

## RC stabilization

See [installation](installation.md) and [acceptance](acceptance.md). Manual tests remain deferred until the owner chooses to run the complete checklist.

## RC.2 quality and compatibility

The dependency lockfile is now committed; use cargo build --release --locked and cargo test --workspace --locked. Successful empty Android package inventories and crash buffers are valid command responses, not proof of a healthy device. See [acceptance](acceptance.md).
