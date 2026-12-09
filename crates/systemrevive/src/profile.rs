use serde::Deserialize;
use std::{collections::BTreeMap, path::Path};

#[derive(Debug, Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Android,
    Linux,
    Windows,
}

#[derive(Debug, Deserialize)]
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

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profiles {
    pub devices: BTreeMap<String, Device>,
}

fn token(s: &str, extra: &str) -> bool {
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
        let file = std::fs::File::open(path).map_err(|_| "cannot open profile file".to_string())?;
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
