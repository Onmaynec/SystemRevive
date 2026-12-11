//! Common diagnostic rules, evidence coverage and non-executable recovery advice.
use crate::{android, linux, windows, diagnostics::Probe, profile::{Device, Platform}};
use serde::Serialize;
use serde_json::{json,Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all="lowercase")]
pub enum Target { Android, Windows, Linux }

impl Target {
    pub fn of(d:&Device)->Self {
        match d {
            Device::Adb{..}=>Self::Android,
            Device::Ssh{platform:Platform::Windows,..}=>Self::Windows,
            Device::Ssh{platform:Platform::Linux,..}=>Self::Linux,
            Device::Ssh{platform:Platform::Android,..}=>Self::Android,
        }
    }
    fn identity(self)->&'static str {
        if self==Self::Android {"adb.state"} else {"ssh.platform"}
    }
    fn expected(self)->&'static [&'static str] {
        match self {
            Self::Android=> &["adb.state","android.release","android.sdk","android.model","android.security_patch","android.abi","android.uptime","android.storage","android.battery","android.memory","android.verified_boot"],
            Self::Windows=> &["ssh.platform","windows.os","windows.disk","windows.services","windows.reboot"],
            Self::Linux=> &["ssh.platform","linux.kernel","linux.os","linux.storage","linux.inodes","linux.uptime","linux.memory","linux.load","linux.network","linux.init"],
        }
    }
}

#[derive(Clone,Copy,Debug,Serialize)]
#[serde(rename_all="snake_case")]
pub enum Severity { Warning }

#[derive(Clone,Copy,Debug,Serialize)]
#[serde(rename_all="snake_case")]
enum Comparison { AtMost, AtLeast }

#[derive(Clone,Copy,Serialize)]
pub struct Rule {
    pub id:&'static str,
    pub platform:Target,
    pub probe:&'static str,
    pub severity:Severity,
    pub summary:&'static str,
    pub threshold:i128,
    pub unit:&'static str,
    comparison:Comparison,
    pub recommendation:&'static str,
}

const fn rule(id:&'static str,platform:Target,probe:&'static str,summary:&'static str,threshold:i128,unit:&'static str,comparison:Comparison,recommendation:&'static str)->Rule{
    Rule{id,platform,probe,severity:Severity::Warning,summary,threshold,unit,comparison,recommendation}
}

pub const RULES:&[Rule]=&[
    rule("SR-AND-BAT-LOW",Target::Android,"android.battery","Low battery level",15,"percent",Comparison::AtMost,"Charge the target before maintenance."),
    rule("SR-AND-BAT-HOT",Target::Android,"android.battery","Elevated reported battery temperature",450,"tenths_celsius",Comparison::AtLeast,"Allow the device to cool; verify the reading and vendor guidance."),
    rule("SR-AND-STORAGE-HIGH",Target::Android,"android.storage","High data partition utilization",90,"percent",Comparison::AtLeast,"Review storage and back up important files before removing anything."),
    rule("SR-WIN-DISK-HIGH",Target::Windows,"windows.disk","High system volume utilization",90,"percent",Comparison::AtLeast,"Back up important data and review storage before deleting anything."),
    rule("SR-WIN-MEM-HIGH",Target::Windows,"windows.os","High physical memory utilization",95,"percent",Comparison::AtLeast,"Review resource usage; a single sample is not proof of a memory fault."),
    rule("SR-WIN-REBOOT-PENDING",Target::Windows,"windows.reboot","A servicing reboot marker is present",1,"marker",Comparison::AtLeast,"Save work and arrange an approved maintenance window; do not reboot automatically."),
    rule("SR-LINUX-DISK-HIGH",Target::Linux,"linux.storage","High root filesystem utilization",90,"percent",Comparison::AtLeast,"Back up important data and review filesystem usage."),
    rule("SR-LINUX-INODES-HIGH",Target::Linux,"linux.inodes","High root filesystem inode utilization",90,"percent",Comparison::AtLeast,"Review inode usage before removing any files."),
    rule("SR-LINUX-MEM-HIGH",Target::Linux,"linux.memory","Low available memory",95,"percent",Comparison::AtLeast,"Review resource usage over time; one sample is not proof of failure."),
    rule("SR-LINUX-UNIT-FAILED",Target::Linux,"linux.failed_units","systemd reports failed units",1,"units",Comparison::AtLeast,"Review each failed unit and its logs before restarting anything."),
];

