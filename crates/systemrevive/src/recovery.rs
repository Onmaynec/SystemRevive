//! Narrow, explicitly approved recovery operation. No arbitrary commands.
use crate::{apps, diagnostics::adb_args, profile::Device, runner};
use serde::Serialize;
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::{fs::{File,OpenOptions},io::Write,path::Path,time::{SystemTime,UNIX_EPOCH}};

#[derive(Debug,PartialEq,Eq,Serialize)]
struct AppState { version_code:u64, stopped:bool }

fn parse_state(package:&str,raw:&str)->Option<AppState>{
    let header=format!("Package [{package}]");
    let mut active=false;
    let mut version=None;
    let mut stopped=None;
    for line in raw.lines(){
        let t=line.trim();
        if t.starts_with("Package ["){
            if active{break;}
            active=t.starts_with(&header);
            continue;
        }
        if !active{continue;}
        if let Some(v)=t.strip_prefix("versionCode="){
            if version.is_some(){return None;}
            version=Some(v.split_whitespace().next()?.parse::<u64>().ok()?);
        }
        if let Some(row)=t.strip_prefix("User 0:"){
            if stopped.is_some(){return None;}
            let mut fields=row.split_whitespace().filter_map(|x|x.strip_prefix("stopped="));
            let s=match fields.next()?{"true"=>true,"false"=>false,_=>return None};
            if fields.next().is_some(){return None;}
            let mut installed=row.split_whitespace().filter_map(|x|x.strip_prefix("installed="));
            if installed.next()!=Some("true")||installed.next().is_some(){return None;}
            stopped=Some(s);
        }
    }
    Some(AppState{version_code:version?,stopped:stopped?})
}

#[derive(Serialize)]
pub struct Preview {
    operation:&'static str,
    device:String,
    package:String,
    android_user:u32,
    target_binding:String,
    version_code:u64,
    stopped:bool,
    pub confirmation:String,
    risk:&'static str,
    rollback:&'static str,
}

async fn adb(serial:&str,args:&[&str],seconds:u64)->Result<String,String>{
    runner::run("adb",&adb_args(serial,args),seconds).await.map_err(|e|format!("{}: {}",e.code,e.message))
}

async fn preflight(serial:&str,package:&str,seconds:u64)->Result<(String,AppState),String>{
    if adb(serial,&["get-state"],seconds).await?.trim()!="device" {return Err("ADB target not ready".into());}
    if adb(serial,&["shell","am","get-current-user"],seconds).await?.trim()!="0" {return Err("only current Android user 0 is supported".into());}
    let hardware=adb(serial,&["shell","getprop","ro.serialno"],seconds).await?;
    let hardware=hardware.trim();
    if !crate::profile::token(hardware,"_.:-") || hardware.eq_ignore_ascii_case("unknown") {return Err("stable reported hardware serial unavailable; refusing recovery".into());}
    let third_party=adb(serial,&["shell","pm","list","packages","-3","--user","0"],seconds).await?;
    let marker=format!("package:{package}");
    if !third_party.lines().any(|s|s.trim()==marker){return Err("package is not verified as third-party for user 0".into());}
    let raw=adb(serial,&["shell","dumpsys","package",package],seconds).await?;
    let state=parse_state(package,&raw).ok_or("cannot verify package version and user 0 stopped state")?;
    let binding=format!("{:x}",Sha256::digest(serde_json::to_vec(&(serial,hardware)).map_err(|_|"cannot encode target")?));
    Ok((binding,state))
}

pub async fn preview(d:&Device,id:&str,package:&str,seconds:u64)->Result<Preview,String>{
    if !apps::valid_package(package){return Err("invalid Android package name".into());}
    let Device::Adb{serial}=d else{return Err("recovery operation requires an Android ADB profile".into());};
    let (binding,state)=preflight(serial,package,seconds).await?;
    if state.stopped{return Err("package already reports stopped; no action needed".into());}
    let confirmation=format!("{:x}",Sha256::digest(serde_json::to_vec(&("systemrevive-recovery-v1",id,package,&binding,&state)).map_err(|_|"cannot encode preview")?));
    Ok(Preview{operation:"android_force_stop",device:id.into(),package:package.into(),android_user:0,target_binding:binding,version_code:state.version_code,stopped:state.stopped,confirmation,
        risk:"Stops the selected app; unsaved work and background activity can be lost. Save work first.",
        rollback:"No automatic rollback; reopen the app manually. Stopped state does not prove the original fault is fixed."})
}

