//! Linux read-only collection and conservative diagnostic rules.
use crate::diagnostics::{probe, ssh_args, Probe};
use crate::runner;
use serde::Serialize;
use serde_json::{json, Value};

const BASE: &[(&str, &str)] = &[
    ("linux.kernel", "uname -r"),
    ("linux.os", "cat /etc/os-release"),
    ("linux.storage", "LC_ALL=C df -Pk /"),
    ("linux.inodes", "LC_ALL=C df -Pi /"),
    ("linux.uptime", "cat /proc/uptime"),
    ("linux.memory", "cat /proc/meminfo"),
    ("linux.load", "cat /proc/loadavg"),
    ("linux.network", "cat /proc/net/dev"),
    ("linux.init", "cat /proc/1/comm"),
];

fn percent(total:u64,free:u64)->Option<u64>{
    if total==0 || free>total {return None;}
    Some(((u128::from(total-free)*100)/u128::from(total)) as u64)
}

fn mem_field(raw:&str,key:&str)->Option<u64>{
    let mut rows=raw.lines().filter_map(|l|{
        let (name,rest)=l.split_once(':')?;
        if name!=key{return None;}
        Some(rest)
    });
    let mut words=rows.next()?.split_whitespace();
    let n=words.next()?.parse().ok()?;
    if words.next()!=Some("kB") || words.next().is_some() || rows.next().is_some(){return None;}
    Some(n)
}

fn df_percent(raw:&str)->Option<u64>{
    let mut rows=raw.lines().filter_map(|l|{
        let cols:Vec<_>=l.split_whitespace().collect();
        if cols.len()!=6 || cols[5]!="/"{return None;}
        let n=cols[4].strip_suffix('%')?.parse::<u64>().ok()?;
        (n<=100).then_some(n)
    });
    let v=rows.next()?;
    if rows.next().is_some(){None}else{Some(v)}
}

fn iface_count(raw:&str)->Option<usize>{
    if !raw.contains("Receive") || !raw.contains("Transmit"){return None;}
    let mut count=0;
    for line in raw.lines().skip(2){
        if line.trim().is_empty(){continue;}
        let (name,fields)=line.split_once(':')?;
        if name.trim().is_empty(){return None;}
        let cols:Vec<_>=fields.split_whitespace().collect();
        if cols.len()!=16 || cols.iter().any(|n|n.parse::<u64>().is_err()){return None;}
        count+=1;
    }
    Some(count)
}

fn mark_invalid(p:&mut Probe){
    p.status="unavailable";p.evidence=None;p.error=Some("malformed or unsupported Linux response".into());p.error_code=Some("SR-LINUX-RESPONSE");
}

fn validate(p:&mut Probe){
    if p.status!="ok"{return;}
    let raw=p.evidence.as_deref().unwrap_or_default();
    let valid=match p.id{
        "linux.storage"|"linux.inodes"=>df_percent(raw).is_some(),
        "linux.memory"=>mem_field(raw,"MemTotal").zip(mem_field(raw,"MemAvailable")).and_then(|(t,f)|percent(t,f)).is_some(),
        "linux.uptime"=>raw.split_whitespace().next().and_then(|v|v.parse::<f64>().ok()).is_some_and(|v|v.is_finite()&&v>=0.0),
        "linux.load"=>raw.split_whitespace().take(3).collect::<Vec<_>>().len()==3 && raw.split_whitespace().take(3).all(|v|v.parse::<f64>().is_ok_and(|n|n.is_finite()&&n>=0.0)),
        "linux.os"=>raw.lines().any(|l|l.starts_with("ID=")&&l.len()>3),
        "linux.network"=>iface_count(raw).is_some(),
        _=>true,
    };
    if !valid{mark_invalid(p);}
    else if p.id=="linux.network"{
        p.evidence=Some(json!({"interface_count_including_loopback":iface_count(raw)}).to_string());
    }
}

