//! Allowlisted inventory of saved and shared connections. A profile is never serialized directly.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write as _};

use jiff::Timestamp;
use serde::{Serialize, Serializer, ser::SerializeMap};

use crate::connection_store::custom_os_badges::Catalog;
use crate::connection_store::{
    Auth, Connection, LocalProfile, OsBadge, SavedLogin, SerialProfile, Store, TelnetProfile,
    TunnelConfig, TunnelTarget, protocol::EditorSettings, teamwork,
};
use crate::session::SerialFlowControl;
use crate::session_security::IsolationLevel;
use crate::terminal_effects::Selection as TerminalEffect;

const GENERATOR: &str = "kortty";
const NOTE: &str = "kortty connection overview for inventory use.";

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Format {
    #[default]
    Json,
    Yaml,
    Toml,
    Xml,
}

impl Format {
    pub(crate) const ALL: [Self; 4] = [Self::Json, Self::Yaml, Self::Toml, Self::Xml];

    pub(crate) const fn suffix(self) -> &'static str {
        match self {
            Self::Json => ".json",
            Self::Yaml => ".yaml",
            Self::Toml => ".toml",
            Self::Xml => ".xml",
        }
    }
}

impl fmt::Display for Format {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Json => "JSON",
            Self::Yaml => "YAML",
            Self::Toml => "TOML",
            Self::Xml => "XML",
        })
    }
}

/// Optional sections. Every row has the connection name and SSH endpoint.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Part {
    Folder,
    Authentication,
    JumpServer,
    Tunnels,
    Terminal,
    Security,
    Usage,
    Source,
    OsBadge,
}

impl Part {
    pub(crate) const ALL: [Self; 9] = [
        Self::Folder,
        Self::Authentication,
        Self::JumpServer,
        Self::Tunnels,
        Self::Terminal,
        Self::Security,
        Self::Usage,
        Self::Source,
        Self::OsBadge,
    ];

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Folder => "Folder, tag, tab color, favorite",
            Self::Authentication => "Sign-in method and references",
            Self::JumpServer => "Jump server",
            Self::Tunnels => "Tunnels",
            Self::Terminal => "Terminal settings",
            Self::Security => "Isolation, incognito, host key check",
            Self::Usage => "Usage (last used, count)",
            Self::Source => "Source (local or Teamwork)",
            Self::OsBadge => "OS symbol",
        }
    }

    pub(crate) fn defaults() -> BTreeSet<Self> {
        Self::ALL
            .into_iter()
            .filter(|part| !matches!(part, Self::Terminal | Self::Usage))
            .collect()
    }
}

/// Shared connections have source-scoped identities independent of saved profile IDs.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum OverviewId {
    Saved(u64),
    Shared(teamwork::Identity),
}

/// Captured when the export opens so that preview and file use the same metadata.
pub(crate) struct Snapshot {
    exported_at: Timestamp,
    entries: BTreeMap<OverviewId, Entry>,
}

impl Snapshot {
    pub(crate) fn capture(
        store: &Store,
        custom_badges: &Catalog,
        shared: &[&teamwork::Entry],
        credential_name: impl Fn(&str) -> Option<String>,
        ssh_key_name: impl Fn(u64) -> Option<String>,
    ) -> Self {
        let saved = store.connections().iter().map(|connection| {
            (
                OverviewId::Saved(connection.id),
                Entry::ssh(
                    connection,
                    Metadata::saved(store, connection.id, connection.incognito, custom_badges),
                    &credential_name,
                    &ssh_key_name,
                ),
            )
        });
        let serial = store.serial_profiles().iter().map(|profile| {
            (
                OverviewId::Saved(profile.id),
                Entry::serial(profile, store, custom_badges),
            )
        });
        let telnet = store.telnet_profiles().iter().map(|profile| {
            (
                OverviewId::Saved(profile.id),
                Entry::telnet(profile, store, custom_badges),
            )
        });
        let local = store.local_profiles().iter().map(|profile| {
            (
                OverviewId::Saved(profile.id),
                Entry::local(profile, store, custom_badges),
            )
        });
        let shared = shared.iter().map(|entry| {
            (
                OverviewId::Shared(entry.identity.clone()),
                Entry::ssh(
                    &entry.connection,
                    Metadata::shared(store, entry, custom_badges),
                    &credential_name,
                    &ssh_key_name,
                ),
            )
        });
        Self {
            exported_at: Timestamp::now(),
            entries: saved
                .chain(serial)
                .chain(telnet)
                .chain(local)
                .chain(shared)
                .collect(),
        }
    }

