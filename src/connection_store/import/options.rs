use std::collections::{BTreeMap, BTreeSet};
use std::io;

use super::super::{AuthMethod, Document};
use super::{
    Auth, Connection, ImportedLocal, ImportedProfile, ImportedSerial, ImportedTelnet,
    JavaLibrarySettings, JavaUsage, LocalProfile, Outcome, Preview, SerialProfile, Store,
    ensure_group, invalid, library, same_profile,
};

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum SourceGroup {
    Ungrouped,
    Named(String),
}

impl SourceGroup {
    pub(super) fn from_path(path: &str) -> Self {
        if path.is_empty() {
            Self::Ungrouped
        } else {
            Self::Named(path.to_owned())
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) enum Destination {
    #[default]
    Preserve,
    Existing(String),
    New(String),
}

impl Destination {
    fn path(&self, store: &Store) -> io::Result<Option<&str>> {
        match self {
            Self::Preserve => Ok(None),
            Self::Existing(path) if store.has_group(path) => Ok(Some(path)),
            Self::Existing(_) => Err(invalid(
                "the destination connection folder no longer exists",
            )),
            Self::New(path) if !library::valid_path(path) => {
                Err(invalid("invalid new destination connection folder"))
            }
            Self::New(path) if store.has_group(path) => Err(invalid(
                "the new destination connection folder already exists",
            )),
            Self::New(path) => Ok(Some(path)),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct CredentialReplacement {
    pub(crate) id: String,
    pub(crate) username: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct Options {
    pub(crate) source_groups: Option<BTreeSet<SourceGroup>>,
    pub(crate) destination: Destination,
    pub(crate) include_username: bool,
    pub(crate) include_password: bool,
    pub(crate) include_tunnels: bool,
    pub(crate) include_jump: bool,
    pub(crate) credential: Option<CredentialReplacement>,
    pub(crate) key: Option<u64>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            source_groups: None,
            destination: Destination::Preserve,
            include_username: true,
            include_password: true,
            include_tunnels: true,
            include_jump: true,
            credential: None,
            key: None,
        }
    }
}

impl Options {
    fn includes(&self, group: &str) -> bool {
        self.source_groups.as_ref().is_none_or(|groups| {
            groups.is_empty() || groups.contains(&SourceGroup::from_path(group))
        })
    }

    fn transform(&self, mut entry: ImportedProfile, destination: Option<&str>) -> ImportedProfile {
        let connection = &mut entry.connection;
        if let Some(group) = destination {
            entry.group = group.to_owned();
        }
        if !self.include_username {
            connection.login.endpoint.username.clear();
        }
        if !self.include_tunnels {
            connection.tunnels.clear();
        }
        if !self.include_jump {
            connection.jump = None;
            entry.jump_has_password = false;
        }
        if !self.include_password {
            entry.has_password = false;
            entry.jump_has_password = false;
        }
        if let Some(credential) = &self.credential {
            if let Some(username) = &credential.username {
                connection.login.endpoint.username.clone_from(username);
            }
            entry.has_password = false;
        }
        if self.credential.is_some() || self.key.is_some() {
            let method = match &connection.login.auth {
                Auth::Prompt | Auth::VaultPassword(_) => AuthMethod::Password,
                Auth::KeyFile { .. } | Auth::StoredKey(_) | Auth::TemporaryKey { .. } => {
                    AuthMethod::PublicKey
                }
                Auth::KeyboardInteractive => AuthMethod::KeyboardInteractive,
                Auth::Configured { method, .. } => *method,
            };
            connection.login.auth = Auth::Configured {
                method,
                credential: self.credential.as_ref().map(|choice| choice.id.clone()),
                key: self.key,
            };
        }
        entry
    }
}

/// A selection transformed from an immutable file preview using explicit local choices.
pub(crate) struct Prepared {
    entries: Vec<ImportedProfile>,
    local_entries: Vec<ImportedLocal>,
    serial_entries: Vec<ImportedSerial>,
    telnet_entries: Vec<ImportedTelnet>,
    destination: Destination,
    outcome: Outcome,
}

impl Prepared {
    pub(super) fn new(preview: &Preview, options: &Options, store: &Store) -> io::Result<Self> {
        let destination = options.destination.path(store)?;
        let entries = preview
            .entries
            .iter()
            .filter(|entry| options.includes(&entry.group))
            .cloned()
            .map(|entry| options.transform(entry, destination))
            .collect::<Vec<_>>();
        let local_entries = preview
            .local_entries
            .iter()
            .filter(|entry| options.includes(&entry.group))
            .cloned()
            .map(|mut entry| {
                if let Some(group) = destination {
                    entry.group = group.to_owned();
                }
                entry
            })
            .collect::<Vec<_>>();
        let serial_entries = preview
            .serial_entries
            .iter()
            .filter(|entry| options.includes(&entry.group))
            .cloned()
            .map(|mut entry| {
                if let Some(group) = destination {
                    entry.group = group.to_owned();
                }
                entry
            })
            .collect::<Vec<_>>();
        let telnet_entries: Vec<_> = preview
            .telnet_entries
            .iter()
            .filter(|entry| options.includes(&entry.group))
            .cloned()
            .map(|mut entry| {
                if let Some(group) = destination {
                    entry.group = group.to_owned();
                }
                entry
            })
            .collect();
        let (_, outcome) = stage(
            store,
            &entries,
            &local_entries,
            &serial_entries,
            &telnet_entries,
        )?;
        Ok(Self {
            entries,
            local_entries,
            serial_entries,
            telnet_entries,
            destination: options.destination.clone(),
            outcome,
        })
    }

    /// The selected rows after field and destination changes, including duplicates.
    pub(crate) fn entries(&self) -> impl ExactSizeIterator<Item = (&Connection, &str)> {
        self.entries
            .iter()
            .map(|entry| (&entry.connection, entry.group.as_str()))
    }

    pub(crate) fn local_entries(&self) -> impl ExactSizeIterator<Item = (&LocalProfile, &str)> {
        self.local_entries
            .iter()
            .map(|entry| (&entry.profile, entry.group.as_str()))
    }

    pub(crate) fn serial_entries(&self) -> impl ExactSizeIterator<Item = (&SerialProfile, &str)> {
        self.serial_entries
            .iter()
            .map(|entry| (&entry.profile, entry.group.as_str()))
    }

    pub(crate) fn telnet_entries(
        &self,
    ) -> impl ExactSizeIterator<Item = (&super::super::TelnetProfile, &str)> {
        self.telnet_entries
            .iter()
            .map(|entry| (&entry.profile, entry.group.as_str()))
    }

    pub(crate) fn outcome(&self) -> Outcome {
        self.outcome
    }

    pub(crate) fn unimported_passwords(&self) -> usize {
        self.entries
            .iter()
            .map(|entry| usize::from(entry.has_password) + usize::from(entry.jump_has_password))
            .sum()
    }

    pub(crate) fn apply(&self, store: &mut Store) -> io::Result<Outcome> {
        if self.unimported_passwords() != 0 {
            return Err(invalid(
                "the selected Java passwords require a source master password or an explicit replacement",
            ));
        }
        self.destination.path(store)?;
        let (candidate, outcome) = stage(
            store,
            &self.entries,
            &self.local_entries,
            &self.serial_entries,
            &self.telnet_entries,
        )?;
        if outcome.imported != 0 {
            store.commit(candidate)?;
        }
        Ok(outcome)
    }
}

pub(super) fn portable_java_backup(preview: &Preview) -> io::Result<(Vec<u8>, usize)> {
    let store = Store {
        path: Default::default(),
        document: Document::default(),
    };
    let selection = Prepared::new(
        preview,
        &Options {
            include_password: false,
            ..Options::default()
        },
        &store,
    )?;
    let (document, outcome) = stage_with_java_library(
        &store,
        &selection.entries,
        &selection.local_entries,
        &selection.serial_entries,
        &selection.telnet_entries,
        &preview.java_library,
        |_| {},
    )?;
    Ok((encode(&document)?, outcome.imported))
}

pub(super) fn merge_java_backup(
    local: Option<&[u8]>,
    incoming: &[u8],
    highlight_sets: &BTreeMap<String, String>,
    agent_design_ids: &BTreeMap<String, String>,
) -> io::Result<Option<Vec<u8>>> {
    let source = super::super::decode_document(incoming)?;
    let document = local
        .map(super::super::decode_document)
        .transpose()?
        .unwrap_or_default();
    let mut store = Store {
        path: Default::default(),
        document,
    };
    let group = |id: u64| {
        source
            .library
            .membership
            .get(&id)
            .cloned()
            .unwrap_or_default()
    };
    let usage = |id: u64| JavaUsage {
        count: source
            .library
            .use_counts
            .get(&id)
            .copied()
            .unwrap_or_default(),
        last_used: source.library.used_at.get(&id).copied().unwrap_or_default(),
        history: source
            .library
            .usage_history
            .get(&id)
            .cloned()
            .unwrap_or_default(),
    };
    let entries: Vec<_> = source
        .connections
        .into_iter()
        .map(|mut connection| {
            let id = connection.id;
            connection.terminal.remap_java_highlight(highlight_sets);
            connection
                .terminal
                .remap_java_agent_design(agent_design_ids);
            let mut entry = ImportedProfile::new(connection, group(id));
            if !entry.connection.incognito {
                entry.java_usage = usage(id);
            }
            entry.badge = source.library.os_badges.get(&id).cloned();
            entry.java_badge = source.library.java_os_badges.get(&id).cloned();
            if entry
                .badge
                .as_deref()
                .is_some_and(super::super::custom_os_badges::is_reference)
                && let Some(reference) = entry.badge.take()
            {
                entry.java_badge = Some(super::super::custom_os_badges::JavaBadgeHint::unresolved(
                    reference,
                ));
            }
            entry
        })
        .collect();
    let mut local_entries: Vec<_> = source
        .local_profiles
        .into_iter()
        .map(|mut profile| {
            profile.terminal.remap_java_highlight(highlight_sets);
            profile.terminal.remap_java_agent_design(agent_design_ids);
            ImportedLocal {
                group: group(profile.id),
                java_usage: usage(profile.id),
                tag: source
                    .protocol_history
                    .get(&profile.id)
                    .and_then(super::super::protocol::History::settings)
                    .map_or_else(String::new, |settings| settings.tag.clone()),
                profile,
                java_memory_id: None,
                java_favorite_id: None,
            }
        })
        .collect();
    let serial_entries: Vec<_> = source
        .serial_profiles
        .into_iter()
        .map(|mut profile| {
            profile.highlight_set = profile.highlight_set.as_deref().and_then(|id| {
                crate::terminal_highlight::resolve_java_backup_set(highlight_sets, id)
            });
            ImportedSerial {
                group: group(profile.id),
                java_usage: usage(profile.id),
                profile,
                java_memory_id: None,
                java_favorite_id: None,
            }
        })
        .collect();
    let telnet_entries: Vec<_> = source
        .telnet_profiles
        .into_iter()
        .map(|profile| ImportedTelnet {
            group: group(profile.id),
            java_usage: usage(profile.id),
            settings: source
                .protocol_history
                .get(&profile.id)
                .and_then(|history| history.settings().cloned())
                .unwrap_or_default(),
            java_favorite_id: None,
            profile,
        })
        .collect();
    let existing_favorites = existing_java_favorites(
        &store,
        &source.library.favorites,
        &entries,
        &local_entries,
        &serial_entries,
    );
    let ai_hints_changed = merge_java_ai_hints(&mut store.document, &entries, &mut local_entries);
    let mut favorites = BTreeSet::new();
    let (mut candidate, outcome) = stage_with_insertions(
        &store,
        &entries,
        &local_entries,
        &serial_entries,
        &telnet_entries,
        |row| {
            let (source_id, allocated_id) = row.ids();
            if source.library.favorites.contains(&source_id) {
                favorites.insert(allocated_id);
            }
        },
    )?;
    candidate
        .library
        .stage_java_favorites(favorites, existing_favorites);
    install_java_colors(
        &store.document.library,
        &mut candidate.library,
        &source.library.group_colors,
        source
            .library
            .java_group_colors
            .iter()
            .chain(&source.library.reviewed_java_group_colors),
    );
    install_java_isolation(
        &store.document.library,
        &mut candidate.library,
        &source.library.group_isolation,
        source
            .library
            .java_group_isolation
            .iter()
            .chain(&source.library.reviewed_java_group_isolation),
    );
    if outcome.imported == 0
        && !ai_hints_changed
        && !candidate
            .library
            .java_presentation_changed(&store.document.library)
        && !candidate
            .library
            .java_isolation_changed(&store.document.library)
    {
        return Ok(None);
    }
    encode(&candidate).map(Some)
}

fn existing_java_favorites(
    store: &Store,
    source_favorites: &BTreeSet<u64>,
    ssh: &[ImportedProfile],
    shells: &[ImportedLocal],
    serial: &[ImportedSerial],
) -> BTreeSet<u64> {
    use super::java_bindings::unique_profile;

    let group = |id| store.group_of(id).unwrap_or_default();
    let ssh = ssh.iter().filter_map(|entry| {
        let proposed = &entry.connection;
        if !source_favorites.contains(&proposed.id)
            || !matches!(
                proposed.login.auth,
                Auth::Prompt | Auth::KeyboardInteractive
            )
            || proposed
                .jump
                .as_ref()
                .is_some_and(|jump| !matches!(jump.auth, Auth::Prompt | Auth::KeyboardInteractive))
        {
            return None;
        }
        let mut comparison = proposed.clone();
        unique_profile(store.connections().iter().filter_map(|saved| {
            comparison.id = saved.id;
            (group(saved.id) == entry.group
                && *saved == comparison
                && store.os_badge_id(saved.id) == entry.badge.as_deref()
                && store.java_badge_hint(saved.id) == entry.java_badge.as_ref())
            .then_some(saved.id)
        }))
    });
    let shells = shells.iter().filter_map(|entry| {
        if !source_favorites.contains(&entry.profile.id) {
            return None;
        }
        let mut comparison = entry.profile.clone();
        unique_profile(store.local_profiles().iter().filter_map(|saved| {
            comparison.id = saved.id;
            (group(saved.id) == entry.group && *saved == comparison).then_some(saved.id)
        }))
    });
    let serial = serial.iter().filter_map(|entry| {
        if !source_favorites.contains(&entry.profile.id) {
            return None;
        }
        let mut comparison = entry.profile.clone();
        unique_profile(store.serial_profiles().iter().filter_map(|saved| {
            comparison.id = saved.id;
            comparison.pinned = saved.pinned;
            (group(saved.id) == entry.group && *saved == comparison).then_some(saved.id)
        }))
    });
    ssh.chain(shells).chain(serial).collect()
}

fn merge_java_ai_hints(
    document: &mut Document,
    entries: &[ImportedProfile],
    local_entries: &mut Vec<ImportedLocal>,
) -> bool {
    let group = |id| {
        document
            .library
            .membership
            .get(&id)
            .map_or("", String::as_str)
    };
    let mut changed = false;
    for entry in entries
        .iter()
        .filter(|entry| entry.connection.terminal.java_ai_profile.is_some())
    {
        let mut matches = document.connections.iter_mut().filter(|existing| {
            same_profile(
                existing,
                group(existing.id),
                &entry.connection,
                &entry.group,
            )
        });
        if let Some(existing) = matches.next()
            && matches.next().is_none()
            && existing.jump.as_ref().map(|login| &login.endpoint)
                == entry.connection.jump.as_ref().map(|login| &login.endpoint)
        {
            changed |= existing
                .terminal
                .merge_java_ai_profile(&entry.connection.terminal);
        }
    }
    let incoming = std::mem::take(local_entries);
    for entry in &incoming {
        let mut matches = document.local_profiles.iter_mut().filter(|existing| {
            group(existing.id) == entry.group && same_local_without_ai(existing, &entry.profile)
        });
        let Some(existing) = matches.next() else {
            local_entries.push(entry.clone());
            continue;
        };
        if matches.next().is_none()
            && !incoming.iter().any(|other| {
                other.group == entry.group
                    && other.profile.terminal.java_ai_profile
                        != entry.profile.terminal.java_ai_profile
                    && same_local_without_ai(&other.profile, &entry.profile)
            })
        {
            changed |= existing
                .terminal
                .merge_java_ai_profile(&entry.profile.terminal);
        }
    }
    changed
}

fn same_local_without_ai(existing: &LocalProfile, imported: &LocalProfile) -> bool {
    if existing.name != imported.name {
        return false;
    }
    let mut imported = imported.clone();
    imported.id = existing.id;
    imported
        .terminal
        .ai_profile
        .clone_from(&existing.terminal.ai_profile);
    imported
        .terminal
        .java_ai_profile
        .clone_from(&existing.terminal.java_ai_profile);
    imported.terminal.java_ai_profile_dismissed = existing.terminal.java_ai_profile_dismissed;
    existing == &imported
}

pub(super) fn encode(document: &Document) -> io::Result<Vec<u8>> {
    let bytes = serde_json::to_vec_pretty(document).map_err(invalid)?;
    super::super::decode_document(&bytes)?;
    Ok(bytes)
}

pub(super) fn stage(
    store: &Store,
    entries: &[ImportedProfile],
    local_entries: &[ImportedLocal],
    serial_entries: &[ImportedSerial],
    telnet_entries: &[ImportedTelnet],
) -> io::Result<(Document, Outcome)> {
    stage_with_insertions(
        store,
        entries,
        local_entries,
        serial_entries,
        telnet_entries,
        |_| {},
    )
}

pub(super) enum Inserted<'a> {
    Ssh(&'a ImportedProfile, &'a Connection),
    Local(&'a ImportedLocal, &'a LocalProfile),
    Serial(&'a ImportedSerial, &'a SerialProfile),
    Telnet(&'a ImportedTelnet, &'a super::super::TelnetProfile),
}

impl Inserted<'_> {
    pub(super) fn ids(&self) -> (u64, u64) {
        match self {
            Self::Ssh(entry, profile) => (entry.connection.id, profile.id),
            Self::Local(entry, profile) => (entry.profile.id, profile.id),
            Self::Serial(entry, profile) => (entry.profile.id, profile.id),
            Self::Telnet(entry, profile) => (entry.profile.id, profile.id),
        }
    }

    pub(super) fn java_favorite_id(&self) -> Option<&str> {
        match self {
            Self::Ssh(entry, _) => entry.java_favorite_id.as_deref(),
            Self::Local(entry, _) => entry.java_favorite_id.as_deref(),
            Self::Serial(entry, _) => entry.java_favorite_id.as_deref(),
            Self::Telnet(entry, _) => entry.java_favorite_id.as_deref(),
        }
    }

    fn restore_usage(&self, library: &mut library::Library) {
        let usage = match self {
            Self::Ssh(entry, _) => &entry.java_usage,
            Self::Local(entry, _) => &entry.java_usage,
            Self::Serial(entry, _) => &entry.java_usage,
            Self::Telnet(entry, _) => &entry.java_usage,
        };
        library.restore_use(self.ids().1, usage.count, usage.last_used, &usage.history);
    }
}

pub(super) fn stage_with_java_library(
    store: &Store,
    entries: &[ImportedProfile],
    local_entries: &[ImportedLocal],
    serial_entries: &[ImportedSerial],
    telnet_entries: &[ImportedTelnet],
    settings: &JavaLibrarySettings,
    mut inserted: impl FnMut(Inserted<'_>),
) -> io::Result<(Document, Outcome)> {
    let mut favorites = BTreeSet::new();
    let (mut candidate, outcome) = stage_with_insertions(
        store,
        entries,
        local_entries,
        serial_entries,
        telnet_entries,
        |row| {
            if row
                .java_favorite_id()
                .is_some_and(|id| settings.favorites.contains(id))
            {
                favorites.insert(row.ids().1);
            }
            inserted(row);
        },
    )?;
    candidate.library.stage_java_favorites(favorites, []);
    install_java_colors(
        &store.document.library,
        &mut candidate.library,
        &settings.group_colors,
        &settings.group_color_hints,
    );
    install_java_isolation(
        &store.document.library,
        &mut candidate.library,
        &settings.group_isolation,
        &settings.group_isolation_hints,
    );
    Ok((candidate, outcome))
}

fn install_java_colors<'a>(
    original: &library::Library,
    candidate: &mut library::Library,
    colors: &std::collections::BTreeMap<String, super::super::TabColor>,
    hints: impl IntoIterator<Item = &'a library::JavaGroupColor>,
) {
    for (path, color) in colors {
        if !original.groups.contains(path) && candidate.groups.contains(path) {
            candidate.group_colors.insert(path.clone(), *color);
        }
    }
    for hint in hints {
        if candidate.reviewed_java_group_colors.contains(hint) {
            continue;
        }
        if candidate.group_colors.get(&hint.source) == Some(&hint.color) {
            candidate.java_group_colors.remove(hint);
            candidate.reviewed_java_group_colors.insert(hint.clone());
        } else {
            candidate.java_group_colors.insert(hint.clone());
        }
    }
}

fn install_java_isolation<'a>(
    original: &library::Library,
    candidate: &mut library::Library,
    levels: &BTreeMap<String, crate::session_security::IsolationLevel>,
    hints: impl IntoIterator<Item = &'a library::JavaGroupIsolation>,
) {
    for (path, level) in levels {
        if !original.groups.contains(path) && candidate.groups.contains(path) {
            candidate.group_isolation.insert(path.clone(), *level);
        }
    }
    for hint in hints {
        candidate.stage_java_group_isolation(hint);
    }
}

pub(super) fn stage_with_insertions(
    store: &Store,
    entries: &[ImportedProfile],
    local_entries: &[ImportedLocal],
    serial_entries: &[ImportedSerial],
    telnet_entries: &[ImportedTelnet],
    mut inserted: impl FnMut(Inserted<'_>),
) -> io::Result<(Document, Outcome)> {
    let mut candidate = store.document.clone();
    let mut outcome = Outcome::default();
    for entry in entries {
        if candidate.connections.iter().any(|existing| {
            let folder = candidate.library.membership.get(&existing.id);
            same_profile(
                existing,
                folder.map_or("", String::as_str),
                &entry.connection,
                &entry.group,
            )
        }) {
            outcome.already_saved += 1;
            continue;
        }
        let mut connection = entry.connection.clone();
        connection.id = candidate.allocate_id()?;
        if !entry.group.is_empty() {
            ensure_group(&mut candidate.library, &entry.group)?;
            candidate
                .library
                .membership
                .insert(connection.id, entry.group.clone());
        }
        candidate
            .library
            .set_os_badge(connection.id, entry.badge.as_deref());
        if let Some(hint) = &entry.java_badge {
            candidate
                .library
                .java_os_badges
                .insert(connection.id, hint.clone());
        }
        let row = Inserted::Ssh(entry, &connection);
        row.restore_usage(&mut candidate.library);
        inserted(row);
        candidate.connections.push(connection);
        outcome.imported += 1;
    }
    for entry in local_entries {
        let mut profile = entry.profile.clone();
        if candidate.local_profiles.iter().any(|existing| {
            let group = candidate.library.membership.get(&existing.id);
            profile.id = existing.id;
            group.map_or("", String::as_str) == entry.group && *existing == profile
        }) {
            outcome.already_saved += 1;
            continue;
        }
        profile.id = candidate.allocate_id()?;
        if !entry.group.is_empty() {
            ensure_group(&mut candidate.library, &entry.group)?;
            candidate
                .library
                .membership
                .insert(profile.id, entry.group.clone());
        }
        if !entry.tag.is_empty() {
            candidate.protocol_history.insert(
                profile.id,
                super::super::protocol::History::settings_only(
                    super::super::protocol::EditorSettings {
                        tag: entry.tag.clone(),
                        ..Default::default()
                    },
                ),
            );
        }
        let row = Inserted::Local(entry, &profile);
        row.restore_usage(&mut candidate.library);
        inserted(row);
        candidate.local_profiles.push(profile);
        outcome.imported += 1;
    }
    for entry in serial_entries {
        let mut profile = entry.profile.clone();
        if candidate.serial_profiles.iter().any(|existing| {
            let group = candidate.library.membership.get(&existing.id);
            profile.id = existing.id;
            profile.pinned = existing.pinned;
            group.map_or("", String::as_str) == entry.group && *existing == profile
        }) {
            outcome.already_saved += 1;
            continue;
        }
        profile.id = candidate.allocate_id()?;
        profile.pinned = false;
        if !entry.group.is_empty() {
            ensure_group(&mut candidate.library, &entry.group)?;
            candidate
                .library
                .membership
                .insert(profile.id, entry.group.clone());
        }
        let row = Inserted::Serial(entry, &profile);
        row.restore_usage(&mut candidate.library);
        inserted(row);
        candidate.serial_profiles.push(profile);
        outcome.imported += 1;
    }
    for entry in telnet_entries {
        let mut profile = entry.profile.clone();
        if candidate.telnet_profiles.iter().any(|existing| {
            let group = candidate.library.membership.get(&existing.id);
            profile.id = existing.id;
            let existing_settings = candidate
                .protocol_history
                .get(&existing.id)
                .and_then(|history| history.settings());
            group.map_or("", String::as_str) == entry.group
                && *existing == profile
                && existing_settings.cloned().unwrap_or_default() == entry.settings
        }) {
            outcome.already_saved += 1;
            continue;
        }
        profile.id = candidate.allocate_id()?;
        if !entry.group.is_empty() {
            ensure_group(&mut candidate.library, &entry.group)?;
            candidate
                .library
                .membership
                .insert(profile.id, entry.group.clone());
        }
        if entry.settings != Default::default() {
            candidate.protocol_history.insert(
                profile.id,
                super::super::protocol::History::settings_only(entry.settings.clone()),
            );
        }
        let row = Inserted::Telnet(entry, &profile);
        row.restore_usage(&mut candidate.library);
        inserted(row);
        candidate.telnet_profiles.push(profile);
        outcome.imported += 1;
    }
    candidate.validate()?;
    Ok((candidate, outcome))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Profile(std::path::PathBuf);

    impl Profile {
        fn new() -> Self {
            let mut nonce = [0; 8];
            getrandom::fill(&mut nonce).unwrap();
            let directory = std::env::temp_dir().join(format!(
                "kortty-import-options-{:016x}",
                u64::from_ne_bytes(nonce)
            ));
            std::fs::create_dir(&directory).unwrap();
            Self(directory)
        }

        fn store(&self) -> Store {
            Store::open(self.0.join("connections.json")).unwrap()
        }
    }

    impl Drop for Profile {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn preview() -> Preview {
        Preview::parse_bytes(super::super::Format::Kortty, br#"
            <connections>
              <connection><name>Alpha</name><host>a.example</host><group>Ops</group><username></username></connection>
              <connection><name>Bravo</name><host>b.example</host><group>Ops</group><username>deploy</username><authMethod>PUBLIC_KEY</authMethod><jumpServer><enabled>true</enabled><host>jump.example</host><username>jump</username></jumpServer></connection>
              <connection><name>Child</name><host>child.example</host><group>Ops/Sub</group><username>child</username></connection>
              <connection><name>Sibling</name><host>sibling.example</host><group>Ops-Legacy</group><username>sibling</username></connection>
            </connections>
        "#).unwrap()
    }

    #[test]
    fn java_backup_use_history_follows_new_profiles_without_overwriting_local_counts() {
        let xml = br#"
            <connections>
              <connection id="ssh"><name>Remote</name><host>example.test</host><username>fixture</username><usageCount>7</usageCount><lastUsed>1700000000000</lastUsed><usageHistory>2023-10-01=4;2023-11-13=2;2023-11-14=1;2023-11-14=1;invalid=3</usageHistory></connection>
              <connection id="shell"><name>Shell</name><protocol>LOCAL_SHELL</protocol><usageCount>2</usageCount><lastUsed>1700000000123</lastUsed><usageHistory>2023-11-14=2</usageHistory></connection>
              <connection id="private"><name>Private</name><host>private.example.test</host><username>fixture</username><incognito>true</incognito><usageCount>9</usageCount><lastUsed>1700000000124</lastUsed><usageHistory>2023-11-14=9</usageHistory></connection>
              <connection id="bad"><name>Invalid history</name><host>bad.example.test</host><username>fixture</username><usageCount>-1</usageCount><lastUsed>9223372036854775807</lastUsed></connection>
            </connections>"#;
        let (source, imported) = Preview::java_backup(xml)
            .unwrap()
            .portable_java_backup()
            .unwrap();
        assert_eq!(imported, 4);
        let profile = Profile::new();
        let mut existing = profile.store();
        let mut seed = preview().entries[1].connection.clone();
        seed.id = 0;
        let existing_id = existing.save(seed).unwrap();
        let original = std::fs::read(existing.path()).unwrap();
        let merged =
            merge_java_backup(Some(&original), &source, &BTreeMap::new(), &BTreeMap::new())
                .unwrap()
                .unwrap();
        std::fs::write(existing.path(), &merged).unwrap();
        let mut reopened = profile.store();
        assert_eq!(reopened.use_count(existing_id), None);
        let remote = reopened
            .connections()
            .iter()
            .find(|row| row.name == "Remote")
            .unwrap()
            .id;
        let recent: Vec<_> = reopened.recent_ids().collect();
        assert_eq!(recent.len(), 2);
        assert_eq!(recent[1], remote);
        assert_eq!(reopened.local(recent[0]).unwrap().name, "Shell");
        assert_eq!(reopened.use_count(recent[0]), Some(2));
        assert_eq!(reopened.use_count(remote), Some(7));
        assert_eq!(reopened.last_used_at(remote), 1_700_000_000_000);
        let day = "2023-11-14".parse::<jiff::civil::Date>().unwrap();
        let history = reopened.usage_history(remote).unwrap().days_ending(day);
        assert_eq!(history[12].1, 2);
        assert_eq!(history[13].1, 2);
        assert_eq!(
            reopened.usage_history(recent[0]).unwrap().days_ending(day)[13].1,
            2
        );
        let private = reopened
            .connections()
            .iter()
            .find(|row| row.name == "Private")
            .unwrap()
            .id;
        assert!(reopened.usage_history(private).is_none());
        reopened.record_used_at(remote, 1_700_000_000_200).unwrap();
        assert_eq!(reopened.use_count(remote), Some(8));
        let native_history = reopened.usage_history(remote).unwrap().clone();
        let local = std::fs::read(reopened.path()).unwrap();
        assert!(
            merge_java_backup(Some(&local), &source, &BTreeMap::new(), &BTreeMap::new())
                .unwrap()
                .is_none()
        );
        assert_eq!(profile.store().usage_history(remote), Some(&native_history));

        let plain_profile = Profile::new();
        let mut ordinary = plain_profile.store();
        let plain = Preview::parse_bytes(super::super::Format::Kortty, xml).unwrap();
        let staged = plain.prepare(&Options::default(), &ordinary).unwrap();
        assert_eq!(staged.outcome().imported, 4);
        staged.apply(&mut ordinary).unwrap();
        assert!(ordinary.document.library.use_counts.is_empty());
        assert!(ordinary.document.library.usage_history.is_empty());
        assert_eq!(ordinary.recent_ids().count(), 0);
    }

    #[test]
    fn exact_folder_filter_and_destination_are_applied_before_commit() {
        let profile = Profile::new();
        let mut store = profile.store();
        let options = Options {
            source_groups: Some(BTreeSet::from([SourceGroup::Named("Ops".into())])),
            destination: Destination::New("Review/Imported".into()),
            include_username: false,
            include_jump: false,
            include_tunnels: false,
            ..Options::default()
        };
        let plan = preview().prepare(&options, &store).unwrap();
        assert_eq!(plan.outcome().imported, 2);
        assert!(
            plan.entries()
                .all(|(entry, group)| group == "Review/Imported"
                    && entry.login.endpoint.username.is_empty()
                    && entry.jump.is_none()
                    && entry.tunnels.is_empty())
        );
        plan.apply(&mut store).unwrap();
        assert_eq!(store.connections().len(), 2);
        assert!(store.has_group("Review/Imported"));
        assert!(!store.has_group("Ops/Sub"));
        let duplicate = preview()
            .prepare(
                &Options {
                    destination: Destination::Existing("Review/Imported".into()),
                    ..options
                },
                &store,
            )
            .unwrap();
        assert_eq!(
            duplicate.outcome(),
            Outcome {
                imported: 0,
                already_saved: 2
            }
        );
        let mut stale = profile.store();
        store.create_group(None, "Other").unwrap();
        let bytes = std::fs::read(store.path()).unwrap();
        assert!(duplicate.apply(&mut stale).is_ok());
        assert_eq!(std::fs::read(store.path()).unwrap(), bytes);
    }

    #[test]
    fn local_replacements_preserve_the_selected_authentication_method() {
        let profile = Profile::new();
        let store = profile.store();
        let plan = preview()
            .prepare(
                &Options {
                    credential: Some(CredentialReplacement {
                        id: "local-credential".into(),
                        username: Some("operator".into()),
                    }),
                    key: Some(9),
                    ..Options::default()
                },
                &store,
            )
            .unwrap();
        for (entry, _) in plan.entries() {
            assert_eq!(entry.login.endpoint.username, "operator");
            assert_eq!(
                entry.login.auth.credential_reference(),
                Some("local-credential")
            );
            assert_eq!(entry.login.auth.registered_key(), Some(9));
            let expected = if entry.name == "Bravo" {
                AuthMethod::PublicKey
            } else {
                AuthMethod::Password
            };
            assert_eq!(entry.login.auth.method(), expected);
        }
    }

    #[test]
    fn encrypted_source_passwords_require_an_explicit_disposition() {
        let profile = Profile::new();
        let mut store = profile.store();
        let preview = Preview::parse_bytes(
            super::super::Format::Kortty,
            br#"
            <connections><connection><name>Protected</name><host>example.test</host>
              <username>user</username><encryptedPassword>source-encrypted-value</encryptedPassword>
            </connection></connections>
        "#,
        )
        .unwrap();
        assert!(preview.apply(&mut store).is_err());
        assert!(store.connections().is_empty());
        let plan = preview
            .prepare(
                &Options {
                    include_password: false,
                    ..Options::default()
                },
                &store,
            )
            .unwrap();
        assert_eq!(plan.unimported_passwords(), 0);
        assert_eq!(plan.apply(&mut store).unwrap().imported, 1);
    }
}
