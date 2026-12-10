use crate::{profile::{Device, Platform}, runner};
use serde::Serialize;

#[derive(Serialize)]
pub struct Probe {
    pub id: &'static str,
    pub status: &'static str,
    pub evidence: Option<String>,
    pub error: Option<String>,
    pub error_code: Option<&'static str>,
}

// Windows OpenSSH may use cmd.exe or PowerShell as its default shell.
fn powershell(script: &str) -> String {
    let script = format!("$ErrorActionPreference='Stop'; {script}");
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut encoded = String::new();
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for i in 0..4 {
            if (i == 2 && chunk.len() < 2) || (i == 3 && chunk.len() < 3) {
                encoded.push('=');
            } else {
                encoded.push(alphabet[((n >> (18 - i * 6)) & 63) as usize] as char);
            }
        }
    }
    format!("powershell.exe -NoProfile -NonInteractive -EncodedCommand {encoded}")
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

pub(crate) fn adb_args(serial: &str, cmd: &[&str]) -> Vec<String> {
    let mut a = vec!["-s".into(), serial.into()];
    a.extend(cmd.iter().map(|s| s.to_string()));
    a
}

pub(crate) async fn probe(id: &'static str, program: &str, args: Vec<String>, expected: Option<&str>, seconds: u64) -> Probe {
    match runner::run(program, &args, seconds).await {
        Ok(raw) if expected.map_or(!raw.trim().is_empty(), |v| raw.trim() == v) => Probe {
            id, status: "ok", evidence: Some(raw.trim().into()), error: None, error_code: None,
        },
        Ok(_) => Probe { id, status: "unavailable", evidence: None, error: Some("unexpected or empty response".into()), error_code: Some("SR-RESPONSE") },
        Err(e) => Probe { id, status: "unavailable", evidence: None, error: Some(e.message.into()), error_code: Some(e.code) },
    }
}

pub async fn inspect(device: &Device, full: bool, seconds: u64) -> Vec<Probe> {
    match device {
        Device::Adb { serial } => {
            let state = probe("adb.state", "adb", adb_args(serial, &["get-state"]), Some("device"), seconds).await;
            let ready = state.status == "ok";
            let mut results = vec![state];
            if full && ready {
                for (id, prop) in [
                    ("android.release", "ro.build.version.release"),
                    ("android.sdk", "ro.build.version.sdk"),
                    ("android.model", "ro.product.model"),
                    ("android.security_patch", "ro.build.version.security_patch"),
                    ("android.abi", "ro.product.cpu.abi"),
                ] {
                    results.push(probe(id, "adb", adb_args(serial, &["shell", "getprop", prop]), None, seconds).await);
                }
                results.push(probe("android.uptime", "adb", adb_args(serial, &["shell", "cat", "/proc/uptime"]), None, seconds).await);
                results.push(probe("android.storage", "adb", adb_args(serial, &["shell", "df", "-k", "/data"]), None, seconds).await);
                results.extend(crate::android::health(serial, seconds).await);
            }
            results
        }
        Device::Ssh { platform, host, user, port } => {
            let cmd = match platform {
                Platform::Linux => "uname -s",
                Platform::Windows => "[System.Environment]::OSVersion.Platform.ToString()",
                Platform::Android => unreachable!("validated profiles"),
            };
            let expected = match platform { Platform::Linux => "Linux", Platform::Windows => "Win32NT", Platform::Android => unreachable!() };
            let command = if matches!(platform, Platform::Windows) { powershell(cmd) } else { cmd.into() };
            let identity = probe("ssh.platform", "ssh", ssh_args(host, user, *port, &command), Some(expected), seconds).await;
            let ready = identity.status == "ok";
            let mut results = vec![identity];
            if full && ready {
                let commands: &[(&str, &str)] = match platform {
                    Platform::Linux => &[("linux.kernel", "uname -r"), ("linux.storage", "df -Pk /"), ("linux.uptime", "cat /proc/uptime"), ("linux.memory", "cat /proc/meminfo"), ("linux.load", "cat /proc/loadavg")],
                    Platform::Windows => &[("windows.version", "[System.Environment]::OSVersion.Version.ToString()"), ("windows.disk", "$ErrorActionPreference=\'Stop\'; Get-PSDrive -Name C | Select-Object Used,Free | ConvertTo-Json -Compress"), ("windows.memory", "Get-CimInstance Win32_OperatingSystem | Select-Object TotalVisibleMemorySize,FreePhysicalMemory | ConvertTo-Json -Compress")],
                    Platform::Android => &[],
                };
                for &(id, cmd) in commands {
                    let command = if matches!(platform, Platform::Windows) { powershell(cmd) } else { cmd.into() };
                    results.push(probe(id, "ssh", ssh_args(host, user, *port, &command), None, seconds).await);
                }
            }
            results
        }
    }
}