    pub(crate) fn contains_local_shell(&self, ids: &[OverviewId]) -> bool {
        ids.iter()
            .any(|id| self.entries.get(id).is_some_and(|entry| entry.local_shell))
    }

    /// Renders entries in the order given by the caller.
    pub(crate) fn render(
        &self,
        ids: &[OverviewId],
        parts: &BTreeSet<Part>,
        format: Format,
    ) -> Result<String, serde_json::Error> {
        let entries: Vec<_> = ids
            .iter()
            .filter_map(|id| self.entries.get(id))
            .map(|entry| entry.fields(parts))
            .collect();
        let mut document = Fields(vec![
            ("generator", Value::text(GENERATOR)),
            ("version", Value::text(env!("CARGO_PKG_VERSION"))),
            ("exportedAt", Value::Time(self.exported_at)),
            ("count", Value::Number(entries.len() as u64)),
        ]);
        let rendered = match format {
            Format::Json => {
                document.0.push(("connections", Value::List(entries)));
                let mut json = serde_json::to_string_pretty(&document)?;
                json.push('\n');
                json
            }
            Format::Yaml => {
                document.0.push(("connections", Value::List(entries)));
                let mut out = format!("# {NOTE}\n");
                yaml_mapping(&mut out, &document, "", None);
                out
            }
            Format::Toml => toml_document(&document, &entries),
            Format::Xml => xml_document(&document, &entries),
        };
        Ok(rendered)
    }
}

struct Metadata {
    parts: BTreeMap<Part, Fields>,
}

impl Metadata {
    fn saved(store: &Store, id: u64, incognito: bool, badges: &Catalog) -> Self {
        let color = store
            .get(id)
            .and_then(|connection| connection.tab_color)
            .or_else(|| {
                store
                    .editor_settings(id)
                    .and_then(|settings| settings.tab_color)
            });
        let folder = folder_fields(
            store.group_of(id),
            store.profile_tag(id),
            color,
            store.is_favorite(id),
        );
        let usage = usage_fields(
            incognito,
            store.last_used_at(id),
            store.use_count(id).unwrap_or_default(),
        );
        Self {
            parts: BTreeMap::from([
                (Part::Folder, folder),
                (Part::Usage, usage),
                (
                    Part::Source,
                    section("source", Fields(vec![("origin", Value::text("local"))])),
                ),
                (
                    Part::OsBadge,
                    badge_fields(store.os_badge(id), store.os_badge_id(id), badges),
                ),
            ]),
        }
    }

    fn shared(store: &Store, entry: &teamwork::Entry, badges: &Catalog) -> Self {
        let connection = &entry.connection;
        let folder = folder_fields(
            Some(&entry.group),
            Some(&connection.tag),
            connection.tab_color,
            store.is_teamwork_favorite(entry.identity()),
        );
        let usage = usage_fields(
            connection.incognito,
            entry.last_used_at.unwrap_or_default(),
            entry.use_count,
        );
        Self {
            parts: BTreeMap::from([
                (Part::Folder, folder),
                (Part::Usage, usage),
                (
                    Part::Source,
                    section(
                        "source",
                        Fields(vec![
                            ("origin", Value::text("teamwork")),
                            ("teamworkSource", Value::text(entry.source().to_string())),
                        ]),
                    ),
                ),
                (
                    Part::OsBadge,
                    badge_fields(
                        entry.badge.as_deref().and_then(OsBadge::find),
                        entry.badge.as_deref(),
                        badges,
                    ),
                ),
            ]),
        }
    }
}