async fn collect(host:&str,user:&str,port:u16,id:&'static str,cmd:&str,seconds:u64)->Probe{
    let mut p=probe(id,"ssh",ssh_args(host,user,port,cmd),None,seconds).await;
    validate(&mut p);
    p
}

pub async fn health(host:&str,user:&str,port:u16,seconds:u64)->Vec<Probe>{
    let mut out=Vec::new();
    for &(id,cmd) in BASE{
        out.push(collect(host,user,port,id,cmd,seconds).await);
    }
    // systemctl is optional; no failed-unit command on a non-systemd target.
    if out.iter().any(|p|p.id=="linux.init"&&p.status=="ok"&&p.evidence.as_deref()==Some("systemd")){
        out.push(failed_units(host,user,port,seconds).await);
    }
    out
}

fn empty_ok(id:&'static str,result:Result<String,runner::RunError>)->Probe{
    match result{
        Ok(s)=>Probe{id,status:"ok",evidence:Some(s.trim().into()),error:None,error_code:None},
        Err(e)=>Probe{id,status:"unavailable",evidence:None,error:Some(e.message.into()),error_code:Some(e.code)},
    }
}

async fn failed_units(host:&str,user:&str,port:u16,seconds:u64)->Probe{
    let args=ssh_args(host,user,port,"LC_ALL=C SYSTEMD_COLORS=0 systemctl list-units --state=failed --no-legend --no-pager --plain");
    let mut p=empty_ok("linux.failed_units",runner::run("ssh",&args,seconds).await);
    if p.status=="ok"{
        let rows:Vec<_>=p.evidence.as_deref().unwrap_or_default().lines().filter(|l|!l.trim().is_empty()).collect();
        if rows.iter().any(|l|{
            let c:Vec<_>=l.split_whitespace().collect();
            c.len()<4 || c[2]!="failed"
        }){mark_invalid(&mut p);}
        else{
            let names:Vec<_>=rows.iter().filter_map(|l|l.split_whitespace().next()).collect();
            p.evidence=Some(json!({"count":names.len(),"units":names}).to_string());
        }
    }
    p
}

pub async fn logs(host:&str,user:&str,port:u16,seconds:u64)->Probe{
    // Selected metadata only. No MESSAGE, command lines or usernames requested.
    let args=ssh_args(host,user,port,"LC_ALL=C journalctl --system --since='24 hours ago' -p err -n 50 --no-pager -o json --output-fields=PRIORITY,_SYSTEMD_UNIT,__REALTIME_TIMESTAMP");
    let mut p=empty_ok("linux.events",runner::run("ssh",&args,seconds).await);
    if p.status!="ok"{return p;}
    let parsed=(||{
        let mut rows=Vec::new();
        for l in p.evidence.as_deref()?.lines().filter(|l|!l.trim().is_empty()){
            let v:Value=serde_json::from_str(l).ok()?;
            let priority=v["PRIORITY"].as_str()?.parse::<u8>().ok()?;
            if priority>3 || rows.len()>=50{return None;}
            let timestamp=v["__REALTIME_TIMESTAMP"].as_str()?.parse::<u64>().ok()?;
            rows.push(json!({"priority":priority,"timestamp_us":timestamp,"unit":v["_SYSTEMD_UNIT"].as_str()}));
        }
        Some(json!(rows))
    })();
    if let Some(v)=parsed{p.evidence=Some(v.to_string());}else{mark_invalid(&mut p);}
    p
}

pub async fn packages(host:&str,user:&str,port:u16,seconds:u64)->Probe{
    // Detect tools only, not package health. Never invoke a package transaction.
    let cmd="for x in dpkg apt-get rpm dnf yum pacman apk zypper; do if command -v \"$x\" >/dev/null 2>&1; then printf '%s\\n' \"$x\"; fi; done";
    let args=ssh_args(host,user,port,cmd);
    let mut p=empty_ok("linux.package_tools",runner::run("ssh",&args,seconds).await);
    if p.status=="ok"{
        let tools:Vec<_>=p.evidence.as_deref().unwrap_or_default().lines().filter(|s|!s.is_empty()).collect();
        if tools.iter().any(|s|!matches!(*s,"dpkg"|"apt-get"|"rpm"|"dnf"|"yum"|"pacman"|"apk"|"zypper")){mark_invalid(&mut p);}
        else{p.evidence=Some(json!({"tools":tools,"health":"not assessed"}).to_string());}
    }
    p
}

