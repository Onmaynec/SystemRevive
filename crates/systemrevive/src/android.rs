//! Read-only Android probes and conservative, deterministic findings.
use crate::{diagnostics::{adb_args, probe, Probe}, runner};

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

fn field(raw: &str, name: &str) -> Option<i64> {
    let mut matches = raw.lines().filter_map(|line| {
        let (key, val) = line.trim().split_once(':')?;
        (key.trim() == name).then_some(val.trim())
    });
    let v = matches.next()?.parse().ok()?;
    if matches.next().is_some() { return None; }
    Some(v)
}

pub(crate) fn battery(raw: &str) -> Option<(i64, Option<i64>)> {
    let level = field(raw, "level")?;
    let scale = field(raw, "scale")?;
    if scale <= 0 || scale > 10000 || level < 0 || level > scale { return None; }
    let temp = field(raw, "temperature").filter(|v| (-400..=1000).contains(v));
    Some((level * 100 / scale, temp))
}

pub(crate) fn storage_percent(raw: &str) -> Option<i64> {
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

#[cfg(test)]
fn findings(probes: &[Probe]) -> Vec<crate::engine::Finding> {
    crate::engine::evaluate(crate::engine::Target::Android, true, probes).findings
}

fn optional_output(id: &'static str, result: Result<String, runner::RunError>, validate: impl FnOnce(&str)->bool) -> Probe {
    match result {
        Ok(raw) if validate(&raw) => Probe { id, status:"ok", evidence:Some(raw.trim().into()), error:None, error_code:None },
        Ok(_) => Probe { id, status:"unavailable", evidence:None, error:Some("unexpected response format".into()), error_code:Some("SR-RESPONSE") },
        Err(e) => Probe { id, status:"unavailable", evidence:None, error:Some(e.message.into()), error_code:Some(e.code) },
    }
}

fn valid_inventory(raw:&str)->bool {
    raw.lines().all(|line|line.trim().is_empty() ||
        line.trim().strip_prefix("package:").is_some_and(crate::apps::valid_package))
}

pub async fn inventory(serial: &str, seconds: u64) -> Vec<Probe> {
    let result=runner::run("adb",&adb_args(serial,&["shell","pm","list","packages","-3"]),seconds).await;
    vec![optional_output("android.packages",result,valid_inventory)]
}

pub async fn crash_logs(serial: &str, seconds: u64) -> Vec<Probe> {
    // Successful empty crash buffers are legitimate; this is not proof of no crashes.
    let result=runner::run("adb",&adb_args(serial,&["logcat","-b","crash","-d","-t","100"]),seconds).await;
    vec![optional_output("android.crash_log",result,|_|true)]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_inventory_is_valid_but_error_text_is_not(){
        assert!(valid_inventory(""));
        assert!(valid_inventory("package:example.app\n"));
        assert!(!valid_inventory("Error: permission denied"));
        let p=optional_output("android.packages",Ok(String::new()),valid_inventory);
        assert_eq!(p.status,"ok");
        assert_eq!(p.evidence.as_deref(),Some(""));
        let p=optional_output("android.packages",Err(runner::RunError{code:"SR-AUTH",message:"denied"}),valid_inventory);
        assert_eq!(p.status,"unavailable");
    }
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