fn folder_fields(
    group: Option<&str>,
    tag: Option<&str>,
    color: Option<crate::connection_store::TabColor>,
    favorite: bool,
) -> Fields {
    let mut fields = Fields::default();
    fields.text("folder", group);
    fields.text("tag", tag);
    if let Some(color) = color {
        fields.0.push(("tabColor", Value::text(color.to_string())));
    }
    if favorite {
        fields.0.push(("favorite", Value::Flag(true)));
    }
    fields
}

fn usage_fields(incognito: bool, last_used: u64, count: u64) -> Fields {
    if incognito {
        return Fields::default();
    }
    let mut fields = Fields::default();
    if let Some(timestamp) = i64::try_from(last_used)
        .ok()
        .filter(|&millis| millis > 0)
        .and_then(|millis| Timestamp::from_millisecond(millis).ok())
    {
        fields.0.push(("lastUsed", Value::Time(timestamp)));
    }
    fields.0.push(("usageCount", Value::Number(count)));
    section("usage", fields)
}

fn badge_fields(builtin: Option<OsBadge>, reference: Option<&str>, badges: &Catalog) -> Fields {
    let name = builtin
        .map(|badge| badge.name())
        .or_else(|| reference.and_then(|id| badges.find(id).map(|badge| badge.name())));
    let mut fields = Fields::default();
    fields.text("osBadge", name);
    fields
}

fn section(key: &'static str, fields: Fields) -> Fields {
    Fields(vec![(key, Value::Map(fields))])
}

fn terminal_fields(
    emulation: &str,
    encoding: Option<kortty_terminal::TextEncoding>,
    highlight: Option<&str>,
    effect: Option<TerminalEffect>,
) -> Fields {
    let mut fields = Fields(vec![("emulation", Value::text(emulation))]);
    if let Some(encoding) = encoding {
        fields
            .0
            .push(("encoding", Value::text(encoding.to_string())));
    }
    fields.text("highlightRuleSetId", highlight);
    if let Some(effect) = effect
        && let Ok(serde_json::Value::String(id)) = serde_json::to_value(effect.effect)
    {
        fields.0.push(("terminalEffectPluginId", Value::text(id)));
    }
    fields
}

fn security_fields(isolation: &str, incognito: bool, ssh: bool, strict: Option<bool>) -> Fields {
    let mut fields = Fields(vec![
        ("isolationLevel", Value::text(isolation)),
        ("incognito", Value::Flag(incognito)),
    ]);
    if ssh {
        fields.0.push(("hostKeyCheck", Value::text("default")));
    }
    if let Some(strict) = strict {
        fields.0.push(("strictTerminalMode", Value::Flag(strict)));
    }
    fields
}

fn isolation_label(isolation: Option<IsolationLevel>) -> &'static str {
    isolation.map_or("inherit", IsolationLevel::id)
}

struct Entry {
    basics: Fields,
    parts: BTreeMap<Part, Fields>,
    local_shell: bool,
}

