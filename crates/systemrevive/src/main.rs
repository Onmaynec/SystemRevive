mod android;
mod apps;
mod data;
mod diagnostics;
mod engine;
mod linux;
mod profile;
mod recovery;
mod runner;
mod windows;
mod workstation;

use clap::{Parser, Subcommand, ValueEnum};
use profile::{Device, Platform, Profiles};
use serde_json::{json, Value};
use std::{path::{Path, PathBuf}, process::ExitCode, io::Write};

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[arg(long, global = true, default_value = "devices.toml")]
    config: PathBuf,
    #[arg(long, global = true)]
    json: bool,
    /// Timeout per subprocess, in seconds.
    #[arg(long, global = true, default_value_t = 15, value_parser = clap::value_parser!(u64).range(1..=120))]
    timeout: u64,
    #[command(subcommand)]
    command: Action,
}

#[derive(Clone, Copy, ValueEnum)]
enum SshPlatform { Linux, Windows }

#[derive(Subcommand)]
enum ProfileAction {
    Validate,
    AddSsh { id: String, #[arg(value_enum)] platform: SshPlatform, host: String, user: String, #[arg(long, default_value_t = 22)] port: u16 },
    AddAdb { id: String, serial: String },
    Remove { id: String },
}

#[derive(Subcommand)]
enum Action {
    /// Open the interactive, read-only terminal workstation.
    Tui,
    /// Check local dependencies without connecting.
    Doctor,
    /// List configured device IDs.
    Devices,
    /// List devices already known to local ADB (no network scan).
    DiscoverAdb,
    /// Manage local configuration.
    Profile { #[command(subcommand)] action: ProfileAction },
    /// Check an explicitly selected, already authorized target.
    Check { id: String },
    /// Collect read-only evidence and optionally save a new JSON report.
    Diagnose { id: String, #[arg(long)] output: Option<PathBuf> },
    /// List third-party packages on an authorized Android target (sensitive).
    AndroidPackages { id: String, #[arg(long)] output: Option<PathBuf> },
    /// Read the last 100 crash-buffer log entries (may contain sensitive data).
    AndroidLogs { id: String, #[arg(long)] output: Option<PathBuf> },
    /// Inspect one Android package, including requested permissions.
    AndroidApp { id: String, package: String, #[arg(long)] output: Option<PathBuf> },
    /// Generate a read-only advisory recovery plan for a third-party app.
    AndroidAppPlan { id: String, package: String, #[arg(long)] output: Option<PathBuf> },
    /// Check basic Android transport capabilities without exposing package names.
    AndroidCapabilities { id: String },
    /// Read a bounded summary of critical/error Windows System events (sensitive).
    WindowsEvents { id: String, #[arg(long)] output: Option<PathBuf> },
    /// Generate a read-only Windows recovery advisory from fresh evidence.
    WindowsPlan { id: String, #[arg(long)] output: Option<PathBuf> },
    /// Read bounded Linux system journal metadata (sensitive).
    LinuxEvents { id: String, #[arg(long)] output: Option<PathBuf> },
    /// Detect installed Linux package management tools without modifying packages.
    LinuxPackages { id: String, #[arg(long)] output: Option<PathBuf> },
    /// Generate a read-only Linux recovery advisory from fresh evidence.
    LinuxPlan { id: String, #[arg(long)] output: Option<PathBuf> },
    /// List the built-in diagnostic rules without connecting to a device.
    Rules,
    /// Generate a cross-platform advisory from fresh diagnostic evidence.
    Plan { id: String, #[arg(long)] output: Option<PathBuf> },
    /// Rescue one regular file to a new local backup directory (Linux SSH or Android ADB).
    Backup { id: String, source: String, destination: PathBuf,
        #[arg(long, default_value_t=64, value_parser=clap::value_parser!(u64).range(1..=1024))] max_mib: u64 },
    /// Verify a completed local backup without connecting to a device.
    BackupVerify { directory: PathBuf },
    /// Preview a force-stop of a verified third-party Android app (read-only).
    RecoveryPreview { id: String, package: String },
    /// Execute a reviewed Android force-stop with explicit confirmation and a new journal.
    RecoveryApply { id: String, package: String, #[arg(long)] confirm: String, #[arg(long)] journal: PathBuf },
}

fn add(p: &mut Profiles, id: &str, device: Device) -> Result<(), String> {
    if p.devices.contains_key(id) { return Err("device ID already exists".into()); }
    p.devices.insert(id.into(), device);
    Ok(())
}

fn save_report(path: &Path, value: &Value) -> Result<(), String> {
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    { use std::os::unix::fs::OpenOptionsExt; opts.mode(0o600); }
    let mut f = opts.open(path).map_err(|_| "cannot create report (existing files are never overwritten)")?;
    let bytes = serde_json::to_vec_pretty(value).map_err(|_| "cannot serialize report")?;
    f.write_all(&bytes).and_then(|_| f.write_all(b"\n")).and_then(|_| f.sync_all())
        .map_err(|_| "report write failed; file may be incomplete".into())
}

async fn execute(cli: &Cli) -> Result<(Value, bool), String> {
    match &cli.command {
        Action::Tui => return Err("TUI must be started from an interactive terminal".into()),
        Action::BackupVerify { directory } => {
            let manifest=data::verify(directory).await?;
            return Ok((json!({"schema_version":1,"backup":manifest,"status":"verified_local_integrity","sensitive":true}),true));
        }
        Action::Rules => return Ok((json!({"schema_version":1,"rule_set_version":1,"rules":engine::RULES}),true)),
        Action::Doctor => {
            let probes = diagnostics::doctor(cli.timeout).await;
            let ok = probes.iter().all(|p| p.status == "ok");
            return Ok((json!({"schema_version":1,"probes":probes}), ok));
        }
        Action::DiscoverAdb => {
            return match diagnostics::discover(cli.timeout).await {
                Ok(devices) => Ok((json!({"schema_version":1,"adb_devices":devices}), true)),
                Err(e) => Ok((json!({"schema_version":1,"error":e.message,"error_code":e.code}), false)),
            };
        }
        Action::Profile { action } => {
            let path = &cli.config;
            match action {
                ProfileAction::Validate => { Profiles::load(path)?; }
                ProfileAction::AddSsh { id, platform, host, user, port } => {
                    let platform = match platform { SshPlatform::Linux => Platform::Linux, SshPlatform::Windows => Platform::Windows };
                    Profiles::edit(path, |p| add(p, id, Device::Ssh { platform, host: host.clone(), user: user.clone(), port: *port }))?;
                }
                ProfileAction::AddAdb { id, serial } => Profiles::edit(path, |p| add(p, id, Device::Adb { serial: serial.clone() }))?,
                ProfileAction::Remove { id } => Profiles::edit(path, |p| p.devices.remove(id).map(|_| ()).ok_or_else(|| "unknown device ID".into()))?,
            }
            return Ok((json!({"schema_version":1,"message":"profile operation completed"}), true));
        }
        _ => {}
    }
    let profiles = Profiles::load(&cli.config)?;
    match &cli.command {
        Action::RecoveryPreview { id, package } => {
            let d=profiles.devices.get(id).ok_or("unknown device ID")?;
            let preview=recovery::preview(d,id,package,cli.timeout).await?;
            Ok((json!({"schema_version":1,"preview":preview,"sensitive":true}),true))
        }
        Action::RecoveryApply { id, package, confirm, journal } => {
            let d=profiles.devices.get(id).ok_or("unknown device ID")?;
            recovery::execute(d,id,package,confirm,journal,cli.timeout).await
        }
        Action::Backup { id, source, destination, max_mib } => {
            let d=profiles.devices.get(id).ok_or("unknown device ID")?;
            let manifest=data::backup(d,id,source,destination,*max_mib,cli.timeout).await?;
            Ok((json!({"schema_version":1,"backup":manifest,"status":"backup_completed","sensitive":true}),true))
        }
        Action::Devices => {
            let devices: Vec<_> = profiles.devices.iter().map(|(id, d)| {
                let transport = match d { Device::Ssh { .. } => "ssh", Device::Adb { .. } => "adb" };
                json!({"id":id,"transport":transport})
            }).collect();
            Ok((json!({"schema_version":1,"devices":devices}), true))
        }
        Action::Check { id } | Action::Diagnose { id, .. } | Action::Plan { id, .. } => {
            let d = profiles.devices.get(id).ok_or("unknown device ID")?;
            let full = !matches!(&cli.command, Action::Check { .. });
            let probes = diagnostics::inspect(d, full, cli.timeout).await;
            let assessment = engine::evaluate(engine::Target::of(d), full, &probes);
            let ok = assessment.complete();
            let plan = if matches!(&cli.command, Action::Plan { .. }) { assessment.plan() } else { Value::Null };
            let report = json!({"schema_version":1,"rule_set_version":1,"device":id,"probes":probes,"findings":assessment.findings,"assessment":assessment,"plan":plan});
            if let Action::Diagnose { output: Some(path), .. } | Action::Plan { output: Some(path), .. } = &cli.command {
                save_report(path, &report)?;
            }
            Ok((report, ok))
        }
        Action::AndroidPackages { id, output } | Action::AndroidLogs { id, output } => {
            let d = profiles.devices.get(id).ok_or("unknown device ID")?;
            let Device::Adb { serial } = d else { return Err("Android command requires an ADB profile".into()); };
            let mut probes = diagnostics::inspect(d, false, cli.timeout).await;
            if probes.iter().all(|p| p.status == "ok") {
                let more = if matches!(&cli.command, Action::AndroidPackages { .. }) {
                    android::inventory(serial, cli.timeout).await
                } else {
                    android::crash_logs(serial, cli.timeout).await
                };
                probes.extend(more);
            }
            let ok = probes.iter().all(|p| p.status == "ok");
            let report = json!({"schema_version":1,"device":id,"sensitive":true,"probes":probes});
            if let Some(path) = output { save_report(path, &report)?; }
            Ok((report, ok))
        }
        Action::AndroidApp { id, package, output } | Action::AndroidAppPlan { id, package, output } => {
            if !apps::valid_package(package) { return Err("invalid Android package name".into()); }
            let d = profiles.devices.get(id).ok_or("unknown device ID")?;
            let Device::Adb { serial } = d else { return Err("Android command requires an ADB profile".into()); };
            let mut probes = diagnostics::inspect(d, false, cli.timeout).await;
            let mut details = Value::Null;
            let mut plan = Value::Null;
            if probes.iter().all(|p| p.status == "ok") {
                if matches!(&cli.command, Action::AndroidApp { .. }) {
                    let (more, data) = apps::inspect(serial, package, cli.timeout).await;
                    probes.extend(more);
                    details = json!(data);
                } else {
                    let (more, data) = apps::plan(serial, package, cli.timeout).await;
                    probes.extend(more);
                    plan = json!(data);
                }
            }
            let ok = probes.iter().all(|p| p.status == "ok");
            let report = json!({"schema_version":1,"device":id,"sensitive":true,"probes":probes,"app":details,"plan":plan});
            if let Some(path) = output { save_report(path, &report)?; }
            Ok((report, ok))
        }
        Action::AndroidCapabilities { id } => {
            let d = profiles.devices.get(id).ok_or("unknown device ID")?;
            let Device::Adb { serial } = d else { return Err("Android command requires an ADB profile".into()); };
            let mut probes = diagnostics::inspect(d, false, cli.timeout).await;
            let mut caps = Value::Null;
            if probes.iter().all(|p| p.status == "ok") {
                let (more, data) = apps::capabilities(serial, cli.timeout).await;
                probes.extend(more);
                caps = json!(data);
            }
            let ok = probes.iter().all(|p| p.status == "ok");
            Ok((json!({"schema_version":1,"device":id,"probes":probes,"capabilities":caps}), ok))
        }
        Action::WindowsEvents { id, output } | Action::WindowsPlan { id, output } => {
            let d = profiles.devices.get(id).ok_or("unknown device ID")?;
            let Device::Ssh { platform: Platform::Windows, host, user, port } = d else { return Err("Windows command requires a Windows SSH profile".into()); };
            let planning = matches!(&cli.command, Action::WindowsPlan { .. });
            let mut probes = diagnostics::inspect(d, planning, cli.timeout).await;
            if !planning && probes.iter().all(|p| p.status == "ok") {
                probes.push(windows::events(host, user, *port, cli.timeout).await);
            }
            let assessment = engine::evaluate(engine::Target::of(d), planning, &probes);
            let ok = if planning { assessment.complete() } else { probes.iter().all(|p|p.status=="ok") };
            let plan = if planning { windows::plan(&probes) } else { Value::Null };
            let report = json!({"schema_version":1,"rule_set_version":1,"device":id,"sensitive":true,"probes":probes,"plan":plan,"findings":assessment.findings,"assessment":assessment});
            if let Some(path) = output { save_report(path, &report)?; }
            Ok((report, ok))
        }
        Action::LinuxEvents { id, output } | Action::LinuxPackages { id, output } | Action::LinuxPlan { id, output } => {
            let d = profiles.devices.get(id).ok_or("unknown device ID")?;
            let Device::Ssh { platform: Platform::Linux, host, user, port } = d else { return Err("Linux command requires a Linux SSH profile".into()); };
            let planning = matches!(&cli.command, Action::LinuxPlan { .. });
            let mut probes = diagnostics::inspect(d, planning, cli.timeout).await;
            if !planning && probes.iter().all(|p| p.status == "ok") {
                let p = if matches!(&cli.command, Action::LinuxEvents { .. }) {
                    linux::logs(host, user, *port, cli.timeout).await
                } else { linux::packages(host, user, *port, cli.timeout).await };
                probes.push(p);
            }
            let assessment = engine::evaluate(engine::Target::of(d), planning, &probes);
            let ok = if planning { assessment.complete() } else { probes.iter().all(|p|p.status=="ok") };
            let plan = if planning { linux::plan(&probes) } else { Value::Null };
            let report = json!({"schema_version":1,"rule_set_version":1,"device":id,"sensitive":true,"probes":probes,"plan":plan,"findings":assessment.findings,"assessment":assessment});
            if let Some(path) = output { save_report(path, &report)?; }
            Ok((report, ok))
        }
        _ => unreachable!(),
    }
}

fn clean(s: &str) -> String {
    // Escape terminal controls, including bidi marks. Preserve readable ASCII only.
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_ascii_graphic() || c == ' ' { out.push(c); } else { out.extend(c.escape_default()); }
    }
    out
}

fn render(v: &Value) {
    println!("SystemRevive {}", env!("CARGO_PKG_VERSION"));
    if let Some(d) = v["device"].as_str() { println!("Target: {}", clean(d)); }
    if let Some(p) = v["probes"].as_array() {
        for probe in p {
            println!("[{}] {}", probe["status"].as_str().unwrap_or("unknown").to_uppercase(), probe["id"].as_str().unwrap_or("?"));
            if let Some(e) = probe["evidence"].as_str() { println!("  {}", clean(e)); }
            if let Some(e) = probe["error"].as_str() { println!("  {}: {}", probe["error_code"].as_str().unwrap_or("SR-ERROR"), clean(e)); }
        }
        println!("{} / {} probes available (not a system health verdict)", p.iter().filter(|x| x["status"] == "ok").count(), p.len());
    }
    if let Some(findings) = v["findings"].as_array() {
        println!("{} heuristic finding(s); not a complete health assessment", findings.len());
        for f in findings {
            println!("[{}] {}: {} ({}, {})", f["severity"].as_str().unwrap_or("?"), f["id"].as_str().unwrap_or("?"), clean(f["summary"].as_str().unwrap_or("?")), f["observed"], f["unit"].as_str().unwrap_or("?"));
            println!("  {}", clean(f["recommendation"].as_str().unwrap_or("?")));
        }
    }
    if let Some(a) = v["assessment"].as_object() {
        println!("Assessment: {}", clean(a.get("verdict").and_then(Value::as_str).unwrap_or("?")));
        let coverage = &a["coverage"];
        println!("Coverage: {} / {} expected probes available", coverage["available"], coverage["expected"]);
        for key in ["unavailable", "not_run", "conditional_unknown"] {
            if let Some(items)=coverage[key].as_array() {
                if !items.is_empty(){println!("  {}: {}",key,clean(&coverage[key].to_string()));}
            }
        }
        if let Some(items)=a["rules"].as_array() {
            for r in items { println!("  {}: {}",clean(r["id"].as_str().unwrap_or("?")),clean(r["state"].as_str().unwrap_or("?"))); }
        }
    }
    if let Some(rules)=v["rules"].as_array() {
        for r in rules { println!("{}: {} {} {} ({})",clean(r["id"].as_str().unwrap_or("?")),clean(r["comparison"].as_str().unwrap_or("?")),r["threshold"],clean(r["unit"].as_str().unwrap_or("?")),clean(r["summary"].as_str().unwrap_or("?"))); }
    }
    if let Some(b)=v["backup"].as_object(){
        println!("Backup: {}",clean(v["status"].as_str().unwrap_or("?")));
        println!("Source: {}",clean(b["source"].as_str().unwrap_or("?")));
        println!("Bytes: {}",b["bytes"]);
        println!("SHA-256: {}",clean(b["sha256"].as_str().unwrap_or("?")));
    }
    if let Some(p)=v["preview"].as_object(){
        for key in ["operation","device","package","android_user","version_code","risk","rollback","confirmation"]{
            println!("{}: {}",key,clean(p[key].as_str().map(str::to_owned).unwrap_or_else(||p[key].to_string()).as_str()));
        }
        println!("Preview only; no action sent.");
    }
    if !v["recovery"].is_null(){println!("Recovery: {}",clean(&v["recovery"].to_string()));}
    for key in ["app", "plan", "capabilities"] {
        if !v[key].is_null() {
            println!("{}: {}", key, clean(&v[key].to_string()));
        }
    }
    if v["sensitive"] == true { println!("Sensitive evidence: do not share without review."); }
    for key in ["devices", "adb_devices"] {
        if let Some(list) = v[key].as_array() {
            if list.is_empty() { println!("No devices."); }
            for d in list {
                println!("{}  {}", clean(d["id"].as_str().or_else(|| d["serial"].as_str()).unwrap_or("?")), clean(d["transport"].as_str().or_else(|| d["state"].as_str()).unwrap_or("?")));
            }
        }
    }
    if let Some(e) = v["error"].as_str() { println!("{}: {}", v["error_code"].as_str().unwrap_or("SR-ERROR"), clean(e)); }
    if let Some(m) = v["message"].as_str() { println!("{}", clean(m)); }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    if matches!(&cli.command, Action::Tui) {
        if cli.json { eprintln!("TUI does not support --json"); return ExitCode::from(1); }
        return match workstation::run(&cli).await {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => { eprintln!("SystemRevive: {}", clean(&e)); ExitCode::from(1) }
        };
    }
    let result = tokio::select! {
        result = execute(&cli) => result,
        _ = tokio::signal::ctrl_c() => {
            eprintln!("Cancelled");
            return ExitCode::from(130);
        }
    };
    match result {
        Ok((value, ok)) => {
            if cli.json { println!("{}", value); } else { render(&value); }
            ExitCode::from(if ok { 0 } else { 2 })
        }
        Err(e) => {
            if cli.json { println!("{}", json!({"schema_version":1,"error":e})); }
            else { eprintln!("SystemRevive: {}", clean(&e)); }
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn terminal_controls_are_escaped() {
        assert_eq!(clean("hello\x1b[2J"), "hello\\u{1b}[2J");
    }
}
