//! Single-file rescue from explicitly authorized Linux/Android targets.
//! The manifest is a completion marker, not a signature or filesystem snapshot.
use crate::{diagnostics, profile::{Device, Platform}, runner};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs, io::{Read, Write}, path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};
use tokio::io::AsyncReadExt;

const PAYLOAD: &str = "payload.bin";
const MANIFEST: &str = "manifest.json";
const MAX_BYTES: u64 = 1024 * 1024 * 1024;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub schema_version: u32,
    pub device: String,
    pub transport: String,
    pub source: String,
    pub bytes: u64,
    pub sha256: String,
    pub remote_sha256_before: String,
    pub remote_sha256_after: String,
    pub completed_unix: u64,
    pub integrity: String,
}

// Intentionally conservative POSIX path subset. Spaces are allowed; shell
// expansion, traversal, control bytes and non-ASCII characters are not.
fn valid_source(path: &str) -> bool {
    path.len() <= 1024 && path.starts_with('/') &&
        path[1..].split('/').all(|part| !part.is_empty() && part != "." && part != ".." &&
            part.bytes().all(|c| c.is_ascii_alphanumeric() || b"._- ()".contains(&c)))
}
fn valid_hash(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn parse_hash(raw: &str, source: &str) -> Result<String, String> {
    let mut lines = raw.lines();
    let line = lines.next().ok_or("empty remote checksum")?;
    if lines.next().is_some() { return Err("unexpected remote checksum lines".into()); }
    let (hash, rest) = line.split_once(' ').ok_or("invalid remote checksum")?;
    let expected_text = format!(" {source}");
    let expected_binary = format!("*{source}");
    if !valid_hash(hash) || (rest != expected_text && rest != expected_binary) {
        return Err("invalid remote checksum or source mismatch".into());
    }
    Ok(hash.into())
}
fn command(d: &Device, script: &str) -> Result<(&'static str, Vec<String>), String> {
    match d {
        Device::Ssh { platform: Platform::Linux, host, user, port } =>
            Ok(("ssh", diagnostics::ssh_args(host, user, *port, script))),
        Device::Adb { serial } =>
            Ok(("adb", diagnostics::adb_args(serial, &["shell", "-T", script]))),
        _ => Err("file rescue currently supports Linux SSH and Android ADB only".into()),
    }
}
fn error_text(e: runner::RunError) -> String { format!("{}: {}", e.code, e.message) }

async fn remote_hash(d: &Device, source: &str, seconds: u64) -> Result<String, String> {
    let script = format!("test -f '{source}' && test ! -L '{source}' && sha256sum '{source}'");
    let (program, args) = command(d, &script)?;
    parse_hash(&runner::run(program, &args, seconds).await.map_err(error_text)?, source)
}

struct NewBackup { path: PathBuf, committed: bool }
impl NewBackup {
    fn create(path: &Path) -> Result<Self, String> {
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        { use std::os::unix::fs::DirBuilderExt; builder.mode(0o700); }
        builder.create(path).map_err(|_| "cannot create new backup directory; existing paths are never reused")?;
        Ok(Self { path:path.into(), committed:false })
    }
}
impl Drop for NewBackup {
    fn drop(&mut self) {
        if !self.committed {
            // No recursive deletion; only our fixed output names in a newly created directory.
            let _ = fs::remove_file(self.path.join(MANIFEST));
            let _ = fs::remove_file(self.path.join(PAYLOAD));
            let _ = fs::remove_dir(&self.path);
        }
    }
}
fn create_private(path: &Path) -> Result<fs::File, String> {
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    { use std::os::unix::fs::OpenOptionsExt; opts.mode(0o600); }
    opts.open(path).map_err(|_| "cannot create backup output".into())
}
fn regular(path: &Path) -> Result<fs::File, String> {
    let meta=fs::symlink_metadata(path).map_err(|_| "backup file missing")?;
    if !meta.file_type().is_file() { return Err("backup entry must be a regular file, not a symlink".into()); }
    let file=fs::File::open(path).map_err(|_| "cannot read backup file")?;
    if !file.metadata().map_err(|_| "cannot inspect backup file")?.is_file() {
        return Err("backup entry must be a regular file".into());
    }
    Ok(file)
}
async fn hash_local(file: fs::File, limit:u64)->Result<(u64,String),String>{
    let mut file=tokio::fs::File::from_std(file);
    let mut total=0u64;
    let mut hash=Sha256::new();
    let mut buf=[0u8;32768];
    loop{
        let n=file.read(&mut buf).await.map_err(|_|"cannot read backup payload")?;
        if n==0 {break;}
        total+=n as u64;
        if total>limit{return Err("backup payload exceeds declared size".into());}
        hash.update(&buf[..n]);
    }
    Ok((total,format!("{:x}",hash.finalize())))
}
fn load_manifest(path:&Path)->Result<Manifest,String>{
    let meta=fs::symlink_metadata(path).map_err(|_|"backup directory missing")?;
    if !meta.file_type().is_dir(){return Err("backup must be a real directory".into());}
    let mut bytes=Vec::new();
    regular(&path.join(MANIFEST))?.take(16385).read_to_end(&mut bytes).map_err(|_|"cannot read manifest")?;
    if bytes.len()>16384{return Err("manifest too large".into());}
    let m:Manifest=serde_json::from_slice(&bytes).map_err(|_|"invalid backup manifest")?;
    if m.schema_version!=1 || m.bytes>MAX_BYTES || !valid_hash(&m.sha256) ||
        m.sha256!=m.remote_sha256_before || m.sha256!=m.remote_sha256_after ||
        !valid_source(&m.source) || !crate::profile::token(&m.device,"_-") ||
        !matches!(m.transport.as_str(),"ssh"|"adb") || m.integrity!="remote_hash_matched" {
        return Err("unsupported or inconsistent backup manifest".into());
    }
    Ok(m)
}

pub async fn verify(path:&Path)->Result<Manifest,String>{
    let m=load_manifest(path)?;
    let file=regular(&path.join(PAYLOAD))?;
    if file.metadata().map_err(|_|"cannot inspect payload")?.len()!=m.bytes {
        return Err("backup payload size mismatch".into());
    }
    let (bytes,hash)=hash_local(file,m.bytes).await?;
    if bytes!=m.bytes || hash!=m.sha256{return Err("backup payload checksum mismatch".into());}
    Ok(m)
}

pub async fn backup(d:&Device,id:&str,source:&str,path:&Path,max_mib:u64,seconds:u64)->Result<Manifest,String>{
    if !valid_source(source){return Err("unsupported source path; use an absolute safe POSIX file path".into());}
    if !(1..=1024).contains(&max_mib){return Err("size limit outside allowed range".into());}
    let script=format!("test -f '{source}' && test ! -L '{source}' && cat '{source}'");
    let (program,args)=command(d,&script)?;
    let mut guard=NewBackup::create(path)?;
    let probes=diagnostics::inspect(d,false,seconds).await;
    if probes.is_empty()||probes.iter().any(|p|p.status!="ok"){return Err("target connection check failed".into());}
    let before=remote_hash(d,source,seconds).await?;
    let file=create_private(&path.join(PAYLOAD))?;
    let (bytes,hash)=runner::stream_file(program,&args,seconds,max_mib*1024*1024,file).await.map_err(error_text)?;
    let after=remote_hash(d,source,seconds).await?;
    if before!=hash || after!=hash {return Err("source changed or checksum mismatch; backup rejected".into());}
    // Verify what is actually stored locally, not just what passed through the pipe.
    let (local_bytes,local_hash)=hash_local(regular(&path.join(PAYLOAD))?,bytes).await?;
    if local_bytes!=bytes || local_hash!=hash{return Err("local payload verification failed".into());}
    let m=Manifest{schema_version:1,device:id.into(),transport:program.into(),source:source.into(),bytes,
        sha256:hash,remote_sha256_before:before,remote_sha256_after:after,
        completed_unix:SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_|"invalid controller clock")?.as_secs(),
        integrity:"remote_hash_matched".into()};
    let mut f=create_private(&path.join(MANIFEST))?;
    let raw=serde_json::to_vec_pretty(&m).map_err(|_|"cannot serialize manifest")?;
    f.write_all(&raw).and_then(|_|f.write_all(b"\n")).and_then(|_|f.sync_all()).map_err(|_|"cannot write manifest")?;
    drop(f);
    #[cfg(unix)]
    fs::File::open(path).and_then(|f|f.sync_all()).map_err(|_|"cannot sync backup directory")?;
    guard.committed=true;
    Ok(m)
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn path_subset_blocks_shell_and_traversal(){
        assert!(valid_source("/sdcard/Documents/my file (1).txt"));
        for p in ["relative","/","/a/../b","/a//b","/a/./b","/a;id","/a'","/a$(id)","/a\nb","/a*","/a/"]{
            assert!(!valid_source(p),"{p:?}");
        }
    }
    #[test]
    fn hash_parser_requires_exact_path(){
        let hash="a".repeat(64);
        assert_eq!(parse_hash(&format!("{hash}  /a b\n"),"/a b").unwrap(),hash);
        assert!(parse_hash(&format!("{hash}  /other"),"/a b").is_err());
        assert!(parse_hash(&format!("{hash}  /a b\njunk"),"/a b").is_err());
    }
    #[test]
    fn refuses_windows_before_transfer(){
        let d=Device::Ssh{platform:Platform::Windows,host:"example".into(),user:"user".into(),port:22};
        assert!(command(&d,"cat /a").is_err());
    }
}