impl Entry {
    fn ssh(
        connection: &Connection,
        metadata: Metadata,
        credential_name: &impl Fn(&str) -> Option<String>,
        ssh_key_name: &impl Fn(u64) -> Option<String>,
    ) -> Self {
        let login = &connection.login;
        let mut basics = Fields(vec![
            ("name", Value::text(connection.name.clone())),
            ("protocol", Value::text("sshTcp")),
        ]);
        basics.extend(endpoint(login));
        let mut authentication = Fields(vec![("method", Value::text(auth_method(login)))]);
        match &login.auth {
            Auth::VaultPassword(id) => {
                let name = credential_name(id).filter(|value| !value.trim().is_empty());
                authentication.text("credential", name.as_deref().or(Some(id)));
            }
            Auth::KeyFile { path, .. } if path.is_absolute() => {
                authentication.text("privateKeyPath", path.to_str());
            }
            Auth::StoredKey(id) => {
                let name = ssh_key_name(*id).filter(|value| !value.trim().is_empty());
                authentication.0.push((
                    "sshKey",
                    Value::text(name.unwrap_or_else(|| id.to_string())),
                ));
            }
            Auth::Configured {
                credential, key, ..
            } => {
                if let Some(id) = credential {
                    let name = credential_name(id).filter(|value| !value.trim().is_empty());
                    authentication.text("credential", name.as_deref().or(Some(id)));
                }
                if let Some(id) = key {
                    let name = ssh_key_name(*id).filter(|value| !value.trim().is_empty());
                    authentication.0.push((
                        "sshKey",
                        Value::text(name.unwrap_or_else(|| id.to_string())),
                    ));
                }
            }
            _ => {}
        }

        let mut jump = Fields::default();
        if let Some(login) = &connection.jump {
            let mut fields = endpoint(login);
            fields.0.push(("method", Value::text(auth_method(login))));
            jump.0.push(("jumpServer", Value::Map(fields)));
        }

        let tunnels: Vec<_> = connection
            .tunnels
            .iter()
            .filter(|tunnel| tunnel.enabled)
            .map(tunnel_fields)
            .collect();
        let tunnels = if tunnels.is_empty() {
            Fields::default()
        } else {
            Fields(vec![("tunnels", Value::List(tunnels))])
        };

        let mut terminal = terminal_fields(
            &connection.emulation,
            connection.terminal.encoding,
            connection.terminal.highlight_set.as_deref(),
            connection.terminal_effect,
        );
        terminal.0.extend([
            (
                "connectionTimeoutSeconds",
                Value::Number(connection.startup.seconds().into()),
            ),
            (
                "retryCount",
                Value::Number(connection.startup.attempts().max(1).into()),
            ),
        ]);
        let security = security_fields(
            isolation_label(connection.isolation_override()),
            connection.incognito,
            true,
            connection.terminal.strict_terminal_mode,
        );
        let mut parts = metadata.parts;
        parts.extend([
            (
                Part::Authentication,
                section("authentication", authentication),
            ),
            (Part::JumpServer, jump),
            (Part::Tunnels, tunnels),
            (Part::Terminal, section("terminal", terminal)),
            (Part::Security, section("security", security)),
        ]);
        Self {
            basics,
            parts,
            local_shell: false,
        }
    }

    fn native(
        basics: Fields,
        metadata: Metadata,
        terminal: Fields,
        security: Fields,
        local_shell: bool,
    ) -> Self {
        let mut parts = metadata.parts;
        parts.extend([
            (
                Part::Authentication,
                section(
                    "authentication",
                    Fields(vec![("method", Value::text("none"))]),
                ),
            ),
            (Part::Terminal, section("terminal", terminal)),
            (Part::Security, section("security", security)),
        ]);
        Self {
            basics,
            parts,
            local_shell,
        }
    }

    fn serial(profile: &SerialProfile, store: &Store, badges: &Catalog) -> Self {
        let defaults = EditorSettings::default();
        let settings = store.editor_settings(profile.id).unwrap_or(&defaults);
        let mut basics = Fields(vec![
            ("name", Value::text(profile.display_name())),
            ("protocol", Value::text("serial")),
        ]);
        basics.text("serialPort", profile.connection.device.to_str());
        basics.0.extend([
            ("serialLine", Value::text(profile.line())),
            (
                "serialFlowControl",
                Value::text(match profile.connection.settings.flow_control {
                    SerialFlowControl::None => "NONE",
                    SerialFlowControl::RtsCts => "RTS_CTS",
                    SerialFlowControl::XonXoff => "XON_XOFF",
                    SerialFlowControl::DsrDtr => "DSR_DTR",
                }),
            ),
        ]);
        let terminal = terminal_fields(
            &profile.emulation,
            profile.connection.encoding,
            profile.highlight_set.as_deref(),
            profile.terminal_effect,
        );
        let security = security_fields(
            isolation_label((!settings.inherit_isolation).then_some(settings.isolation)),
            settings.incognito,
            false,
            profile.strict_terminal_mode,
        );
        Self::native(
            basics,
            Metadata::saved(store, profile.id, settings.incognito, badges),
            terminal,
            security,
            false,
        )
    }

