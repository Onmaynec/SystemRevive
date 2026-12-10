//! Read-only Android probes and conservative, deterministic findings.
use crate::diagnostics::{adb_args, probe, Probe};
use serde::Serialize;

pub async fn health(serial: &str, seconds: u64) -> Vec<Probe> {
    let mut results = Vec::new();
    for (id, args) in [
        ("android.battery", &["shell", "dumpsys", "battery"][..]),
        ("android.memory", &["shell", "cat", "/proc/meminfo"][..]),
        ("android.verified_boot", &["shell", "getprop", "ro.boot.verifiedbootstate"][..]),
    ] {
        results.push(probe(id, "adb", adb_args(serial, args), None, seconds).await);
    }
    results
}

#[derive(Debug, Serialize)]
pub struct Finding {
    pub id: &'static str,
    pub severity: &'static str,
    pub probe: &'static str,
    pub summary: &'static str,
    pub observed: i64,
    pub unit: &'static str,
    pub recommendation: &'static str,
}

fn field(raw: &str, name: &str) -> Option<i64> {
    let mut matches = raw.lines().filter_map(|line| {
        let (key, val) = line.trim().split_once(':')?;
        (key.trim() == name).then_some(val.trim())
    });
    let v = matches.next()?.parse().ok()?;
    if matches.next().is_some() { return None; }
    Some(v)
}

fn battery(raw: &str) -> Option<(i64, Option<i64>)> {
    let level = field(raw, "level")?;
    let scale = field(raw, "scale")?;
    if scale <= 0 || scale > 10000 || level < 0 || level > scale { return None; }
    let temp = field(raw, "temperature").filter(|v| (-400..=1000).contains(v));
    Some((level * 100 / scale, temp))
}

fn storage_percent(raw: &str) -> Option<i64> {
    // Android toybox df -k: filesystem blocks used available use% mounted_on.
    let mut matches = raw.lines().filter_map(|line| {
        let parts: Vec<_> = line.split_whitespace().collect();
        if parts.len() != 6 || parts[5] != "/data" { return None; }
        let n: i64 = parts[4].strip_suffix('%')?.parse().ok()?;
        (0..=100).contains(&n).then_some(n)
    });
    let value = matches.next()?;
    if matches.next().is_some() { None } else { Some(value) }
}

pub fn findings(probes: &[Probe]) -> Vec<Finding> {
    let mut out = Vec::new();
    for p in probes.iter().filter(|p| p.status == "ok") {
        let Some(raw) = p.evidence.as_deref() else { continue; };
        match p.id {
            "android.battery" => {
                if let Some((level, temperature)) = battery(raw) {
                    if level <= 15 {
                        out.push(Finding { id: "SR-AND-BAT-LOW", severity: "warning", probe: p.id, summary: "Low battery level", observed: level, unit: "percent", recommendation: "Charge the target before maintenance." });
                    }
                    if let Some(t) = temperature.filter(|t| *t >= 450) {
                        out.push(Finding { id: "SR-AND-BAT-HOT", severity: "warning", probe: p.id, summary: "Elevated reported battery temperature", observed: t, unit: "tenths_celsius", recommendation: "Allow the device to cool; verify the reading and vendor guidance." });
                    }
                }
            }
            "android.storage" => {
                if let Some(v) = storage_percent(raw).filter(|v| *v >= 90) {
                    out.push(Finding { id: "SR-AND-STORAGE-HIGH", severity: "warning", probe: p.id, summary: "High data partition utilization", observed: v, unit: "percent", recommendation: "Review storage and back up important files before removing anything." });
                }
            }
            _ => {}
        }
    }
    out
}

pub async fn inventory(serial: &str, seconds: u64) -> Vec<Probe> {
    vec![probe("android.packages", "adb", adb_args(serial, &["shell", "pm", "list", "packages", "-3"]), None, seconds).await]
}

pub async fn crash_logs(serial: &str, seconds: u64) -> Vec<Probe> {
    // Explicit opt-in only; no continuous stream and no log clearing.
    vec![probe("android.crash_log", "adb", adb_args(serial, &["logcat", "-b", "crash", "-d", "-t", "100"]), None, seconds).await]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn battery_uses_scale_and_checks_bounds() {
        assert_eq!(battery("level: 10\nscale: 50\ntemperature: 450"), Some((20, Some(450))));
        assert_eq!(battery("level: 99\nscale: 50"), None);
        assert_eq!(battery("level: 10\nlevel: 20\nscale: 100"), None);
    }
    #[test]
    fn storage_requires_exact_mount() {
        assert_eq!(storage_percent("/dev/a 100 95 5 95% /data"), Some(95));
        assert_eq!(storage_percent("/dev/a 100 95 5 95% /data/local"), None);
    }
    #[test]
    fn findings_do_not_use_unavailable_evidence() {
        let mut p = Probe { id: "android.battery", status: "ok", evidence: Some("level: 5\nscale: 100\ntemperature: 460".into()), error: None, error_code: None };
        assert_eq!(findings(std::slice::from_ref(&p)).len(), 2);
        p.status = "unavailable";
        assert!(findings(&[p]).is_empty());
    }
}
