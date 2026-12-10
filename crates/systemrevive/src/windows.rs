//! Windows read-only collectors and evidence-based advisory plans.
use crate::diagnostics::{powershell, ssh_args, probe, Probe};
use serde::Serialize;
use serde_json::Value;

const OS: &str = "$o=Get-CimInstance Win32_OperatingSystem; [pscustomobject]@{version=[string]$o.Version;build=[string]$o.BuildNumber;total_kib=[uint64]$o.TotalVisibleMemorySize;free_kib=[uint64]$o.FreePhysicalMemory}|ConvertTo-Json -Compress";
const DISK: &str = "$d=Get-CimInstance Win32_LogicalDisk -Filter ('DeviceID=' + [char]39 + $env:SystemDrive + [char]39); if(-not $d){throw 'System volume unavailable'}; [pscustomobject]@{drive=[string]$d.DeviceID;total_bytes=[uint64]$d.Size;free_bytes=[uint64]$d.FreeSpace}|ConvertTo-Json -Compress";
const SERVICES: &str = "$names=@('wuauserv','BITS','EventLog','Winmgmt','CryptSvc'); $items=@(Get-Service | Where-Object {$names -contains $_.Name} | ForEach-Object {[pscustomobject]@{name=$_.Name;status=$_.Status.ToString();start_type=$_.StartType.ToString()}}); ConvertTo-Json -InputObject $items -Compress";
const EVENTS: &str = "$q=@{LogName='System';Level=1,2;StartTime=(Get-Date).AddHours(-24)}; try {$items=@(Get-WinEvent -FilterHashtable $q -MaxEvents 50 -ErrorAction Stop | ForEach-Object {[pscustomobject]@{id=$_.Id;level=$_.Level;provider=$_.ProviderName;utc=$_.TimeCreated.ToUniversalTime().ToString('o')}})} catch {if($_.FullyQualifiedErrorId -like 'NoMatchingEventsFound*'){$items=@()}else{throw}}; ConvertTo-Json -InputObject $items -Compress";
const REBOOT: &str = "[pscustomobject]@{cbs=(Test-Path 'HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Component Based Servicing\\RebootPending');update=(Test-Path 'HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\WindowsUpdate\\Auto Update\\RebootRequired')}|ConvertTo-Json -Compress";

fn ratio(total: u64, free: u64) -> Option<u64> {
    if total == 0 || free > total { return None; }
    Some(((u128::from(total-free)*100)/u128::from(total)) as u64)
}

fn valid(id: &str, v: &Value) -> bool {
    match id {
        "windows.os" => v["version"].as_str().is_some_and(|s| !s.is_empty()) && v["build"].as_str().is_some_and(|s| !s.is_empty()) && v["total_kib"].as_u64().zip(v["free_kib"].as_u64()).and_then(|(t,f)|ratio(t,f)).is_some(),
        "windows.disk" => v["drive"].as_str().is_some_and(|s| s.len()==2 && s.as_bytes()[0].is_ascii_alphabetic() && s.ends_with(':')) && v["total_bytes"].as_u64().zip(v["free_bytes"].as_u64()).and_then(|(t,f)|ratio(t,f)).is_some(),
        "windows.services" => v.as_array().is_some_and(|a| a.len()<=5 && a.iter().all(|x| x["name"].as_str().is_some_and(|s| matches!(s,"wuauserv"|"BITS"|"EventLog"|"Winmgmt"|"CryptSvc")) && x["status"].as_str().is_some() && x["start_type"].as_str().is_some())),
        "windows.events" => v.as_array().is_some_and(|a| a.len()<=50 && a.iter().all(|x| x["id"].as_u64().is_some() && matches!(x["level"].as_u64(),Some(1|2)) && x["provider"].as_str().is_some() && x["utc"].as_str().is_some())),
        "windows.reboot" => v["cbs"].is_boolean() && v["update"].is_boolean(),
        _ => false,
    }
}

async fn collect(host: &str,user: &str,port:u16,id: &'static str,script:&str,seconds:u64) -> Probe {
    let mut p=probe(id,"ssh",ssh_args(host,user,port,&powershell(script)),None,seconds).await;
    if p.status=="ok" {
        let parsed=p.evidence.as_deref().and_then(|s|serde_json::from_str::<Value>(s.trim_start_matches('\u{feff}')).ok());
        if let Some(v)=parsed.filter(|v|valid(id,v)) {
            p.evidence=Some(v.to_string());
        } else {
            p.status="unavailable";p.evidence=None;p.error=Some("unsupported or malformed Windows response".into());p.error_code=Some("SR-WIN-RESPONSE");
        }
    }
    p
}