    fn telnet(profile: &TelnetProfile, store: &Store, badges: &Catalog) -> Self {
        let defaults = EditorSettings::default();
        let settings = store.editor_settings(profile.id).unwrap_or(&defaults);
        let basics = Fields(vec![
            ("name", Value::text(profile.display_name())),
            ("protocol", Value::text("telnet")),
            ("host", Value::text(&profile.host)),
            ("port", Value::Number(profile.port.into())),
        ]);
        let mut terminal = terminal_fields(
            &profile.emulation,
            settings.terminal.encoding,
            settings.terminal.highlight_set.as_deref(),
            settings.terminal_effect,
        );
        terminal.0.extend([
            (
                "connectionTimeoutSeconds",
                Value::Number(profile.startup.seconds().into()),
            ),
            (
                "retryCount",
                Value::Number(profile.startup.attempts().max(1).into()),
            ),
        ]);
        let security = security_fields(
            isolation_label((!settings.inherit_isolation).then_some(settings.isolation)),
            settings.incognito,
            false,
            settings.terminal.strict_terminal_mode,
        );
        Self::native(
            basics,
            Metadata::saved(store, profile.id, settings.incognito, badges),
            terminal,
            security,
            false,
        )
    }

    fn local(profile: &LocalProfile, store: &Store, badges: &Catalog) -> Self {
        let defaults = EditorSettings::default();
        let settings = store.editor_settings(profile.id).unwrap_or(&defaults);
        let mut basics = Fields(vec![
            ("name", Value::text(profile.display_name())),
            ("protocol", Value::text("localShell")),
        ]);
        if let Some(command) = &profile.command {
            // Preserve each argument's display boundaries, including quotes and whitespace.
            let command = command
                .iter()
                .map(|arg| serde_json::to_string(arg).expect("serialize an argument string"))
                .collect::<Vec<_>>()
                .join(" ");
            basics.text("localShellCommand", Some(&command));
        }
        if !profile.shell.is_default() {
            basics.text("localShellPreset", Some(profile.shell.id()));
        }
        basics.text(
            "localShellWorkingDirectory",
            profile
                .working_directory
                .as_deref()
                .and_then(|path| path.to_str()),
        );
        let terminal = terminal_fields(
            &profile.emulation,
            profile.terminal.encoding,
            profile.terminal.highlight_set.as_deref(),
            profile.terminal_effect,
        );
        let isolation = if profile.isolation.is_global() {
            "global"
        } else {
            isolation_label(profile.isolation.level())
        };
        let security = security_fields(
            isolation,
            settings.incognito,
            false,
            profile.terminal.strict_terminal_mode,
        );
        Self::native(
            basics,
            Metadata::saved(store, profile.id, settings.incognito, badges),
            terminal,
            security,
            true,
        )
    }

    fn fields(&self, parts: &BTreeSet<Part>) -> Fields {
        let mut result = self.basics.clone();
        for (part, fields) in &self.parts {
            if parts.contains(part) {
                result.extend(fields.clone());
            }
        }
        result
    }
}

fn auth_method(login: &SavedLogin) -> &'static str {
    match login.auth.method() {
        crate::connection_store::AuthMethod::Password => "password",
        crate::connection_store::AuthMethod::KeyboardInteractive => "keyboardInteractive",
        crate::connection_store::AuthMethod::PublicKey => "publicKey",
    }
}

fn endpoint(login: &SavedLogin) -> Fields {
    let mut fields = Fields::default();
    fields.text("host", Some(&login.endpoint.host));
    fields
        .0
        .push(("port", Value::Number(login.endpoint.port.into())));
    fields.text("username", Some(&login.endpoint.username));
    fields
}