fn now()->Result<u64,String>{SystemTime::now().duration_since(UNIX_EPOCH).map(|v|v.as_secs()).map_err(|_|"invalid controller clock".into())}
fn journal_open(path:&Path)->Result<File,String>{
    let mut opts=OpenOptions::new();opts.write(true).create_new(true);
    #[cfg(unix)]
    {use std::os::unix::fs::OpenOptionsExt;opts.mode(0o600);}
    opts.open(path).map_err(|_|"cannot create new journal; existing files are never overwritten".into())
}
fn record(f:&mut File,event:&str,detail:Value)->Result<(),String>{
    let v=json!({"journal_version":1,"unix_time":now()?,"event":event,"detail":detail});
    let raw=serde_json::to_vec(&v).map_err(|_|"cannot encode journal")?;
    f.write_all(&raw).and_then(|_|f.write_all(b"\n")).and_then(|_|f.sync_all()).map_err(|_|"cannot persist recovery journal".into())
}

pub async fn execute(d:&Device,id:&str,package:&str,confirmation:&str,journal:&Path,seconds:u64)->Result<(Value,bool),String>{
    let approved=preview(d,id,package,seconds).await?;
    if approved.confirmation!=confirmation{return Err("confirmation mismatch; generate a fresh preview and review it".into());}
    let Device::Adb{serial}=d else{return Err("invalid target".into());};
    let mut log=journal_open(journal)?;
    record(&mut log,"approved",json!(&approved))?;
    // Revalidate after creating the journal and immediately before dispatch.
    let fresh=match preview(d,id,package,seconds).await{
        Ok(v) if v.confirmation==confirmation=>v,
        _=>{record(&mut log,"aborted_before_dispatch",json!({"reason":"preflight changed or failed"}))?;return Err("preflight changed; no action sent".into());}
    };
    record(&mut log,"dispatching",json!({"operation":fresh.operation,"package":package,"user":0}))?;
    #[cfg(unix)]
    {
        let parent=journal.parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or_else(||Path::new("."));
        if File::open(parent).and_then(|f|f.sync_all()).is_err(){
            record(&mut log,"aborted_before_dispatch",json!({"reason":"journal parent sync failed"}))?;
            return Err("cannot sync journal parent; no action sent".into());
        }
    }
    // Once dispatch begins, cancellation/timeout may leave an unknown target state.
    let result=adb(serial,&["shell","am","force-stop","--user","0",package],seconds).await;
    let (status,ok,detail)=match result{
        Err(e)=>("outcome_unknown",false,json!({"reason":e,"retry":"inspect target manually; do not retry blindly"})),
        Ok(_)=>match preflight(serial,package,seconds).await{
            Ok((binding,state)) if binding==fresh.target_binding&&state.version_code==fresh.version_code&&state.stopped=>
                ("stopped_state_verified",true,json!({"stopped":true,"fault_resolved":null})),
            _=>("verification_inconclusive",false,json!({"reason":"target identity, version or stopped state could not be verified","retry":"inspect target manually"})),
        },
    };
    if record(&mut log,status,detail.clone()).is_err(){
        return Err("action may have occurred; final journal write failed; inspect target manually".into());
    }
    Ok((json!({"schema_version":1,"recovery":{"status":status,"operation":"android_force_stop","device":id,"package":package,"detail":detail,"journal":journal},"sensitive":true}),ok))
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn stopped_state_requires_exact_package_and_user(){
        let raw="Package [example.app] (abc):\n versionCode=42 minSdk=23\n User 0: installed=true stopped=false\n User 10: installed=true stopped=true";
        assert_eq!(parse_state("example.app",raw),Some(AppState{version_code:42,stopped:false}));
        assert!(parse_state("other.app",raw).is_none());
        assert!(parse_state("example.app",&raw.replace("installed=true stopped=false","installed=false stopped=false")).is_none());
    }
    #[test]
    fn rejects_missing_or_ambiguous_state(){
        assert!(parse_state("example.app","Package [example.app]\n versionCode=42\n User 0: installed=true installed=false stopped=false").is_none());
        assert!(parse_state("example.app","Package [example.app]\n versionCode=42").is_none());
        assert!(parse_state("example.app","Package [example.app]\n versionCode=42\n User 0: installed=true stopped=true stopped=false").is_none());
    }
}