#[derive(Debug,Serialize)]
pub struct Finding {
    pub id:&'static str,
    pub severity:Severity,
    pub probe:&'static str,
    pub summary:&'static str,
    pub observed:i128,
    pub unit:&'static str,
    pub recommendation:&'static str,
}

#[derive(Debug,Serialize,PartialEq,Eq)]
#[serde(rename_all="snake_case")]
enum RuleState { Triggered, NotTriggered, Unknown, NotApplicable, NotRequested }

#[derive(Serialize)]
struct Outcome {
    id:&'static str, probe:&'static str, state:RuleState, observed:Option<i128>,
}

#[derive(Serialize)]
struct Coverage {
    expected:usize, available:usize, unavailable:Vec<&'static str>, not_run:Vec<&'static str>,
    conditional_unknown:Vec<&'static str>, complete:bool,
}

#[derive(Serialize)]
pub struct Assessment {
    pub platform:Target,
    scope:&'static str,
    coverage:Coverage,
    rules:Vec<Outcome>,
    pub findings:Vec<Finding>,
    verdict:&'static str,
}

fn evidence<'a>(probes:&'a [Probe],id:&str)->Option<&'a str>{
    let mut matches=probes.iter().filter(|p|p.id==id);
    let p=matches.next()?;
    if matches.next().is_some()||p.status!="ok"{return None;}
    p.evidence.as_deref()
}

fn measurement(rule:&Rule,raw:&str)->Option<i128>{
    match rule.id {
        "SR-AND-BAT-LOW"=>android::battery(raw).map(|(v,_)|i128::from(v)),
        "SR-AND-BAT-HOT"=>android::battery(raw)?.1.map(i128::from),
        "SR-AND-STORAGE-HIGH"=>android::storage_percent(raw).map(i128::from),
        "SR-LINUX-DISK-HIGH"|"SR-LINUX-INODES-HIGH"=>linux::df_percent(raw).map(i128::from),
        "SR-LINUX-MEM-HIGH"=>linux::percent(linux::mem_field(raw,"MemTotal")?,linux::mem_field(raw,"MemAvailable")?).map(i128::from),
        "SR-LINUX-UNIT-FAILED"=>{
            let v:Value=serde_json::from_str(raw).ok()?;
            let count=v["count"].as_u64()?;
            let names=v["units"].as_array()?;
            if count!=names.len() as u64||names.iter().any(|n|!n.as_str().is_some_and(|s|!s.is_empty())){return None;}
            Some(i128::from(count))
        }
        "SR-WIN-DISK-HIGH"|"SR-WIN-MEM-HIGH"|"SR-WIN-REBOOT-PENDING"=>{
            let v:Value=serde_json::from_str(raw).ok()?;
            if !windows::valid(rule.probe,&v){return None;}
            match rule.id{
                "SR-WIN-DISK-HIGH"=>windows::ratio(v["total_bytes"].as_u64()?,v["free_bytes"].as_u64()?).map(i128::from),
                "SR-WIN-MEM-HIGH"=>windows::ratio(v["total_kib"].as_u64()?,v["free_kib"].as_u64()?).map(i128::from),
                _=>Some(if v["cbs"]==true||v["update"]==true{1}else{0}),
            }
        }
        _=>None,
    }
}