fn tunnel_fields(tunnel: &TunnelConfig) -> Fields {
    let bind = tunnel.rule.bind;
    let bind_host = bind.ip().to_string();
    let (kind, local_host, local_port, remote) = match &tunnel.rule.target {
        TunnelTarget::Local { host, port } => (
            "local",
            bind_host.as_str(),
            bind.port(),
            Some((host.as_str(), *port)),
        ),
        TunnelTarget::Remote { host, port } => (
            "remote",
            host.as_str(),
            *port,
            Some((bind_host.as_str(), bind.port())),
        ),
        TunnelTarget::Dynamic => ("dynamic", bind_host.as_str(), bind.port(), None),
    };
    let mut fields = Fields(vec![
        ("type", Value::text(kind)),
        ("localHost", Value::text(local_host)),
        ("localPort", Value::Number(local_port.into())),
    ]);
    if let Some((host, port)) = remote {
        fields.text("remoteHost", Some(host));
        fields.0.push(("remotePort", Value::Number(port.into())));
    }
    fields.text("description", Some(&tunnel.description));
    fields
}

// A small ordered tree for the fixed inventory schema shared by all four writers.
#[derive(Clone, Default)]
struct Fields(Vec<(&'static str, Value)>);

impl Fields {
    fn text(&mut self, key: &'static str, text: Option<&str>) {
        if let Some(text) = text.filter(|text| !text.trim().is_empty()) {
            self.0.push((key, Value::text(text)));
        }
    }

    fn extend(&mut self, fields: Self) {
        self.0.extend(fields.0);
    }
}

impl Serialize for Fields {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (key, value) in &self.0 {
            map.serialize_entry(key, value)?;
        }
        map.end()
    }
}

#[derive(Clone)]
enum Value {
    Text(String),
    Number(u64),
    Flag(bool),
    Time(Timestamp),
    Map(Fields),
    List(Vec<Fields>),
}

impl Value {
    fn text(value: impl Into<String>) -> Self {
        Self::Text(value.into())
    }
}

impl Serialize for Value {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Text(text) => serializer.serialize_str(text),
            Self::Number(number) => serializer.serialize_u64(*number),
            Self::Flag(flag) => serializer.serialize_bool(*flag),
            Self::Time(time) => serializer.collect_str(time),
            Self::Map(map) => map.serialize(serializer),
            Self::List(list) => list.serialize(serializer),
        }
    }
}

fn yaml_mapping(out: &mut String, fields: &Fields, indent: &str, first: Option<&str>) {
    for (index, (key, value)) in fields.0.iter().enumerate() {
        let lead = if index == 0 {
            first.unwrap_or(indent)
        } else {
            indent
        };
        let _ = write!(out, "{lead}{key}:");
        match value {
            Value::Map(fields) => {
                out.push('\n');
                yaml_mapping(out, fields, &format!("{indent}  "), None);
            }
            Value::List(items) if !items.is_empty() => {
                out.push('\n');
                let nested = format!("{indent}    ");
                let first = format!("{indent}  - ");
                for item in items {
                    yaml_mapping(out, item, &nested, Some(&first));
                }
            }
            _ => {
                out.push(' ');
                match value {
                    Value::Text(text) => yaml_text(out, text),
                    Value::Time(time) => yaml_text(out, &time.to_string()),
                    _ => scalar(out, value),
                }
                out.push('\n');
            }
        }
    }
}

fn yaml_text(out: &mut String, text: &str) {
    let plain = text
        .chars()
        .next()
        .is_some_and(|first| !"-?:,[]{}#&*!|>'\"%@`+.".contains(first) && !first.is_numeric())
        && text.trim() == text
        && !matches!(
            text.to_ascii_lowercase().as_str(),
            "~" | "null" | "true" | "false" | "yes" | "no" | "on" | "off" | "y" | "n" | "=" | "<<"
        )
        && !text
            .chars()
            .any(|ch| matches!(ch, ':' | '#') || yaml_unsafe(ch));
    if plain {
        out.push_str(text);
    } else {
        quoted(out, text, yaml_unsafe);
    }
}

fn yaml_unsafe(ch: char) -> bool {
    ch.is_control()
        || matches!(
            ch,
            '\u{2028}' | '\u{2029}' | '\u{FEFF}' | '\u{FFFE}' | '\u{FFFF}'
        )
}