#[derive(Serialize)]
pub struct Finding{
    id:&'static str,severity:&'static str,probe:&'static str,summary:&'static str,
    observed:u64,unit:&'static str,recommendation:&'static str,
}

pub fn findings(probes:&[Probe])->Vec<Finding>{
    let mut out=Vec::new();
    for p in probes.iter().filter(|p|p.status=="ok"){
        let Some(raw)=p.evidence.as_deref() else{continue;};
        let (id,summary,value,threshold,unit,advice)=match p.id{
            "linux.storage"=>("SR-LINUX-DISK-HIGH","High root filesystem utilization",df_percent(raw),90,"percent","Back up important data and review filesystem usage."),
            "linux.inodes"=>("SR-LINUX-INODES-HIGH","High root filesystem inode utilization",df_percent(raw),90,"percent","Review inode usage before removing any files."),
            "linux.memory"=>("SR-LINUX-MEM-HIGH","Low available memory",mem_field(raw,"MemTotal").zip(mem_field(raw,"MemAvailable")).and_then(|(t,f)|percent(t,f)),95,"percent","Review resource usage over time; one sample is not proof of failure."),
            "linux.failed_units"=>("SR-LINUX-UNIT-FAILED","systemd reports failed units",serde_json::from_str::<Value>(raw).ok().and_then(|v|v["count"].as_u64()),1,"units","Review each failed unit and its logs before restarting anything."),
            _=>continue,
        };
        if let Some(n)=value.filter(|n|*n>=threshold){
            out.push(Finding{id,severity:"warning",probe:p.id,summary,observed:n,unit,recommendation:advice});
        }
    }
    out
}

pub fn plan(probes:&[Probe])->Value{
    let items=findings(probes);
    json!({"mode":"advisory-only","executable":false,"steps":items.iter().map(|f|f.recommendation).collect::<Vec<_>>(),"unavailable_probes":probes.iter().filter(|p|p.status!="ok").map(|p|p.id).collect::<Vec<_>>(),"note":"No repair commands executed. Empty findings do not establish system health."})
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn memory_requires_available_and_total(){
        let raw="MemTotal: 100 kB\nMemAvailable: 4 kB";
        assert_eq!(percent(mem_field(raw,"MemTotal").unwrap(),mem_field(raw,"MemAvailable").unwrap()),Some(96));
        assert_eq!(mem_field("MemAvailable: 5 kB\nMemAvailable: 6 kB","MemAvailable"),None);
        assert_eq!(percent(0,0),None);
        assert_eq!(percent(10,11),None);
    }
    #[test]
    fn root_only_df(){
        assert_eq!(df_percent("/dev/a 100 95 5 95% /"),Some(95));
        assert_eq!(df_percent("/dev/a 100 95 5 95% /home"),None);
        assert_eq!(df_percent("/dev/a 100 95 5 101% /"),None);
    }
    #[test]
    fn unavailable_data_does_not_produce_warning(){
        let mut p=Probe{id:"linux.storage",status:"ok",evidence:Some("/dev/a 100 95 5 95% /".into()),error:None,error_code:None};
        assert_eq!(findings(std::slice::from_ref(&p))[0].id,"SR-LINUX-DISK-HIGH");
        p.status="unavailable";
        assert!(findings(&[p]).is_empty());
        assert_eq!(plan(&[])["executable"],false);
    }
    #[test]
    fn network_summary_requires_valid_counters(){
        let raw="Inter-| Receive | Transmit\nface | counters\nlo: 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0";
        assert_eq!(iface_count(raw),Some(1));
        assert_eq!(iface_count("bad"),None);
    }
}
