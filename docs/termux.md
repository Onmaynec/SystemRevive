# Termux alpha quick start

This is source-only alpha software. Hardware compatibility has not been verified. Install Termux from a supported distribution.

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

The reports contain basic remote evidence (including device model, OS version, and storage output); do not share blindly. No reports are uploaded or persisted by the tool. No repairs, USB OTG, fastboot, automatic discovery, or TUI yet. Both commands report probe availability, not overall system health.

Exit codes: 0 all requested probes succeeded; 1 invalid config or target; 2 at least one unavailable probe (also clap usage errors); 130 cancelled. --json produces compact JSON for runtime reports, not clap usage errors or cancellation. Default output is pretty JSON for this alpha. Doctor checks both tools; missing either is reported even if only one transport is needed.