fn toml_document(header: &Fields, entries: &[Fields]) -> String {
    let mut out = format!("# {NOTE}\n");
    toml_table(&mut out, "", header);
    if entries.is_empty() {
        out.push_str("connections = []\n");
    }
    for entry in entries {
        out.push_str("\n[[connections]]\n");
        toml_table(&mut out, "connections", entry);
    }
    out
}

fn toml_table(out: &mut String, path: &str, fields: &Fields) {
    for (key, value) in &fields.0 {
        if !matches!(value, Value::Map(_) | Value::List(_)) {
            let _ = write!(out, "{key} = ");
            if let Value::Text(text) = value {
                quoted(out, text, |ch| ch < ' ' || ch == '\u{7F}');
            } else {
                scalar(out, value);
            }
            out.push('\n');
        }
    }
    for (key, value) in &fields.0 {
        match value {
            Value::Map(fields) => {
                let child = format!("{path}.{key}");
                let _ = writeln!(out, "\n[{child}]");
                toml_table(out, &child, fields);
            }
            Value::List(items) => {
                let child = format!("{path}.{key}");
                for item in items {
                    let _ = writeln!(out, "\n[[{child}]]");
                    toml_table(out, &child, item);
                }
            }
            _ => {}
        }
    }
}

fn quoted(out: &mut String, text: &str, escape: impl Fn(char) -> bool) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{C}' => out.push_str("\\f"),
            _ if escape(ch) => {
                let _ = write!(out, "\\u{:04X}", u32::from(ch));
            }
            _ => out.push(ch),
        }
    }
    out.push('"');
}

fn scalar(out: &mut String, value: &Value) {
    match value {
        Value::Text(text) => out.push_str(text),
        Value::Number(number) => {
            let _ = write!(out, "{number}");
        }
        Value::Flag(flag) => {
            let _ = write!(out, "{flag}");
        }
        Value::Time(time) => {
            let _ = write!(out, "{time}");
        }
        Value::List(_) => out.push_str("[]"),
        Value::Map(_) => {}
    }
}

fn xml_document(header: &Fields, entries: &[Fields]) -> String {
    let mut out =
        format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!-- {NOTE} -->\n<korttyOverview");
    for (key, value) in &header.0 {
        let _ = write!(out, " {key}=\"");
        xml_scalar(&mut out, value, true);
        out.push('"');
    }
    if entries.is_empty() {
        out.push_str("/>\n");
        return out;
    }
    out.push_str(">\n");
    for entry in entries {
        xml_map(&mut out, "connection", entry, 1);
    }
    out.push_str("</korttyOverview>\n");
    out
}

fn xml_map(out: &mut String, key: &str, fields: &Fields, depth: usize) {
    let indent = "  ".repeat(depth);
    let child_indent = format!("{indent}  ");
    let _ = writeln!(out, "{indent}<{key}>");
    for (name, value) in &fields.0 {
        match value {
            Value::Map(fields) => xml_map(out, name, fields, depth + 1),
            Value::List(items) => {
                let _ = writeln!(out, "{child_indent}<{name}>");
                let item_name = name.strip_suffix('s').unwrap_or(name);
                for item in items {
                    xml_map(out, item_name, item, depth + 2);
                }
                let _ = writeln!(out, "{child_indent}</{name}>");
            }
            _ => {
                let _ = write!(out, "{child_indent}<{name}>");
                xml_scalar(out, value, false);
                let _ = writeln!(out, "</{name}>");
            }
        }
    }
    let _ = writeln!(out, "{indent}</{key}>");
}

fn xml_scalar(out: &mut String, value: &Value, attribute: bool) {
    let Value::Text(text) = value else {
        scalar(out, value);
        return;
    };
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attribute => out.push_str("&quot;"),
            '\r' => out.push_str("&#13;"),
            '\n' if attribute => out.push_str("&#10;"),
            '\t' if attribute => out.push_str("&#9;"),
            '\u{0}'..='\u{8}'
            | '\u{B}'..='\u{C}'
            | '\u{E}'..='\u{1F}'
            | '\u{FFFE}'
            | '\u{FFFF}' => {
                out.push('\u{FFFD}');
            }
            _ => out.push(ch),
        }
    }
}

#[cfg(test)]
mod tests;
