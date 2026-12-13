#![cfg(target_os="linux")]
use std::{fs,os::unix::fs::PermissionsExt,process::Command,time::{SystemTime,UNIX_EPOCH}};
use serde_json::Value;
#[test]
fn preview_confirmation_journal_and_verification(){
    let dir=std::env::temp_dir().join(format!("srv-recovery-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&dir).unwrap();
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _cleanup=Cleanup(dir.clone());
    let adb=dir.join("adb");
    fs::write(&adb,r#"#!/bin/sh
[ "$1" = "-s" ] && [ "$2" = "mock" ] || exit 10
shift 2
case "$*" in
  get-state) echo device ;;
  "shell am get-current-user") echo 0 ;;
  "shell getprop ro.serialno") echo hardware123 ;;
  "shell pm list packages -3 --user 0") echo package:example.app ;;
  "shell dumpsys package example.app")
    stopped=false
    if [ -e "$SR_STATE" ]; then stopped=true; fi
    printf 'Package [example.app] (123):\n versionCode=42\n User 0: installed=true stopped=%s\n' "$stopped" ;;
  "shell am force-stop --user 0 example.app") touch "$SR_STATE" ;;
  *) exit 11 ;;
esac
"#).unwrap();
    fs::set_permissions(&adb,fs::Permissions::from_mode(0o700)).unwrap();
    let config=dir.join("devices.toml");
    fs::write(&config,"[devices.phone]\ntransport='adb'\nserial='mock'\n").unwrap();
    let mut paths=vec![dir.clone()];
    paths.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
    let path=std::env::join_paths(paths).unwrap();
    let state=dir.join("stopped");
    let run=|args:&[&str]|Command::new(env!("CARGO_BIN_EXE_systemrevive")).env("PATH",&path).env("SR_STATE",&state).arg("--config").arg(&config).arg("--json").args(args).output().unwrap();
    let out=run(&["recovery-preview","phone","example.app"]);
    assert!(out.status.success(),"{}",String::from_utf8_lossy(&out.stdout));
    assert!(!state.exists());
    let v:Value=serde_json::from_slice(&out.stdout).unwrap();
    let token=v["preview"]["confirmation"].as_str().unwrap();
    let journal=dir.join("journal.jsonl");
    let j=journal.to_str().unwrap();
    assert!(!run(&["recovery-apply","phone","example.app","--confirm","bad","--journal",j]).status.success());
    assert!(!state.exists());assert!(!journal.exists());
    fs::write(&journal,b"existing").unwrap();
    assert!(!run(&["recovery-apply","phone","example.app","--confirm",token,"--journal",j]).status.success());
    assert!(!state.exists());assert_eq!(fs::read(&journal).unwrap(),b"existing");
    fs::remove_file(&journal).unwrap();
    let out=run(&["recovery-apply","phone","example.app","--confirm",token,"--journal",j]);
    assert!(out.status.success(),"{}",String::from_utf8_lossy(&out.stdout));
    assert!(state.exists());
    let events:Vec<Value>=fs::read_to_string(&journal).unwrap().lines().map(|l|serde_json::from_str(l).unwrap()).collect();
    assert_eq!(events.len(),3);assert_eq!(events[0]["event"],"approved");assert_eq!(events[1]["event"],"dispatching");assert_eq!(events[2]["event"],"stopped_state_verified");
    assert!(!run(&["recovery-preview","phone","example.app"]).status.success());
}
