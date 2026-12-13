use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

#[derive(Debug, Deserialize, Serialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Android,
    Linux,
    Windows,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "transport", rename_all = "lowercase", deny_unknown_fields)]
pub enum Device {
    Ssh {
        platform: Platform,
        host: String,
        user: String,
        #[serde(default = "default_port")]
        port: u16,
    },
    Adb { serial: String },
}

fn default_port() -> u16 {
    22
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Profiles {
    #[serde(default)]
    pub devices: BTreeMap<String, Device>,
}

pub(crate) fn token(s: &str, extra: &str) -> bool {
    !s.is_empty()
        && s.len() <= 255
        && s.as_bytes()[0].is_ascii_alphanumeric()
        && s.chars().all(|c| c.is_ascii_alphanumeric() || extra.contains(c))
}

impl Profiles {
    pub fn parse(raw: &str) -> Result<Self, String> {
        let p: Self = toml::from_str(raw).map_err(|_| "invalid profile TOML".to_string())?;
        for (id, d) in &p.devices {
            if !token(id, "_-") {
                return Err("invalid device ID".into());
            }
            match d {
                Device::Ssh { platform, host, user, port } => {
                    if matches!(platform, Platform::Android)
                        || !token(host, ".-")
                        || !token(user, "_.-")
                        || *port == 0
                    {
                        return Err(format!("invalid SSH profile: {id}"));
                    }
                }
                Device::Adb { serial } => {
                    if !token(serial, "_.:-") {
                        return Err(format!("invalid ADB profile: {id}"));
                    }
                }
            }
        }
        Ok(p)
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        use std::io::Read;
        let meta = std::fs::symlink_metadata(path).map_err(|_| "cannot open profile file".to_string())?;
        if !meta.file_type().is_file() { return Err("profile must be a regular file, not a symlink".into()); }
        let file = std::fs::File::open(path).map_err(|_| "cannot open profile file".to_string())?;
        if !file.metadata().map_err(|_| "cannot inspect profile file")?.is_file() {
            return Err("profile must be a regular file".into());
        }
        let mut raw = String::new();
        file.take(262145).read_to_string(&mut raw).map_err(|_| "cannot read profile file".to_string())?;
        if raw.len() > 262144 {
            return Err("profile exceeds size limit".into());
        }
        Self::parse(&raw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_profile() {
        let p = Profiles::parse("[devices.pc]\ntransport='ssh'\nplatform='linux'\nhost='192.168.1.2'\nuser='admin'").unwrap();
        assert_eq!(p.devices.len(), 1);
    }

    #[test]
    fn rejects_option_and_shell_injection() {
        for host in ["-oProxyCommand=x", "host;whoami", "user@host"] {
            let raw = format!("[devices.pc]\ntransport='ssh'\nplatform='linux'\nhost='{host}'\nuser='admin'");
            assert!(Profiles::parse(&raw).is_err());
        }
    }

    #[test]
    fn rejects_invalid_adb_and_unknown_fields() {
        assert!(Profiles::parse("[devices.phone]\ntransport='adb'\nserial='-a'").is_err());
        assert!(Profiles::parse("[devices.phone]\ntransport='adb'\nserial='abc'\npassword='secret'").is_err());
    }
}

impl Profiles {
    // Mutations cooperate through a sibling lock. A crashed process may leave
    // a lock behind; remove it manually only after verifying no writer is alive.
    pub fn edit(path: &Path, change: impl FnOnce(&mut Self) -> Result<(), String>) -> Result<(), String> {
        use std::{fs::{self, OpenOptions}, io::Write};
        let mut lock_name = path.as_os_str().to_os_string();
        lock_name.push(".lock");
        let lock = std::path::PathBuf::from(lock_name);
        let _handle = OpenOptions::new().write(true).create_new(true).open(&lock)
            .map_err(|_| "cannot acquire profile lock".to_string())?;
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) { let _ = std::fs::remove_file(&self.0); }
        }
        let _guard = Cleanup(lock.clone());
        let mut current = match fs::symlink_metadata(path) {
            Ok(m) if m.file_type().is_file() => Self::load(path)?,
            Ok(_) => return Err("profile must be a regular file".into()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self { devices: BTreeMap::new() },
            Err(_) => return Err("cannot inspect profile".into()),
        };
        change(&mut current)?;
        let raw = toml::to_string_pretty(&current).map_err(|_| "cannot serialize profile")?;
        if raw.len() > 262144 { return Err("profile exceeds size limit".into()); }
        Self::parse(&raw)?;
        let mut name = lock.as_os_str().to_os_string();
        name.push(".tmp");
        let temp = std::path::PathBuf::from(name);
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        { use std::os::unix::fs::OpenOptionsExt; opts.mode(0o600); }
        let mut f = opts.open(&temp).map_err(|_| "cannot create temporary profile")?;
        let _temp_guard = Cleanup(temp.clone());
        f.write_all(raw.as_bytes()).and_then(|_| f.sync_all()).map_err(|_| "cannot write profile")?;
        drop(f);
        fs::rename(&temp, path).map_err(|_| "cannot replace profile")?;
        Ok(())
    }
}