pub async fn health(host:&str,user:&str,port:u16,seconds:u64)->Vec<Probe>{
    let mut out=Vec::new();
    for (id,script) in [("windows.os",OS),("windows.disk",DISK),("windows.services",SERVICES),("windows.reboot",REBOOT)] {
        out.push(collect(host,user,port,id,script,seconds).await);
    }
    out
}

pub async fn events(host:&str,user:&str,port:u16,seconds:u64)->Probe{
    collect(host,user,port,"windows.events",EVENTS,seconds).await
}

#[derive(Serialize)]
pub struct Finding {
    id: &'static str,
    severity: &'static str,
    probe: &'static str,
    summary: &'static str,
    observed: u64,
    unit: &'static str,
    recommendation: &'static str,
}

pub fn findings(probes:&[Probe])->Vec<Finding>{
    let mut out=Vec::new();
    for p in probes.iter().filter(|p|p.status=="ok") {
        let Some(v)=p.evidence.as_deref().and_then(|s|serde_json::from_str::<Value>(s).ok()) else {continue;};
        if !valid(p.id,&v){continue;}
        match p.id {
            "windows.disk"|"windows.os"=>{
                let (t,f,id,summary,threshold,advice)=if p.id=="windows.disk" {
                    ("total_bytes","free_bytes","SR-WIN-DISK-HIGH","High system volume utilization",90,"Back up important data and review storage before deleting anything.")
                } else {
                    ("total_kib","free_kib","SR-WIN-MEM-HIGH","High physical memory utilization",95,"Review resource usage; a single sample is not proof of a memory fault.")
                };
                if let Some(n)=v[t].as_u64().zip(v[f].as_u64()).and_then(|(t,f)|ratio(t,f)).filter(|n|*n>=threshold){
                    out.push(Finding{id,severity:"warning",probe:p.id,summary,observed:n,unit:"percent",recommendation:advice});
                }
            }
            "windows.reboot" if v["cbs"]==true || v["update"]==true => out.push(Finding{id:"SR-WIN-REBOOT-PENDING",severity:"warning",probe:p.id,summary:"A servicing reboot marker is present",observed:1,unit:"marker",recommendation:"Save work and arrange an approved maintenance window; do not reboot automatically."}),
            _=>{}
        }
    }
    out
}

pub fn plan(probes:&[Probe])->Value{
    let items=findings(probes);
    let unavailable:Vec<_>=probes.iter().filter(|p|p.status!="ok").map(|p|p.id).collect();
    serde_json::json!({"mode":"advisory-only","executable":false,"steps":items.iter().map(|f|f.recommendation).collect::<Vec<_>>(),"unavailable_probes":unavailable,"note":"Review evidence first. No repair commands are executed. Empty findings are not a health verdict."})
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn arithmetic_and_invalid_data(){
        assert_eq!(ratio(100,5),Some(95));
        assert_eq!(ratio(0,0),None);
        assert_eq!(ratio(10,11),None);
        assert_eq!(ratio(u64::MAX,0),Some(100));
        assert!(!valid("windows.disk",&serde_json::json!({"drive":"C:","total_bytes":0,"free_bytes":0})));
    }
    #[test]
    fn disk_and_reboot_findings_are_evidence_based(){
        let mut p=Probe{id:"windows.disk",status:"ok",evidence:Some(r#"{"drive":"D:","total_bytes":100,"free_bytes":5}"#.into()),error:None,error_code:None};
        assert_eq!(findings(std::slice::from_ref(&p))[0].id,"SR-WIN-DISK-HIGH");
        p.status="unavailable";
        assert!(findings(&[p]).is_empty());
        assert_eq!(plan(&[])["executable"],false);
    }
    #[test]
    fn event_schema_rejects_unexpected_shape(){
        assert!(valid("windows.events",&serde_json::json!([])));
        assert!(!valid("windows.events",&serde_json::json!([{"id":1,"level":4}])));
    }
}
