#![cfg(target_os = "linux")]
use std::{fs, os::unix::fs::PermissionsExt, process::Command, time::{SystemTime,UNIX_EPOCH}};
use sha2::{Digest,Sha256};

#[test]
fn backup_and_verify_then_detect_corruption(){
    let dir=std::env::temp_dir().join(format!("srv-data-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&dir).unwrap();
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _cleanup=Cleanup(dir.clone());
    let data=b"hello\x00binary\xff\n";
    let hash=format!("{:x}",Sha256::digest(data));
    fs::write(dir.join("fixture"),data).unwrap();
    let ssh=dir.join("ssh");
    fs::write(&ssh,format!(r#"#!/bin/sh
for last do :; done
case "$last" in
  "uname -s") echo Linux ;;
  *"sha256sum '/data/file.bin'") printf '%s  /data/file.bin\n' '{hash}' ;;
  *"cat '/data/file.bin'") cat "$SR_FIXTURE" ;;
  *) exit 23 ;;
esac
"#)).unwrap();
    fs::set_permissions(&ssh,fs::Permissions::from_mode(0o700)).unwrap();
    let config=dir.join("devices.toml");
    fs::write(&config,"[devices.pc]\ntransport='ssh'\nplatform='linux'\nhost='example'\nuser='user'\n").unwrap();
    let mut paths=vec![dir.clone()];
    paths.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
    let path=std::env::join_paths(paths).unwrap();
    let run=|args:&[&str]|Command::new(env!("CARGO_BIN_EXE_systemrevive")).env("PATH",&path)
        .env("SR_FIXTURE",dir.join("fixture")).arg("--config").arg(&config).arg("--json").args(args).output().unwrap();
    let dest=dir.join("backup");
    let dst=dest.to_str().unwrap();
    let out=run(&["backup","pc","/data/file.bin",dst]);
    assert!(out.status.success(),"{}",String::from_utf8_lossy(&out.stdout));
    assert_eq!(fs::read(dest.join("payload.bin")).unwrap(),data);
    assert!(run(&["backup-verify",dst]).status.success());
    assert!(!run(&["backup","pc","/data/file.bin",dst]).status.success());
    fs::write(dest.join("payload.bin"),b"bad").unwrap();
    assert!(!run(&["backup-verify",dst]).status.success());
    fs::write(dir.join("fixture"),b"changed").unwrap();
    let rejected=dir.join("rejected");
    assert!(!run(&["backup","pc","/data/file.bin",rejected.to_str().unwrap()]).status.success());
    assert!(!rejected.join("manifest.json").exists());
}