pub fn evaluate(platform:Target,full:bool,probes:&[Probe])->Assessment{
    let mut expected=if full{platform.expected().to_vec()}else{vec![platform.identity()]};
    let init=if platform==Target::Linux{evidence(probes,"linux.init")}else{None};
    let mut conditional_unknown=Vec::new();
    if full&&platform==Target::Linux{
        match init{
            Some("systemd")=>expected.push("linux.failed_units"),
            None|Some("")=>conditional_unknown.push("linux.failed_units"),
            _=>{}
        }
    }
    let mut coverage=Coverage{expected:expected.len(),available:0,unavailable:vec![],not_run:vec![],conditional_unknown,complete:false};
    for id in expected{
        let count=probes.iter().filter(|p|p.id==id).count();
        if count==0{coverage.not_run.push(id);}
        else if evidence(probes,id).is_some(){coverage.available+=1;}
        else{coverage.unavailable.push(id);}
    }
    coverage.complete=coverage.available==coverage.expected&&coverage.conditional_unknown.is_empty();
    let mut findings=Vec::new();
    let mut rules=Vec::new();
    for r in RULES.iter().filter(|r|r.platform==platform){
        let mut observed=None;
        let state=if !full{RuleState::NotRequested}
        else if r.probe=="linux.failed_units"&&init.is_some_and(|s|!s.is_empty()&&s!="systemd"){RuleState::NotApplicable}
        else if let Some(v)=evidence(probes,r.probe).and_then(|raw|measurement(r,raw)){
            observed=Some(v);
            let triggered=match r.comparison{Comparison::AtMost=>v<=r.threshold,Comparison::AtLeast=>v>=r.threshold};
            if triggered{
                findings.push(Finding{id:r.id,severity:r.severity,probe:r.probe,summary:r.summary,observed:v,unit:r.unit,recommendation:r.recommendation});
                RuleState::Triggered
            }else{RuleState::NotTriggered}
        }else{RuleState::Unknown};
        rules.push(Outcome{id:r.id,probe:r.probe,state,observed});
    }
    let verdict=if !full{"connection_check_only"}else if !findings.is_empty(){"warnings_detected"}else if !coverage.complete||rules.iter().any(|r|r.state==RuleState::Unknown){"inconclusive"}else{"no_configured_threshold_triggered"};
    Assessment{platform,scope:if full{"diagnose"}else{"check"},coverage,rules,findings,verdict}
}

impl Assessment{
    pub fn complete(&self)->bool{
        self.coverage.complete&&!self.rules.iter().any(|r|r.state==RuleState::Unknown)
    }
    pub fn plan(&self)->Value{
        json!({"mode":"advisory-only","executable":false,
            "steps":self.findings.iter().map(|f|json!({"finding_id":f.id,"evidence":f.probe,"recommendation":f.recommendation})).collect::<Vec<_>>(),
            "coverage_complete":self.complete(),"unknown_rules":self.rules.iter().filter(|r|r.state==RuleState::Unknown).map(|r|r.id).collect::<Vec<_>>(),
            "note":"Review findings and missing evidence. No repair executed; absence of warnings is not a health guarantee."})
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn p(id:&'static str,raw:&str)->Probe{Probe{id,status:"ok",evidence:Some(raw.into()),error:None,error_code:None}}
    #[test]
    fn failed_connection_is_incomplete(){
        let a=evaluate(Target::Android,true,&[]);
        assert!(!a.complete());assert_eq!(a.coverage.not_run.len(),11);assert_eq!(a.verdict,"inconclusive");
        assert!(a.rules.iter().all(|r|r.state==RuleState::Unknown));
    }
    #[test]
    fn missing_temperature_not_a_pass(){
        let a=evaluate(Target::Android,true,&[p("android.battery","level: 5\nscale: 100")]);
        assert_eq!(a.findings.len(),1);assert_eq!(a.rules[1].state,RuleState::Unknown);
    }
    #[test]
    fn check_does_not_evaluate_rules(){
        let a=evaluate(Target::Windows,false,&[p("ssh.platform","Win32NT")]);
        assert!(a.complete());assert!(a.rules.iter().all(|r|r.state==RuleState::NotRequested));
    }
    #[test]
    fn conditional_systemd_rule(){
        let a=evaluate(Target::Linux,true,&[p("linux.init","init")]);
        assert_eq!(a.rules[3].state,RuleState::NotApplicable);
        let a=evaluate(Target::Linux,true,&[p("linux.init","systemd")]);
        assert!(a.coverage.not_run.contains(&"linux.failed_units"));
    }
    #[test]
    fn duplicate_evidence_not_trusted(){
        let a=evaluate(Target::Android,true,&[p("android.storage","/dev/a 100 95 5 95% /data"),p("android.storage","/dev/a 100 5 95 5% /data")]);
        assert!(a.findings.is_empty());assert_eq!(a.rules[2].state,RuleState::Unknown);
    }
    #[test]
    fn plan_never_executable_and_catalog_unique(){
        let mut ids=std::collections::BTreeSet::new();
        assert!(RULES.iter().all(|r|ids.insert(r.id)));
        let a=evaluate(Target::Windows,true,&[p("windows.disk",r#"{"drive":"C:","total_bytes":100,"free_bytes":5}"#)]);
        assert_eq!(a.findings[0].id,"SR-WIN-DISK-HIGH");assert_eq!(a.plan()["executable"],false);
    }
}
