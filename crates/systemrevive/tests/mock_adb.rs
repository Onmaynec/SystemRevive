#![cfg(target_os = "linux")]
use std::{fs, process::Command, os::unix::fs::PermissionsExt, time::{SystemTime, UNIX_EPOCH}};

#[test]
fn android_diagnosis_and_sensitive_commands() {
    let dir = std::env::temp_dir().join(format!("srv-test-{}-{}", std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&dir).unwrap();
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
    let _cleanup = Cleanup(dir.clone());
    let adb = dir.join("adb");
    fs::write(&adb, r#"#!/bin/sh
[ "$1" = "-s" ] && [ "$2" = "mock-serial" ] || exit 10
shift 2
case "$*" in
  get-state) echo device ;;
  "shell dumpsys battery") printf 'level: 10\nscale: 100\ntemperature: 460\n' ;;
  "shell df -k /data") echo '/dev/a 100 95 5 95% /data' ;;
  "shell pm list packages -3") echo package:example.app ;;
  "shell dumpsys package example.app") printf 'Package [example.app] (123):\n  versionCode=42\n  requested permissions:\n    android.permission.INTERNET\n' ;;
  "shell echo systemrevive-ready") echo systemrevive-ready ;;
  "logcat -b crash -d -t 100") echo 'mock crash log' ;;
  shell\ *) echo mock ;;
  *) exit 11 ;;
esac
"#).unwrap();
    fs::set_permissions(&adb, fs::Permissions::from_mode(0o700)).unwrap();
    let config = dir.join("test.toml");
    fs::write(&config, "[devices.phone]\ntransport='adb'\nserial='mock-serial'\n").unwrap();
    let mut paths = vec![dir.clone()];
    paths.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
    let path = std::env::join_paths(paths).unwrap();
    for command in ["diagnose", "android-packages", "android-logs"] {
        let out = Command::new(env!("CARGO_BIN_EXE_systemrevive"))
            .env("PATH", &path).arg("--config").arg(&config).args(["--json", command, "phone"]).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        if command == "diagnose" {
            assert_eq!(v["findings"].as_array().unwrap().len(), 3);
            assert!(v["probes"].as_array().unwrap().iter().all(|p| p["id"] != "android.crash_log"));
        } else {
            assert_eq!(v["sensitive"], true);
        }
    }
    for (command, key) in [("android-app", "app"), ("android-app-plan", "plan")] {
        let out = Command::new(env!("CARGO_BIN_EXE_systemrevive"))
            .env("PATH", &path).arg("--config").arg(&config).args(["--json", command, "phone", "example.app"]).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert!(!v[key].is_null());
        if command == "android-app-plan" { assert_eq!(v[key]["executable"], false); }
    }
    let out = Command::new(env!("CARGO_BIN_EXE_systemrevive"))
        .env("PATH", &path).arg("--config").arg(&config).args(["--json", "android-capabilities", "phone"]).output().unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["capabilities"]["package_inventory"], true);
}
