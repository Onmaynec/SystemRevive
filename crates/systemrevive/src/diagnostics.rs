use crate::{profile::{Device, Platform}, runner};
use serde::Serialize;

#[derive(Serialize)]
pub struct Probe {
    pub id: &'static str,
    pub status: &'static str,
    pub evidence: Option<String>,
    pub error: Option<String>,
}

fn ssh_args(host: &str, user: &str, port: u16, remote: &str) -> Vec<String> {
    let mut a: Vec<String> = [
        "-F", "/dev/null", "-T", "-o", "BatchMode=yes", "-o", "StrictHostKeyChecking=yes",
        "-o", "ConnectTimeout=8", "-o", "ClearAllForwardings=yes", "-o", "ForwardAgent=no",
        "-o", "ForwardX11=no", "-p",
    ].iter().map(|s| s.to_string()).collect();
    a.extend([port.to_string(), "-l".into(), user.into(), "--".into(), host.into(), remote.into()]);
    a
}

fn adb_args(serial: &str, cmd: &[&str]) -> Vec<String> {
    let mut a = vec!["-s".into(), serial.into()];
    a.extend(cmd.iter().map(|s| s.to_string()));
    a
}

async fn probe(id: &'static str, program: &str, args: Vec<String>, expected: Option<&str>) -> Probe {
    match runner::run(program, &args).await {
        Ok(raw) if expected.map_or(!raw.trim().is_empty(), |v| raw.trim() == v) => Probe {
            id, status: "ok", evidence: Some(raw.trim().into()), error: None,
        },
        Ok(_) => Probe { id, status: "unavailable", evidence: None, error: Some("unexpected or empty response".into()) },
        Err(e) => Probe { id, status: "unavailable", evidence: None, error: Some(e) },
    }
}

pub async fn inspect(device: &Device, full: bool) -> Vec<Probe> {
    match device {
        Device::Adb { serial } => {
            let state = probe("adb.state", "adb", adb_args(serial, &["get-state"]), Some("device")).await;
            let ready = state.status == "ok";
            let mut results = vec![state];
            if full && ready {
                for (id, prop) in [
                    ("android.release", "ro.build.version.release"),
                    ("android.sdk", "ro.build.version.sdk"),
                    ("android.model", "ro.product.model"),
                ] {
                    results.push(probe(id, "adb", adb_args(serial, &["shell", "getprop", prop]), None).await);
                }
                results.push(probe("android.storage", "adb", adb_args(serial, &["shell", "df", "-k", "/data"]), None).await);
            }
            results
        }
        Device::Ssh { platform, host, user, port } => {
            let cmd = match platform {
                Platform::Linux => "uname -s",
                Platform::Windows => "powershell.exe -NoProfile -NonInteractive -Command \"[System.Environment]::OSVersion.Platform.ToString()\"",
                Platform::Android => unreachable!("validated profiles"),
            };
            let expected = match platform { Platform::Linux => "Linux", Platform::Windows => "Win32NT", Platform::Android => unreachable!() };
            let identity = probe("ssh.platform", "ssh", ssh_args(host, user, *port, cmd), Some(expected)).await;
            let ready = identity.status == "ok";
            let mut results = vec![identity];
            if full && ready {
                let commands: &[(&str, &str)] = match platform {
                    Platform::Linux => &[("linux.kernel", "uname -r"), ("linux.storage", "df -Pk /"), ("linux.uptime", "cat /proc/uptime")],
                    Platform::Windows => &[("windows.version", "powershell.exe -NoProfile -NonInteractive -Command \"[System.Environment]::OSVersion.Version.ToString()\"")],
                    Platform::Android => &[],
                };
                for &(id, cmd) in commands {
                    results.push(probe(id, "ssh", ssh_args(host, user, *port, cmd), None).await);
                }
            }
            results
        }
    }
}

pub async fn doctor() -> Vec<Probe> {
    // ssh -V writes to stderr, so use its configuration query without connecting.
    vec![
        probe("tool.ssh", "ssh", ["-F", "/dev/null", "-G", "localhost"].iter().map(|s| s.to_string()).collect(), None).await,
        probe("tool.adb", "adb", vec!["version".into()], None).await,
    ].into_iter().map(|mut p| {
        // Local SSH configuration can contain personal paths; do not include it in reports.
        if p.status == "ok" { p.evidence = None; }
        p
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ssh_enforces_host_verification() {
        let args = ssh_args("example.org", "admin", 22, "uname -s");
        assert!(args.contains(&"StrictHostKeyChecking=yes".into()));
        assert!(args.contains(&"BatchMode=yes".into()));
        assert_eq!(args.last().unwrap(), "uname -s");
    }
    #[test]
    fn adb_always_selects_target() {
        assert_eq!(adb_args("device-1", &["get-state"]), vec!["-s", "device-1", "get-state"]);
    }
}