pub async fn doctor(seconds: u64) -> Vec<Probe> {
    // ssh -V writes to stderr, so use its configuration query without connecting.
    vec![
        probe("tool.ssh", "ssh", ["-F", "/dev/null", "-G", "localhost"].iter().map(|s| s.to_string()).collect(), None, seconds).await,
        probe("tool.adb", "adb", vec!["version".into()], None, seconds).await,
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
    fn windows_command_has_no_shell_metacharacters() {
        let cmd = powershell("Get-PSDrive | Select-Object Name");
        assert!(cmd.starts_with("powershell.exe -NoProfile -NonInteractive -EncodedCommand "));
        assert!(!cmd.contains('|'));
        assert!(!cmd.contains(' {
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

#[derive(Serialize)]
pub struct AdbTarget {
    pub serial: String,
    pub state: String,
}

pub fn parse_adb_list(raw: &str) -> Vec<AdbTarget> {
    raw.lines().skip_while(|l| l.trim() != "List of devices attached").skip(1).filter_map(|l| {
        let mut fields = l.split_whitespace();
        let serial = fields.next()?;
        let state = fields.next()?;
        if !crate::profile::token(serial, "_.:-") || !matches!(state, "device" | "offline" | "unauthorized" | "recovery" | "sideload" | "bootloader") {
            return None;
        }
        Some(AdbTarget { serial: serial.into(), state: state.into() })
    }).collect()
}

pub async fn discover(seconds: u64) -> Result<Vec<AdbTarget>, runner::RunError> {
    let raw = runner::run("adb", &["devices".into()], seconds).await?;
    if !raw.lines().any(|l| l.trim() == "List of devices attached") {
        return Err(runner::RunError { code: "SR-RESPONSE", message: "unexpected ADB device list" });
    }
    Ok(parse_adb_list(&raw))
}

#[cfg(test)]
mod discovery_tests {
    use super::*;
    #[test]
    fn parses_only_known_states() {
        let d = parse_adb_list("List of devices attached\nabc\tdevice\nxyz\tunauthorized\n-a\tdevice\nother\tunknown\n");
        assert_eq!(d.len(), 2);
        assert_eq!(d[1].state, "unauthorized");
    }
}
));
    }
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

#[derive(Serialize)]
pub struct AdbTarget {
    pub serial: String,
    pub state: String,
}

pub fn parse_adb_list(raw: &str) -> Vec<AdbTarget> {
    raw.lines().skip_while(|l| l.trim() != "List of devices attached").skip(1).filter_map(|l| {
        let mut fields = l.split_whitespace();
        let serial = fields.next()?;
        let state = fields.next()?;
        if !crate::profile::token(serial, "_.:-") || !matches!(state, "device" | "offline" | "unauthorized" | "recovery" | "sideload" | "bootloader") {
            return None;
        }
        Some(AdbTarget { serial: serial.into(), state: state.into() })
    }).collect()
}

pub async fn discover(seconds: u64) -> Result<Vec<AdbTarget>, runner::RunError> {
    let raw = runner::run("adb", &["devices".into()], seconds).await?;
    if !raw.lines().any(|l| l.trim() == "List of devices attached") {
        return Err(runner::RunError { code: "SR-RESPONSE", message: "unexpected ADB device list" });
    }
    Ok(parse_adb_list(&raw))
}

#[cfg(test)]
mod discovery_tests {
    use super::*;
    #[test]
    fn parses_only_known_states() {
        let d = parse_adb_list("List of devices attached\nabc\tdevice\nxyz\tunauthorized\n-a\tdevice\nother\tunknown\n");
        assert_eq!(d.len(), 2);
        assert_eq!(d[1].state, "unauthorized");
    }
}
