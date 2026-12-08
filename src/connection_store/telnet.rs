use std::io;

use kortty_terminal::TerminalProfile;
use serde::{Deserialize, Serialize};

use super::{invalid, normalize_host, valid_text};

pub(crate) const DEFAULT_PORT: u16 = 23;

#[derive(Clone, Debug, Default)]
pub(crate) struct Draft {
    pub(crate) host: String,
    pub(crate) port: String,
}

impl Draft {
    pub(crate) fn new() -> Self {
        Self {
            host: String::new(),
            port: DEFAULT_PORT.to_string(),
        }
    }

    pub(crate) fn from_profile(profile: &TelnetProfile) -> Self {
        Self {
            host: profile.host.clone(),
            port: profile.port.to_string(),
        }
    }

    pub(crate) fn endpoint(&self) -> io::Result<(String, u16)> {
        let host = normalize_host(&self.host).map_err(invalid)?;
        let port = self
            .port
            .parse::<u16>()
            .ok()
            .filter(|port| *port != 0)
            .ok_or_else(|| invalid("Enter a port from 1 to 65535."))?;
        Ok((host, port))
    }

    pub(crate) fn profile(
        &self,
        id: u64,
        name: &str,
        emulation: TerminalProfile,
    ) -> io::Result<TelnetProfile> {
        let (host, port) = self.endpoint()?;
        let profile = TelnetProfile {
            id,
            name: name.trim().into(),
            host,
            port,
            emulation: emulation.term_name().into(),
        };
        profile.validate()?;
        Ok(profile)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TelnetProfile {
    pub(crate) id: u64,
    pub(crate) name: String,
    pub(crate) host: String,
    pub(crate) port: u16,
    pub(crate) emulation: String,
}

impl TelnetProfile {
    pub(crate) fn validate(&self) -> io::Result<()> {
        if normalize_host(&self.host).map_err(invalid)? != self.host || self.port == 0 {
            return Err(invalid("invalid saved Telnet endpoint"));
        }
        if !valid_text(&self.name, 160, true) || self.profile().is_none() {
            return Err(invalid("invalid saved Telnet name or terminal emulation"));
        }
        Ok(())
    }

    pub(crate) fn profile(&self) -> Option<TerminalProfile> {
        TerminalProfile::from_term_name(&self.emulation)
    }

    pub(crate) fn display_name(&self) -> String {
        if self.name.is_empty() {
            let host = if self.host.contains(':') {
                format!("[{}]", self.host)
            } else {
                self.host.clone()
            };
            format!("{host}:{}", self.port)
        } else {
            self.name.clone()
        }
    }

    pub(crate) fn terminal_label(&self) -> String {
        format!("Telnet (plaintext) {}", self.display_name())
    }
}
