mod diagnostics;
mod profile;
mod runner;

use clap::{Parser, Subcommand};
use profile::{Device, Profiles};
use serde_json::{json, Value};
use std::{path::PathBuf, process::ExitCode};

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[arg(long, global = true, default_value = "devices.toml")]
    config: PathBuf,
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Check local dependencies without connecting to a device.
    Doctor,
    /// List configured device IDs (does not connect).
    Devices,
    /// Check an explicitly selected, already authorized target.
    Check { id: String },
    /// Collect basic read-only diagnostic evidence.
    Diagnose { id: String },
}

async fn execute(cli: &Cli) -> Result<(Value, bool), String> {
    if matches!(&cli.command, Action::Doctor) {
        let probes = diagnostics::doctor().await;
        let ok = probes.iter().all(|p| p.status == "ok");
        return Ok((json!({"schema_version":1,"probes":probes}), ok));
    }
    let profiles = Profiles::load(&cli.config)?;
    match &cli.command {
        Action::Devices => {
            let devices: Vec<_> = profiles.devices.iter().map(|(id, d)| {
                let transport = match d { Device::Ssh { .. } => "ssh", Device::Adb { .. } => "adb" };
                json!({"id":id,"transport":transport})
            }).collect();
            Ok((json!({"schema_version":1,"devices":devices}), true))
        }
        Action::Check { id } | Action::Diagnose { id } => {
            let d = profiles.devices.get(id).ok_or("unknown device ID")?;
            let probes = diagnostics::inspect(d, matches!(&cli.command, Action::Diagnose { .. })).await;
            let ok = probes.iter().all(|p| p.status == "ok");
            Ok((json!({"schema_version":1,"device":id,"probes":probes}), ok))
        }
        Action::Doctor => unreachable!(),
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = tokio::select! {
        result = execute(&cli) => result,
        _ = tokio::signal::ctrl_c() => {
            eprintln!("Cancelled");
            return ExitCode::from(130);
        }
    };
    match result {
        Ok((value, ok)) => {
            if cli.json {
                println!("{}", value);
            } else {
                // JSON escaping also prevents raw control codes from remote output reaching the terminal.
                println!("{}", serde_json::to_string_pretty(&value).expect("JSON value"));
            }
            ExitCode::from(if ok { 0 } else { 2 })
        }
        Err(e) => {
            if cli.json {
                println!("{}", json!({"schema_version":1,"error":e}));
            } else {
                eprintln!("SystemRevive: {e}");
            }
            ExitCode::from(1)
        }
    }
}
