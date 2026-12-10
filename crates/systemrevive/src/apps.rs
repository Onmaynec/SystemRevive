//! Explicit, read-only application inspection and advisory recovery planning.
use crate::{diagnostics::{adb_args, probe, Probe}, runner};
use serde::Serialize;
use std::collections::BTreeSet;

pub fn valid_package(s: &str) -> bool {
    !s.is_empty() && s.len() <= 255
        && s.split('.').count() >= 2
        && s.split('.').all(|part| {
            part.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
                && part.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        })
}

#[derive(Debug, Serialize)]
pub struct Permission {
    name: String,
    granted: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct AppDetails {
    package: String,
    version_name: Option<String>,
    version_code: Option<u64>,
    requested_permissions: Vec<Permission>,
    permission_scope: &'static str,
}

fn parse_details(package: &str, raw: &str) -> Option<AppDetails> {
    // dumpsys layouts vary; require the exact package header.
    let header = format!("Package [{package}]");
    let mut in_package = false;
    let mut version_name = None;
    let mut version_code = None;
    let mut requested = BTreeSet::new();
    let mut in_requested = false;
    let mut indent = 0;
    for line in raw.lines() {
        let t = line.trim();
        if t.starts_with("Package [") {
            if in_package { break; }
            in_package = t.starts_with(&header);
            continue;
        }
        if !in_package { continue; }
        let depth = line.len() - line.trim_start().len();
        if let Some(v) = t.strip_prefix("versionName=") {
            if !v.is_empty() && v.len() <= 256 { version_name = Some(v.to_string()); }
        }
        if let Some(v) = t.strip_prefix("versionCode=") {
            version_code = v.split_whitespace().next().and_then(|n| n.parse().ok());
        }
        if t == "requested permissions:" {
            in_requested = true;
            indent = depth;
            continue;
        }
        if in_requested {
            if depth <= indent || t.is_empty() { in_requested = false; }
            else if valid_package(t) { requested.insert(t.to_string()); }
        }
    }
    if !in_package { return None; }
    Some(AppDetails {
        package: package.into(), version_name, version_code,
        requested_permissions: requested.into_iter().map(|name| Permission { name, granted: None }).collect(),
        permission_scope: "requested declarations only; runtime grants and user state not determined",
    })
}

pub async fn inspect(serial: &str, package: &str, seconds: u64) -> (Vec<Probe>, Option<AppDetails>) {
    let mut p = probe("android.app.details", "adb", adb_args(serial, &["shell", "dumpsys", "package", package]), None, seconds).await;
    let details = p.evidence.as_deref().and_then(|raw| parse_details(package, raw));
    // Never expose entire dumpsys package output: it includes unrelated metadata.
    p.evidence = None;
    if p.status == "ok" && details.is_none() {
        p.status = "unavailable";
        p.error_code = Some("SR-APP-NOT-VERIFIED");
        p.error = Some("package not found or response format unsupported".into());
    }
    (vec![p], details)
}

#[derive(Serialize)]
pub struct RecoveryPlan {
    pub package: String,
    pub mode: &'static str,
    pub executable: bool,
    pub steps: Vec<&'static str>,
}

pub async fn plan(serial: &str, package: &str, seconds: u64) -> (Vec<Probe>, Option<RecoveryPlan>) {
    // Require exact membership in the third-party package inventory.
    let mut p = probe("android.app.third_party", "adb", adb_args(serial, &["shell", "pm", "list", "packages", "-3"]), None, seconds).await;
    let marker = format!("package:{package}");
    let allowed = p.evidence.as_deref().is_some_and(|raw| raw.lines().any(|l| l.trim() == marker));
    p.evidence = None;
    if !allowed {
        if p.status == "ok" {
            p.status = "unavailable";
            p.error_code = Some("SR-APP-NOT-VERIFIED");
            p.error = Some("target not verified as a third-party package".into());
        }
        return (vec![p], None);
    }
    let plan = RecoveryPlan {
        package: package.into(), mode: "advisory-only", executable: false,
        steps: vec!["Review app crash logs and check available storage.",
                    "Save any important unsynced work before stopping the app.",
                    "If appropriate, use Android Settings to force stop the selected app.",
                    "Reopen the app manually and verify the original issue.",
                    "If the issue persists, review logs and consider vendor support; do not clear data without a backup."],
    };
    (vec![p], Some(plan))
}

#[derive(Serialize)]
pub struct Capabilities {
    pub shell: bool,
    pub package_inventory: bool,
    pub notes: &'static str,
}

pub async fn capabilities(serial: &str, seconds: u64) -> (Vec<Probe>, Capabilities) {
    let mut shell = probe("android.cap.shell", "adb", adb_args(serial, &["shell", "echo", "systemrevive-ready"]), Some("systemrevive-ready"), seconds).await;
    let shell_ok = shell.status == "ok";
    shell.evidence = None;
    let mut probes = vec![shell];
    let mut inventory_ok = false;
    if shell_ok {
        match runner::run("adb", &adb_args(serial, &["shell", "pm", "list", "packages", "-3"]), seconds).await {
            Ok(raw) => {
                inventory_ok = raw.lines().all(|l| l.trim().is_empty() || l.trim().strip_prefix("package:").is_some_and(valid_package));
                probes.push(Probe { id: "android.cap.packages", status: if inventory_ok { "ok" } else { "unavailable" }, evidence: None,
                    error: (!inventory_ok).then(|| "unexpected package inventory".into()), error_code: (!inventory_ok).then_some("SR-RESPONSE") });
            }
            Err(e) => probes.push(Probe { id: "android.cap.packages", status: "unavailable", evidence: None, error: Some(e.message.into()), error_code: Some(e.code) }),
        }
    }
    (probes, Capabilities { shell: shell_ok, package_inventory: inventory_ok, notes: "Only these read-only capabilities were checked; root, USB OTG, fastboot, and write access are not inferred." })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn package_validation_blocks_shell_injection() {
        assert!(valid_package("com.example_app.test"));
        for x in ["-a", "com.example;id", "com..app", "com.example$(id)", "com.9app", "com.example app"] { assert!(!valid_package(x)); }
    }
    #[test]
    fn parses_requested_permissions_without_guessing_grants() {
        let raw = "Packages:\n  Package [com.example.app] (123):\n    versionCode=42 minSdk=23\n    versionName=1.2\n    requested permissions:\n      android.permission.INTERNET\n      android.permission.CAMERA\n    install permissions:\n      android.permission.INTERNET: granted=true\n";
        let d = parse_details("com.example.app", raw).unwrap();
        assert_eq!(d.version_code, Some(42));
        assert_eq!(d.requested_permissions.len(), 2);
        assert!(d.requested_permissions.iter().all(|p| p.granted.is_none()));
        assert!(parse_details("com.other.app", raw).is_none());
    }
}
