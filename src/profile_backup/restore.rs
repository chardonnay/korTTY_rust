//! Replay a validated restore before opening any live profile stores.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, TryLockError};
use std::io::{self, Read, Write as _};
use std::path::{Path, PathBuf};

use kortty_vault::Vault;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use super::java_migration::{CONNECTIONS, SchedulerSource, ToolbarSource};
use super::{
    QueuedRestore, Snapshot, archive, data, java_credential_restore, java_migration, java_scheduler,
};
use crate::ai_manager::backup as ai_backup;
use crate::connection_store::{
    Store,
    import::{JavaTargetReuse, java_connection_candidate, normalize_java_group_path},
};
use crate::private_files::{Directory, nonce};
use crate::session_journal::markers;
use crate::snippet_window::session as snippet_session;
use crate::ssh_key_catalog::{self, Catalog, KeySource};
use crate::terminal_agent::history as agent_history;
use crate::workspace::backup_data::{self, java_toolbar, workflow_headers};
use crate::{snippets, terminal_highlight};

#[cfg(test)]
mod java_ai_tests;
mod java_jobs;
mod java_keys;
mod java_memory;
pub(crate) use java_memory::{Review as JavaMemoryReview, Target as JavaMemoryTarget};
#[cfg(test)]
mod java_scheduler_tests;
mod merge;
#[cfg(test)]
mod tests;

const LEASE: &str = ".profile.lock";
const PENDING: &str = ".pending-backup-restore";
const PENDING_MAGIC: &[u8] = b"kortty restore\x01";
const PENDING_MAGIC_WITH_MODE: &[u8] = b"kortty restore\x02";
const KEEP_EXISTING: u8 = 1;
const JAVA_ADDITIVE: u8 = 2;
const JAVA_PASSWORDS: u8 = 3;
const JAVA_PASSWORDS_COMMITTING: u8 = 4;
const JAVA_CREDENTIALS: u8 = 5;
const JAVA_CREDENTIALS_COMMITTING: u8 = 6;
const JAVA_JOBS: u8 = 7;
const JAVA_JOBS_COMMITTING: u8 = 8;
const JAVA_MEMORY: u8 = 9;
const JAVA_MEMORY_COMMITTING: u8 = 10;
const JAVA_TOOLBAR: u8 = 11;
const JAVA_TOOLBAR_COMMITTING: u8 = 12;
const JAVA_ADDITIVE_REVIEWED: u8 = 13;
const JAVA_ADDITIVE_REVIEWED_COMMITTING: u8 = 14;
const VAULT: &str = "vault/vault.bin";
const MAX_PASSWORD_PLAN: usize = 16 * 1024;
const MAX_CREDENTIAL_PLAN: usize = 128 * 1024;
const NONCE_LEN: usize = 32;
const PINS: &str = "ssh/known_hosts";
const JOBS: &str = "jobs.json";
const RECORDINGS: &str = "job-recordings";
const JOB_HISTORY: &str = "job-history";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RestoreMode {
    Replace,
    KeepExisting,
    JavaAdditive,
}

pub(crate) struct ProfileLease {
    lock: File,
    root: PathBuf,
}

impl ProfileLease {
    pub(crate) fn acquire(root: &Path, protect_pins: impl Fn() -> bool) -> io::Result<Self> {
        Self::acquire_with_header_policy(
            root,
            protect_pins,
            snippets::custom_script_headers_allowed,
        )
    }

    fn acquire_with_header_policy(
        root: &Path,
        protect_pins: impl Fn() -> bool,
        allow_headers: impl Fn() -> bool,
    ) -> io::Result<Self> {
        let (root, directory) = open_root(root)?;
        let lease = Self {
            lock: directory.open_lock(LEASE)?,
            root,
        };
        lease.lock.try_lock_shared().map_err(lock_error)?;
        if missing(directory.open_private_file(PENDING))?.is_some() {
            lease.lock.unlock()?;
            lease.lock.try_lock().map_err(lock_error)?;
            if let Some(file) = missing(directory.open_private_file(PENDING))? {
                apply_pending(&lease.root, &directory, file, &protect_pins, &allow_headers)
                    .map_err(|error| {
                        io::Error::new(
                            error.kind(),
                            format!("The backup restore is still pending. {error}"),
                        )
                    })?;
            }
            lease.lock.unlock()?;
            lease.lock.try_lock_shared().map_err(lock_error)?;
        }
        Ok(lease)
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }
}

impl Drop for ProfileLease {
    fn drop(&mut self) {
        let _ = self.lock.unlock();
    }
}

#[cfg(test)]
fn queue(root: &Path, snapshot: Snapshot, protect_pins: bool) -> io::Result<bool> {
    queue_with_mode(root, snapshot, RestoreMode::Replace, protect_pins)
}

pub(super) fn queue_with_mode(
    root: &Path,
    snapshot: Snapshot,
    mode: RestoreMode,
    protect_pins: bool,
) -> io::Result<bool> {
    queue_with_header_policy(
        root,
        snapshot,
        mode,
        protect_pins,
        snippets::custom_script_headers_allowed,
    )
}

fn queue_with_header_policy(
    root: &Path,
    mut snapshot: Snapshot,
    mode: RestoreMode,
    protect_pins: bool,
    allow_headers: impl FnOnce() -> bool,
) -> io::Result<bool> {
    let (_, directory) = open_root(root)?;
    check_script_headers(&directory, &snapshot, mode, allow_headers)?;
    let mut reviewed_java = false;
    match mode {
        RestoreMode::Replace => check_pins(&directory, &snapshot, protect_pins)?,
        RestoreMode::KeepExisting => {
            if protect_pins {
                snapshot.remove(PINS);
            }
        }
        RestoreMode::JavaAdditive => {
            check_java_delta(&snapshot, None)?;
            reviewed_java = prepare_java_highlights(&directory, &snapshot)?.reviewed;
        }
    }
    let payload = archive::encode_snapshot(&snapshot)?;
    drop(snapshot);
    let id = nonce()?;
    let mut pending = Zeroizing::new(Vec::with_capacity(
        PENDING_MAGIC_WITH_MODE.len() + 1 + NONCE_LEN + payload.len(),
    ));
    match mode {
        RestoreMode::Replace => pending.extend_from_slice(PENDING_MAGIC),
        RestoreMode::KeepExisting | RestoreMode::JavaAdditive => {
            pending.extend_from_slice(PENDING_MAGIC_WITH_MODE);
            pending.push(match mode {
                RestoreMode::KeepExisting => KEEP_EXISTING,
                _ if reviewed_java => JAVA_ADDITIVE_REVIEWED,
                _ => JAVA_ADDITIVE,
            });
        }
    }
    pending.extend_from_slice(id.as_bytes());
    pending.extend_from_slice(&payload);
    directory.publish_copy(PENDING, &pending)?;
    Ok(directory.sync().is_ok())
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct JavaPasswordPlan {
    vault_before: [u8; 32],
    vault_after: [u8; 32],
    ids: Vec<String>,
    connections: Option<ConnectionRevision>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct JavaCredentialPlan {
    vault: Option<VaultRevision>,
    connections: Option<ConnectionRevision>,
    keys: Option<java_keys::Revision>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    jobs: Option<[u8; 32]>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct VaultRevision {
    before: [u8; 32],
    after: [u8; 32],
    ids: Vec<String>,
}

impl From<JavaPasswordPlan> for JavaCredentialPlan {
    fn from(plan: JavaPasswordPlan) -> Self {
        Self {
            vault: Some(VaultRevision {
                before: plan.vault_before,
                after: plan.vault_after,
                ids: plan.ids,
            }),
            connections: plan.connections,
            keys: None,
            jobs: None,
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ConnectionRevision {
    before: Option<[u8; 32]>,
    after: [u8; 32],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scoped_memory: Option<[u8; 32]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    toolbar: Option<[u8; 32]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    highlight_bindings: Option<[u8; 32]>,
}

#[derive(Clone)]
pub(crate) struct PendingJavaCancellation {
    root: PathBuf,
    id: String,
    stamp: crate::private_files::FileStamp,
}

/// Offers recovery for a reviewed Java restore that has not started publishing.
pub(crate) fn pending_java_cancellation(
    root: &Path,
) -> io::Result<Option<PendingJavaCancellation>> {
    let (root, directory) = open_root(root)?;
    let lock = directory.open_lock(LEASE)?;
    lock.try_lock().map_err(lock_error)?;
    Ok(
        unstarted_java_id(&directory)?.map(|(id, stamp)| PendingJavaCancellation {
            root,
            id,
            stamp,
        }),
    )
}

pub(crate) fn discard_pending_java(cancellation: &PendingJavaCancellation) -> io::Result<()> {
    let (_, directory) = open_root(&cancellation.root)?;
    let lock = directory.open_lock(LEASE)?;
    lock.try_lock().map_err(lock_error)?;
    let current = unstarted_java_id(&directory)?;
    if !current.is_some_and(|(id, stamp)| id == cancellation.id && stamp == cancellation.stamp) {
        return Err(io::Error::other(
            "The pending Java import changed or started applying.",
        ));
    }
    directory.remove_unchanged(PENDING, &cancellation.stamp)?;
    directory.sync()
}

fn unstarted_java_id(
    directory: &Directory,
) -> io::Result<Option<(String, crate::private_files::FileStamp)>> {
    let Some(file) = missing(directory.open_private_file(PENDING))? else {
        return Ok(None);
    };
    let stamp = crate::private_files::FileStamp::read(&file)?;
    let mut header = [0; PENDING_MAGIC_WITH_MODE.len() + 1 + NONCE_LEN];
    match (&file).read_exact(&mut header) {
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        result => result?,
    }
    stamp.require_unchanged(&file)?;
    let Some((&mode, body)) = header
        .strip_prefix(PENDING_MAGIC_WITH_MODE)
        .and_then(|body| body.split_first())
    else {
        return Ok(None);
    };
    if committing_java_mode(mode).is_none() {
        return Ok(None);
    }
    pending_body(body).map(|(id, _)| Some((id.to_owned(), stamp)))
}

pub(super) fn read_java_connections(root: &Path) -> io::Result<Option<Zeroizing<Vec<u8>>>> {
    let (_, directory) = open_root(root)?;
    read_connections(&directory)
}

fn read_connections(directory: &Directory) -> io::Result<Option<Zeroizing<Vec<u8>>>> {
    missing(directory.open_file(CONNECTIONS))?
        .map(|file| read_bounded(file, data::file_limit(CONNECTIONS)))
        .transpose()
}

fn stage_java_connections(
    directory: &Directory,
    source: &[u8],
    library: crate::connection_store::import::JavaLibrarySettings,
    reuse: JavaTargetReuse,
) -> io::Result<Option<java_credential_restore::Connections>> {
    let current = read_connections(directory)?;
    let policy = crate::clipboard_policy::ClipboardPolicy::load();
    let mut import = crate::connection_store::import::prepare_java_connection_import_with_library(
        source,
        current.as_deref().map(Vec::as_slice),
        policy.server_access(),
        library,
    )?;
    import.reuse_targets(current.as_deref().map(Vec::as_slice), reuse);
    Ok(import
        .contents
        .map(|contents| java_credential_restore::Connections {
            before: current
                .as_deref()
                .map(|bytes| java_credential_restore::digest(bytes)),
            contents: Zeroizing::new(contents),
            routes: import.routes,
            memory_ids: import.memory_ids,
            profile_ids: import.profile_ids,
            groups: import.groups,
        }))
}

fn stage_java_toolbar(
    directory: &Directory,
    snapshot: &mut Snapshot,
    layout: java_toolbar::Source,
    connections: Option<&java_credential_restore::Connections>,
    notes: &mut Vec<String>,
) -> io::Result<Option<[u8; 32]>> {
    let catalogue = connections
        .filter(|_| layout.uses_profiles())
        .map(|connections| {
            java_connection_candidate(&connections.contents).map(|store| (connections, store))
        })
        .transpose()?;
    let staged = layout.stage(
        |source_id| catalogue.as_ref()?.0.profile_ids.get(source_id).copied(),
        |source_path| {
            let (connections, store) = catalogue.as_ref()?;
            let path = normalize_java_group_path(source_path);
            let expected = connections
                .groups
                .toolbar_members(source_path, &connections.profile_ids)?;
            let actual: BTreeSet<_> = store.direct_group_ids(&path).collect();
            (expected == actual).then_some(path)
        },
    )?;
    if directory.has_entry(java_toolbar::FILE)? {
        notes.push("The existing toolbar layout takes precedence.".into());
    } else if staged.unavailable != 0 {
        notes.push(format!(
            "{} Java toolbar buttons were retained as unavailable because their actions or exact targets could not be matched.",
            staged.unavailable
        ));
    }
    let revision = staged
        .bound
        .then(|| java_credential_restore::digest(&staged.contents));
    snapshot.insert(java_toolbar::FILE.into(), Zeroizing::new(staged.contents));
    Ok(revision)
}

pub(super) fn queue_java_transaction(
    root: &Path,
    mut snapshot: Snapshot,
    prepared: Option<java_credential_restore::Prepared>,
    scheduler: Option<(SchedulerSource, &crate::scheduler_window::SharedTargets)>,
    scoped_memory: Option<java_migration::memory::Source>,
    toolbar: Option<ToolbarSource>,
    connection_library: crate::connection_store::import::JavaLibrarySettings,
) -> io::Result<QueuedRestore> {
    let (_, directory) = open_root(root)?;
    if !snapshot.is_empty() {
        check_java_delta(&snapshot, None)?;
    }
    data::validate_java(&snapshot)?;
    let transactional_credentials = prepared.is_some();
    let mut prepared = prepared.unwrap_or_default();
    let highlights = prepare_java_highlights(&directory, &snapshot)?;
    let highlight_bindings = highlight_digest(&highlights.set_ids)?;
    if prepared.connections.is_some()
        && prepared
            .highlight_bindings
            .is_some_and(|reviewed| reviewed != highlight_bindings)
    {
        return Err(highlight_revision_error());
    }
    let connection_library = connection_library.with_highlight_sets(highlights.set_ids);
    let mut scheduler_notes = Vec::new();
    let source_connections = scheduler
        .as_ref()
        .map(|(source, _)| &source.connections)
        .or_else(|| scoped_memory.as_ref().map(|source| &source.connections))
        .or_else(|| {
            toolbar
                .as_ref()
                .and_then(|source| source.connections.as_ref())
        });
    let reuse = JavaTargetReuse {
        toolbar: toolbar
            .as_ref()
            .is_some_and(|source| source.layout.uses_profiles()),
        scheduler: scheduler.is_some(),
    };
    let mut plain = if prepared.connections.is_none()
        && (snapshot.contains_key(CONNECTIONS) || reuse.scheduler || reuse.toolbar)
    {
        source_connections
            .map(|source| stage_java_connections(&directory, source, connection_library, reuse))
            .transpose()?
            .flatten()
    } else {
        None
    };
    if prepared.connections.is_none()
        && plain.is_none()
        && scoped_memory
            .as_ref()
            .and_then(|source| source.review.as_ref())
            .is_some_and(JavaMemoryReview::selected)
    {
        plain = java_memory::existing_catalogue(&directory)?;
        if plain.is_none() {
            return Err(invalid(
                "Saved connections changed. Open the backup again to review AI Memory destinations.",
            ));
        }
    }
    let catalogue = prepared.connections.as_ref().or(plain.as_ref());
    let jobs = scheduler
        .map(|(source, shared)| {
            java_jobs::stage(
                &directory,
                &snapshot,
                catalogue,
                source,
                shared,
                &crate::clipboard_policy::ClipboardPolicy::load(),
                &mut scheduler_notes,
            )
        })
        .transpose()?
        .flatten();
    let job_revision = jobs
        .as_deref()
        .map(|bytes| java_credential_restore::digest(bytes));
    if let Some(jobs) = jobs {
        snapshot.insert(JOBS.into(), jobs);
    }
    let memory = scoped_memory
        .map(|source| java_memory::stage(source, &snapshot, catalogue, &mut scheduler_notes))
        .transpose()?
        .unwrap_or_default();
    let memory_revision = (!memory.is_empty()).then(|| java_memory::digest(&memory));
    let toolbar_revision = toolbar
        .map(|source| {
            stage_java_toolbar(
                &directory,
                &mut snapshot,
                source.layout,
                catalogue,
                &mut scheduler_notes,
            )
        })
        .transpose()?
        .flatten();
    let bound_catalogue =
        job_revision.is_some() || memory_revision.is_some() || toolbar_revision.is_some();
    if !bound_catalogue && !transactional_credentials {
        if snapshot.is_empty() {
            return Err(invalid(
                "No Java Scheduler jobs or connection AI Memory could be matched to this profile.",
            ));
        }
        let durable = queue_with_mode(root, snapshot, RestoreMode::JavaAdditive, false)?;
        return Ok(QueuedRestore {
            durable,
            scheduler_notes,
        });
    }
    snapshot.extend(memory);
    if bound_catalogue {
        prepared.connections = prepared.connections.or(plain);
    }
    let credential_ids = prepared
        .vault
        .as_ref()
        .map_or(&[][..], |vault| vault.ids.as_slice());
    require_java_web_credential_policy(credential_ids)?;
    let keys = prepared
        .keys
        .map(|keys| java_keys::stage(&directory, &mut snapshot, keys, credential_ids))
        .transpose()?;
    let key_ids = keys
        .as_ref()
        .map_or_else(Vec::new, java_keys::Revision::ids);
    let connections = if let Some(connections) = prepared.connections {
        let after = java_credential_restore::digest(&connections.contents);
        let plan = ConnectionRevision {
            before: connections.before,
            after,
            scoped_memory: memory_revision,
            toolbar: toolbar_revision,
            highlight_bindings: snapshot
                .contains_key(terminal_highlight::FILE)
                .then_some(highlight_bindings),
        };
        require_connection_revision(&directory, &plan, false)?;
        let policy = crate::clipboard_policy::ClipboardPolicy::load();
        crate::connection_store::import::check_java_connection_routes(
            &connections.contents,
            credential_ids,
            &key_ids,
            policy.server_access(),
        )?;
        snapshot.insert(CONNECTIONS.into(), connections.contents);
        Some(plan)
    } else {
        None
    };
    let vault = if let Some(vault) = prepared.vault {
        let revision = VaultRevision {
            before: vault.before,
            after: vault.after,
            ids: vault.ids,
        };
        revision.validate(&vault.snapshot)?;
        directory.subdirectory("vault", false)?;
        // An unlocked desktop vault owns its lease until shutdown.
        let current = Vault::encrypted_envelope(crate::profile::vault_path_at(root))
            .map_err(io::Error::other)?;
        if java_credential_restore::digest(&current) != revision.before {
            return Err(io::Error::other(
                "The destination vault changed after the Java credential review.",
            ));
        }
        snapshot.insert(VAULT.into(), vault.snapshot);
        Some(revision)
    } else {
        None
    };
    let (mode, encoded) = if bound_catalogue || keys.is_some() {
        let plan = JavaCredentialPlan {
            vault,
            connections,
            keys,
            jobs: job_revision,
        };
        let mode = if job_revision.is_some() {
            JAVA_JOBS
        } else if plan.keys.is_some() {
            JAVA_CREDENTIALS
        } else if memory_revision.is_some() {
            JAVA_MEMORY
        } else {
            JAVA_TOOLBAR
        };
        (mode, serde_json::to_vec(&plan))
    } else {
        let vault = vault.ok_or_else(|| invalid("The Java credential review is empty."))?;
        let plan = JavaPasswordPlan {
            vault_before: vault.before,
            vault_after: vault.after,
            ids: vault.ids,
            connections,
        };
        (JAVA_PASSWORDS, serde_json::to_vec(&plan))
    };
    let encoded = encoded.map_err(io::Error::other)?;
    if encoded.len() > java_plan_limit(mode) {
        return Err(invalid("Java backup restore exceeds its review limit."));
    }
    let payload = archive::encode_snapshot(&snapshot)?;
    let id = nonce()?;
    directory.publish_with(PENDING, |file| {
        file.write_all(PENDING_MAGIC_WITH_MODE)?;
        file.write_all(&[mode])?;
        file.write_all(id.as_bytes())?;
        file.write_all(&(encoded.len() as u32).to_le_bytes())?;
        file.write_all(&encoded)?;
        file.write_all(&payload)
    })?;
    Ok(QueuedRestore {
        durable: directory.sync().is_ok(),
        scheduler_notes,
    })
}

fn open_root(root: &Path) -> io::Result<(PathBuf, Directory)> {
    if !root.is_absolute() {
        return Err(invalid("The profile path must be absolute."));
    }
    // Resolve an existing profile alias or its nearest existing ancestor once.
    // Creating the remaining components through handles still refuses redirects.
    for ancestor in root.ancestors() {
        match fs::canonicalize(ancestor) {
            Ok(parent) => {
                let relative = root.strip_prefix(ancestor).map_err(io::Error::other)?;
                let create = !relative.as_os_str().is_empty();
                let path = if create {
                    parent.join(relative)
                } else {
                    parent
                };
                let directory = Directory::open(&path, create)?;
                return Ok((path, directory));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::NotFound,
        "The profile has no existing parent.",
    ))
}

fn apply_pending(
    root: &Path,
    directory: &Directory,
    file: File,
    protect_pins: &impl Fn() -> bool,
    allow_headers: &impl Fn() -> bool,
) -> io::Result<()> {
    let pending = read_bounded(
        file,
        PENDING_MAGIC_WITH_MODE.len()
            + 1
            + NONCE_LEN
            + 4
            + MAX_CREDENTIAL_PLAN
            + archive::MAX_PAYLOAD_BYTES,
    )?;
    if let Some((&mode, body)) = pending
        .strip_prefix(PENDING_MAGIC_WITH_MODE)
        .and_then(|body| body.split_first())
        && matches!(
            mode,
            JAVA_PASSWORDS
                | JAVA_PASSWORDS_COMMITTING
                | JAVA_CREDENTIALS
                | JAVA_CREDENTIALS_COMMITTING
                | JAVA_JOBS
                | JAVA_JOBS_COMMITTING
                | JAVA_MEMORY
                | JAVA_MEMORY_COMMITTING
                | JAVA_TOOLBAR
                | JAVA_TOOLBAR_COMMITTING
        )
    {
        let (_, payload) = pending_body(body)?;
        apply_java_transaction(root, directory, mode, payload, body, allow_headers)?;
        directory.remove_copy(PENDING)?;
        let _ = directory.sync();
        return Ok(());
    }
    let (mode, body, committing) = if let Some(body) = pending.strip_prefix(PENDING_MAGIC) {
        (RestoreMode::Replace, body, None)
    } else if let Some((flag, body)) = pending
        .strip_prefix(PENDING_MAGIC_WITH_MODE)
        .and_then(|body| body.split_first())
    {
        let mode = match *flag {
            KEEP_EXISTING => RestoreMode::KeepExisting,
            JAVA_ADDITIVE | JAVA_ADDITIVE_REVIEWED | JAVA_ADDITIVE_REVIEWED_COMMITTING => {
                RestoreMode::JavaAdditive
            }
            _ => return Err(invalid("Invalid pending backup restore mode.")),
        };
        let committing = committing_java_mode(*flag).filter(|_| *flag == JAVA_ADDITIVE_REVIEWED);
        (mode, body, committing)
    } else {
        return Err(invalid("Invalid pending backup restore mode."));
    };
    let (id, payload) = pending_body(body)?;
    let id = id.to_owned();
    let mut snapshot = archive::decode_snapshot(payload)?;
    if mode == RestoreMode::JavaAdditive {
        check_java_delta(&snapshot, None)?;
        data::validate_java(&snapshot)?;
    } else {
        data::validate(&snapshot)?;
    }
    data::ai::prepare(&mut snapshot)?;
    if let Some(jobs) = snapshot.get_mut(JOBS) {
        *jobs = Zeroizing::new(data::portable_jobs(jobs)?);
    }
    let _snippet_lock = if snapshot.contains_key(snippets::FILE_NAME)
        || mode == RestoreMode::Replace && directory.has_entry(snippets::FILE_NAME)?
    {
        Some(snippets::StoreLock::acquire_for_restore(root)?)
    } else {
        None
    };
    let _marker_lock = (snapshot.contains_key(markers::FILE)
        || mode == RestoreMode::Replace && directory.has_entry(markers::FILE)?)
    .then(|| markers::lock_settings(directory))
    .transpose()?;
    check_script_headers(directory, &snapshot, mode, allow_headers)?;
    if mode != RestoreMode::JavaAdditive {
        crate::profile::session::Store::purge_saved_output(root)?;
    }
    match mode {
        RestoreMode::Replace => {
            apply_replace(root, directory, &id, &snapshot, protect_pins, allow_headers)?
        }
        RestoreMode::KeepExisting => {
            merge::apply(directory, &snapshot, protect_pins, allow_headers)?
        }
        RestoreMode::JavaAdditive => apply_java_delta(directory, &snapshot, allow_headers, || {
            if let Some(committing) = committing {
                mark_java_committing(directory, committing, body)?;
            }
            Ok(())
        })?,
    }
    directory.remove_copy(PENDING)?;
    // A repeated marker after a power loss safely replays the same snapshot.
    let _ = directory.sync();
    Ok(())
}

fn pending_body(body: &[u8]) -> io::Result<(&str, &[u8])> {
    let (id, payload) = body
        .split_at_checked(NONCE_LEN)
        .ok_or_else(|| invalid("Invalid pending backup restore."))?;
    let id = std::str::from_utf8(id)
        .ok()
        .filter(|id| {
            id.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
        .ok_or_else(|| invalid("Invalid pending backup restore identifier."))?;
    Ok((id, payload))
}

fn java_plan_limit(mode: u8) -> usize {
    if matches!(mode, JAVA_PASSWORDS | JAVA_PASSWORDS_COMMITTING) {
        MAX_PASSWORD_PLAN
    } else {
        MAX_CREDENTIAL_PLAN
    }
}

fn committing_java_mode(mode: u8) -> Option<u8> {
    Some(match mode {
        JAVA_PASSWORDS => JAVA_PASSWORDS_COMMITTING,
        JAVA_CREDENTIALS => JAVA_CREDENTIALS_COMMITTING,
        JAVA_JOBS => JAVA_JOBS_COMMITTING,
        JAVA_MEMORY => JAVA_MEMORY_COMMITTING,
        JAVA_TOOLBAR => JAVA_TOOLBAR_COMMITTING,
        JAVA_ADDITIVE_REVIEWED => JAVA_ADDITIVE_REVIEWED_COMMITTING,
        _ => return None,
    })
}

fn apply_java_transaction(
    root: &Path,
    directory: &Directory,
    mode: u8,
    payload: &[u8],
    body: &[u8],
    allow_headers: &impl Fn() -> bool,
) -> io::Result<()> {
    let committing = committing_java_mode(mode);
    let unstarted = committing.is_some();
    let (size, payload) = payload
        .split_first_chunk::<4>()
        .ok_or_else(|| invalid("Invalid Java credential restore plan."))?;
    let size = u32::from_le_bytes(*size) as usize;
    let (encoded, payload) = payload
        .split_at_checked(size)
        .filter(|_| size <= java_plan_limit(mode))
        .ok_or_else(|| invalid("Invalid Java credential restore plan size."))?;
    let plan: JavaCredentialPlan = if matches!(mode, JAVA_PASSWORDS | JAVA_PASSWORDS_COMMITTING) {
        serde_json::from_slice::<JavaPasswordPlan>(encoded).map(Into::into)
    } else {
        serde_json::from_slice::<JavaCredentialPlan>(encoded)
    }
    .map_err(|_| invalid("Invalid Java credential restore plan."))?;
    if matches!(mode, JAVA_CREDENTIALS | JAVA_CREDENTIALS_COMMITTING) && plan.keys.is_none() {
        return Err(invalid(
            "Java credential restore is missing its managed keys.",
        ));
    }
    let mut snapshot = archive::decode_snapshot(payload)?;
    let memory_revision = plan
        .connections
        .as_ref()
        .and_then(|plan| plan.scoped_memory);
    let toolbar_revision = plan.connections.as_ref().and_then(|plan| plan.toolbar);
    if matches!(mode, JAVA_TOOLBAR | JAVA_TOOLBAR_COMMITTING) && toolbar_revision.is_none() {
        return Err(invalid(
            "The Java toolbar restore is missing its reviewed layout.",
        ));
    }
    if matches!(mode, JAVA_MEMORY | JAVA_MEMORY_COMMITTING) && memory_revision.is_none() {
        return Err(invalid(
            "The Java AI Memory restore is missing its reviewed files.",
        ));
    }
    let memory = memory_revision
        .map(|revision| java_memory::take(&mut snapshot, revision))
        .transpose()?;
    let incoming_jobs = if matches!(mode, JAVA_JOBS | JAVA_JOBS_COMMITTING) {
        let bytes = snapshot
            .remove(JOBS)
            .filter(|bytes| plan.jobs == Some(java_credential_restore::digest(bytes)))
            .ok_or_else(|| invalid("Invalid reviewed Java Scheduler jobs."))?;
        Some(java_scheduler::decode(&bytes)?)
    } else {
        if plan.jobs.is_some() {
            return Err(invalid("Unexpected Java Scheduler restore plan."));
        }
        None
    };
    let vault = plan
        .vault
        .as_ref()
        .map(|revision| {
            let vault = snapshot
                .remove(VAULT)
                .ok_or_else(|| invalid("Java credential restore is missing its sealed vault."))?;
            revision.require_current(root, directory, &vault, !unstarted)?;
            Ok::<_, io::Error>(vault)
        })
        .transpose()?;
    let credential_ids = plan
        .vault
        .as_ref()
        .map_or(&[][..], |vault| vault.ids.as_slice());
    let _connection_lock = (plan.connections.is_some() || snapshot.contains_key(CONNECTIONS))
        .then(|| {
            crate::connection_store::StoreLock::acquire(&crate::profile::connections_path_at(root))
        })
        .transpose()?;
    let _key_lock = plan
        .keys
        .as_ref()
        .map(|_| ssh_key_catalog::lock_for_restore(directory))
        .transpose()?;
    let keys = plan
        .keys
        .map(|revision| {
            java_keys::Pending::read(
                directory,
                &mut snapshot,
                revision,
                credential_ids,
                !unstarted,
            )
        })
        .transpose()?;
    let key_ids = keys.as_ref().map_or_else(Vec::new, java_keys::Pending::ids);
    let connections = if let Some(revision) = plan.connections {
        let contents = snapshot
            .remove(CONNECTIONS)
            .filter(|bytes| java_credential_restore::digest(bytes) == revision.after)
            .ok_or_else(|| invalid("Invalid Java credential restore connections."))?;
        if unstarted {
            let policy = crate::clipboard_policy::ClipboardPolicy::load();
            crate::connection_store::import::check_java_connection_routes(
                &contents,
                credential_ids,
                &key_ids,
                policy.server_access(),
            )?;
        }
        // Once publication begins, replay settles the same saved records.
        // Launches still require the current server policy.
        require_connection_revision(directory, &revision, !unstarted)?;
        Some((revision, contents))
    } else {
        None
    };
    if !snapshot.is_empty() || toolbar_revision.is_some() {
        let toolbar_catalogue = toolbar_revision
            .map(|digest| {
                if !snapshot
                    .get(java_toolbar::FILE)
                    .is_some_and(|bytes| java_credential_restore::digest(bytes) == digest)
                {
                    return Err(invalid("The reviewed Java toolbar layout changed."));
                }
                let (_, contents) = connections.as_ref().ok_or_else(|| {
                    invalid("The Java toolbar restore is missing its connection catalogue.")
                })?;
                java_connection_candidate(contents)
            })
            .transpose()?;
        check_java_delta(&snapshot, toolbar_catalogue.as_ref())?;
    }
    data::validate_java(&snapshot)?;
    let _snippet_lock = snapshot
        .contains_key(snippets::FILE_NAME)
        .then(|| snippets::StoreLock::acquire_for_restore(root))
        .transpose()?;
    let _marker_lock = snapshot
        .contains_key(markers::FILE)
        .then(|| markers::lock_settings(directory))
        .transpose()?;
    let _ai_lock = (snapshot.contains_key(ai_backup::SETTINGS)
        || snapshot.contains_key(ai_backup::JAVA_STATISTICS))
    .then(|| ai_backup::lock_for_restore(directory))
    .transpose()?;
    let updates = prepare_java_updates(directory, &snapshot, allow_headers)?;
    if let Some(expected) = connections
        .as_ref()
        .and_then(|(revision, _)| revision.highlight_bindings)
        && expected != updates.highlight_bindings
    {
        return Err(highlight_revision_error());
    }
    let memory = memory
        .as_ref()
        .map(|files| {
            let candidate = connections.as_ref().ok_or_else(|| {
                invalid("Java AI Memory restore is missing its connection catalogue.")
            })?;
            java_memory::Pending::prepare(files, &candidate.1)
        })
        .transpose()?;
    let jobs = incoming_jobs
        .map(|incoming| {
            let candidate = connections.as_ref().ok_or_else(|| {
                invalid("Java Scheduler restore is missing its connection catalogue.")
            })?;
            let policy = unstarted.then(crate::clipboard_policy::ClipboardPolicy::load);
            java_jobs::Pending::prepare(
                root,
                directory,
                &snapshot,
                &updates,
                &candidate.1,
                incoming,
                policy.as_ref(),
            )
        })
        .transpose()?;
    if let Some(committing) = committing {
        require_java_web_credential_policy(credential_ids)?;
        // Flush the intent before changing any credential data or dependent catalogue.
        // A failed restart can only discard a plan that never reached this point.
        mark_java_committing(directory, committing, body)?;
    }
    // The profile lease excludes all desktop instances. The vault lock and
    // pre-rename checks additionally protect the individually published files.
    if let Some((revision, vault)) = plan.vault.as_ref().zip(vault.as_ref()) {
        Vault::apply_prepared_additions(
            crate::profile::vault_path_at(root),
            &revision.before,
            &revision.after,
            vault,
        )
        .map_err(io::Error::other)?;
    }
    if let Some(keys) = keys {
        keys.publish(directory)?;
    }
    if let Some((revision, contents)) = connections.as_ref()
        && !require_connection_revision(directory, revision, true)?
    {
        let write = |file: &mut File| file.write_all(contents);
        let check = || require_connection_revision(directory, revision, false).map(|_| ());
        if revision.before.is_none() {
            directory.publish_checked(CONNECTIONS, write, check)?;
        } else {
            directory.replace_with(CONNECTIONS, write, check)?;
        }
        directory.sync()?;
    }
    publish_java_updates(directory, updates, &snapshot)?;
    if let Some(memory) = memory {
        let (revision, _) = connections
            .as_ref()
            .expect("reviewed Java Memory has a connection revision");
        if !require_connection_revision(directory, revision, true)? {
            return Err(invalid(
                "The reviewed Java AI Memory catalogue was not published.",
            ));
        }
        let policy = crate::clipboard_policy::ClipboardPolicy::load();
        memory.publish(directory, &policy)?;
    }
    if let Some(jobs) = jobs {
        jobs.publish(directory)?;
    }
    Ok(())
}

fn require_java_web_credential_policy(ids: &[String]) -> io::Result<()> {
    if kortty_vault::WebProvider::ALL
        .into_iter()
        .any(|provider| ids.iter().any(|id| id == provider.id()))
    {
        crate::local_ai::web_search::require_policy().map_err(io::Error::other)?;
    }
    Ok(())
}

impl VaultRevision {
    fn validate(&self, sealed: &[u8]) -> io::Result<()> {
        let ids: BTreeSet<_> = self.ids.iter().collect();
        if ids.is_empty()
            || ids.len() != self.ids.len()
            || ids.len() > 512
            || ids.iter().any(|id| {
                id.len() != 32
                    || !id
                        .bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            })
        {
            return Err(invalid("Invalid Java credential restore vault IDs."));
        }
        if sealed.len() > data::file_limit(VAULT) {
            return Err(invalid(
                "The prepared Java credential vault exceeds its size limit.",
            ));
        }
        if java_credential_restore::digest(sealed) != self.after || self.before == self.after {
            return Err(invalid("Invalid prepared Java credential vault revision."));
        }
        Vault::validate_backup_envelope(sealed).map_err(io::Error::other)
    }

    fn require_current(
        &self,
        root: &Path,
        directory: &Directory,
        sealed: &[u8],
        allow_after: bool,
    ) -> io::Result<()> {
        self.validate(sealed)?;
        directory.subdirectory("vault", false)?;
        let state = Vault::verify_prepared_additions(
            crate::profile::vault_path_at(root),
            &self.before,
            &self.after,
            sealed,
        )
        .map_err(io::Error::other)?;
        if !allow_after && state != kortty_vault::PreparedState::Before {
            return Err(invalid(
                "The unstarted Java import already has a changed vault.",
            ));
        }
        Ok(())
    }
}

/// Returns whether the exact candidate is already installed during replay.
fn require_connection_revision(
    directory: &Directory,
    plan: &ConnectionRevision,
    allow_after: bool,
) -> io::Result<bool> {
    let current = read_connections(directory)?;
    let actual = current
        .as_deref()
        .map(|bytes| java_credential_restore::digest(bytes));
    if allow_after && actual == Some(plan.after) {
        return Ok(true);
    }
    if actual == plan.before {
        return Ok(false);
    }
    Err(io::Error::other(
        "Saved connections changed after the Java backup review.",
    ))
}

fn check_java_delta(snapshot: &Snapshot, toolbar_catalogue: Option<&Store>) -> io::Result<()> {
    if snapshot.is_empty() {
        return Err(invalid("Invalid pending Java backup data."));
    }
    for (path, bytes) in snapshot {
        if path == java_toolbar::FILE {
            java_toolbar::validate_bindings(bytes, toolbar_catalogue)
                .map_err(|error| path_error(path, error))?;
        } else if path == ai_backup::JAVA_STATISTICS {
            ai_backup::validate_java_statistics(bytes).map_err(|error| path_error(path, error))?;
        } else if data::ai::chat_folder(path).is_some() {
            data::ai::validate_java_chat(path, bytes).map_err(|error| path_error(path, error))?;
        } else if java_migration::memory::supported(path) {
            java_migration::memory::validate(path, bytes)
                .map_err(|error| path_error(path, error))?;
        } else if !java_migration::is_catalogue(path)
            && path != snippet_session::FILE_NAME
            && data::analysis::filename(path).is_none()
            && !path
                .strip_prefix("projects/")
                .is_some_and(crate::profile::projects::is_backup_name)
        {
            return Err(invalid("Invalid pending Java backup data."));
        }
    }
    Ok(())
}

fn mark_java_committing(directory: &Directory, mode: u8, body: &[u8]) -> io::Result<()> {
    directory.replace_with(
        PENDING,
        |file| {
            file.write_all(PENDING_MAGIC_WITH_MODE)?;
            file.write_all(&[mode])?;
            file.write_all(body)
        },
        || Ok(()),
    )?;
    directory.sync()
}

fn apply_java_delta(
    directory: &Directory,
    snapshot: &Snapshot,
    allow_headers: &impl Fn() -> bool,
    before_publish: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    let _ai_lock = (snapshot.contains_key(ai_backup::SETTINGS)
        || snapshot.contains_key(ai_backup::JAVA_STATISTICS))
    .then(|| ai_backup::lock_for_restore(directory))
    .transpose()?;
    let updates = prepare_java_updates(directory, snapshot, allow_headers)?;
    before_publish()?;
    publish_java_updates(directory, updates, snapshot)
}

#[derive(Default)]
struct JavaUpdates<'a> {
    catalogues: Vec<(&'a str, Zeroizing<Vec<u8>>)>,
    additions: Vec<(&'a str, &'a [u8])>,
    addition_parents: BTreeMap<&'a str, &'a str>,
    statistics: Option<&'a [u8]>,
    snippet_tabs: Option<Vec<u8>>,
    highlight_bindings: [u8; 32],
}

pub(super) fn java_highlight_bindings(
    root: &Path,
    snapshot: &Snapshot,
) -> io::Result<terminal_highlight::JavaBackupMerge> {
    let (_, directory) = open_root(root)?;
    prepare_java_highlights(&directory, snapshot)
}

pub(super) fn highlight_digest(ids: &BTreeMap<String, String>) -> io::Result<[u8; 32]> {
    terminal_highlight::java_bindings_digest(ids)
}

fn highlight_revision_error() -> io::Error {
    invalid("Terminal highlight selections changed after the Java restore review.")
}

fn prepare_java_highlights(
    directory: &Directory,
    snapshot: &Snapshot,
) -> io::Result<terminal_highlight::JavaBackupMerge> {
    let Some(incoming) = snapshot.get(terminal_highlight::FILE) else {
        return Ok(terminal_highlight::JavaBackupMerge::default());
    };
    let prepare = || {
        let local = missing(directory.open_file(terminal_highlight::FILE))?
            .map(terminal_highlight::read_bounded)
            .transpose()?;
        terminal_highlight::merge_java_backup(local, incoming)
    };
    prepare().map_err(|error| path_error(terminal_highlight::FILE, error))
}

fn prepare_java_updates<'a>(
    directory: &Directory,
    snapshot: &'a Snapshot,
    allow_headers: &impl Fn() -> bool,
) -> io::Result<JavaUpdates<'a>> {
    let highlights = prepare_java_highlights(directory, snapshot)?;
    let mut updates = JavaUpdates {
        highlight_bindings: highlight_digest(&highlights.set_ids)?,
        ..JavaUpdates::default()
    };
    let mut ai = data::ai::Restore::default();
    if let Some(bytes) = highlights.contents {
        updates
            .catalogues
            .push((terminal_highlight::FILE, Zeroizing::new(bytes)));
    }
    let mut agent_design_ids = BTreeMap::new();
    if let Some(incoming) = snapshot.get(data::WINDOW_SETTINGS) {
        let path = data::WINDOW_SETTINGS;
        let settings = (|| {
            let local = missing(directory.open_file(path))?
                .map(|file| read_bounded(file, data::file_limit(path)))
                .transpose()?;
            backup_data::merge_java_window_settings_with_ids(
                local.as_deref().map(Vec::as_slice),
                incoming,
                &highlights.set_ids,
            )
        })()
        .map_err(|error| path_error(path, error))?;
        agent_design_ids = settings.agent_design_ids;
        if let Some(bytes) = settings.contents {
            // Install design targets before connections that refer to them.
            updates.catalogues.push((path, Zeroizing::new(bytes)));
        }
    }
    for (path, incoming) in snapshot {
        if path == terminal_highlight::FILE
            || path == data::WINDOW_SETTINGS
            || path == snippet_session::FILE_NAME
            || data::analysis::filename(path).is_some()
        {
            continue;
        }
        if path == ai_backup::JAVA_STATISTICS {
            updates.statistics = Some(incoming);
            continue;
        }
        if java_migration::is_catalogue(path) {
            let local = with_target(directory, path, false, |parent, name| {
                if path == agent_history::BACKUP_PATH {
                    let Some(file) = missing(parent.open_private_file(name))? else {
                        return Ok(None);
                    };
                    crate::private_files::require_single_link(&file)?;
                    Ok(Some(file))
                } else if path == crate::connection_store::custom_os_badges::java_catalog::PATH {
                    missing(parent.open_private_file(name))
                } else {
                    missing(parent.open_file(name))
                }
            })?
            .flatten()
            .map(|file| read_bounded(file, data::file_limit(path)))
            .transpose()?;
            if let Some(bytes) = java_migration::merge_catalogue(
                path,
                local.as_deref().map(Vec::as_slice),
                incoming,
                &highlights.set_ids,
                &agent_design_ids,
                allow_headers,
            )
            .map_err(|error| path_error(path, error))?
            {
                updates.catalogues.push((path, Zeroizing::new(bytes)));
            }
            continue;
        }
        let exists = with_target(directory, path, false, Directory::has_entry)
            .map_err(|error| path_error(path, error))?
            .unwrap_or(false);
        let ai_addition =
            data::ai::chat_folder(path).is_some() || java_migration::memory::supported(path);
        if ai_addition {
            if !exists && !ai.may_install(directory, snapshot, path)? {
                continue;
            }
            if let Some((parent, _)) = path.rsplit_once('/') {
                updates.addition_parents.entry(parent).or_insert(path);
                if parent == "memory/history" {
                    updates
                        .addition_parents
                        .entry("memory")
                        .or_insert("memory/history");
                }
            }
        }
        if !exists {
            updates.additions.push((path, incoming));
        }
    }
    if allow_headers() {
        prepare_java_workflow_header_defaults(directory, snapshot, &mut updates)?;
    }
    updates.snippet_tabs = prepare_java_snippet_tabs(directory, snapshot, &updates)?;
    Ok(updates)
}

fn prepared_java_catalogue<'a>(
    directory: &Directory,
    updates: &'a JavaUpdates<'_>,
    path: &str,
) -> io::Result<Option<Cow<'a, Zeroizing<Vec<u8>>>>> {
    if let Some((_, bytes)) = updates.catalogues.iter().find(|(name, _)| *name == path) {
        return Ok(Some(Cow::Borrowed(bytes)));
    }
    missing(directory.open_file(path))?
        .map(|file| read_bounded(file, data::file_limit(path)).map(Cow::Owned))
        .transpose()
}

fn prepare_java_workflow_header_defaults(
    directory: &Directory,
    snapshot: &Snapshot,
    updates: &mut JavaUpdates<'_>,
) -> io::Result<()> {
    let (Some(settings), Some(incoming)) = (
        snapshot.get(data::WINDOW_SETTINGS),
        snapshot.get(snippets::FILE_NAME),
    ) else {
        return Ok(());
    };
    let references = workflow_headers::from_backup(settings)?;
    if references.is_empty() {
        return Ok(());
    }
    let Some(installed) = prepared_java_catalogue(directory, updates, snippets::FILE_NAME)? else {
        return Ok(());
    };
    let settings = prepared_java_catalogue(directory, updates, data::WINDOW_SETTINGS)?;
    let Some(merged) = workflow_headers::merge(
        &references,
        settings.as_deref().map(|bytes| bytes.as_slice()),
        incoming,
        installed.as_slice(),
    )?
    else {
        return Ok(());
    };
    let merged = Zeroizing::new(merged);
    if let Some((_, settings)) = updates
        .catalogues
        .iter_mut()
        .find(|(path, _)| *path == data::WINDOW_SETTINGS)
    {
        *settings = merged;
    } else {
        updates.catalogues.push((data::WINDOW_SETTINGS, merged));
    }
    Ok(())
}

fn prepare_java_snippet_tabs(
    directory: &Directory,
    snapshot: &Snapshot,
    updates: &JavaUpdates<'_>,
) -> io::Result<Option<Vec<u8>>> {
    let (Some(tabs), Some(incoming)) = (
        snapshot.get(snippet_session::FILE_NAME),
        snapshot.get(snippets::FILE_NAME),
    ) else {
        return Ok(None);
    };
    if directory.has_entry(snippet_session::FILE_NAME)? {
        return Ok(None);
    }
    let Some(installed) = prepared_java_catalogue(directory, updates, snippets::FILE_NAME)? else {
        return Ok(None);
    };
    let bindings = snippets::java_workspace_bindings(incoming, installed.as_slice())?;
    let tabs = snippet_session::decode(tabs)?;
    let active = tabs.active.and_then(|id| bindings.get(&id).copied());
    let mut ids: Vec<_> = tabs
        .ids
        .into_iter()
        .filter_map(|id| bindings.get(&id).copied())
        .collect();
    ids.truncate(snippet_session::MAX_RESTORED);
    if let Some(active) = active
        && !ids.contains(&active)
    {
        ids.pop();
        ids.push(active);
    }
    if ids.is_empty() {
        return Ok(None);
    }
    snippet_session::State { ids, active }.encode().map(Some)
}

fn publish_java_updates(
    directory: &Directory,
    updates: JavaUpdates<'_>,
    snapshot: &Snapshot,
) -> io::Result<()> {
    for (path, bytes) in updates.catalogues {
        if path == ai_backup::SETTINGS {
            ai_backup::publish_java_profiles(directory, &bytes)
        } else if path == agent_history::BACKUP_PATH {
            with_target(directory, path, true, |parent, name| {
                parent.replace_file(name, &bytes)?;
                parent.sync()
            })
            .map(|_| ())
        } else {
            directory.replace_file(path, &bytes)
        }
        .map_err(|error| path_error(path, error))?;
    }
    if let Some(bytes) = updates.snippet_tabs {
        merge::publish(directory, snippet_session::FILE_NAME, &bytes)?;
    }
    if let Some(statistics) = updates.statistics {
        ai_backup::publish_java_statistics(directory, statistics, || {
            data::ai::policy_allows(
                ai_backup::STATISTICS,
                &crate::clipboard_policy::ClipboardPolicy::load(),
            )
        })
        .map_err(|error| path_error(ai_backup::STATISTICS, error))?;
    }
    for (path, bytes) in updates.additions {
        merge::publish(directory, path, bytes)?;
    }
    for path in updates.addition_parents.into_values().rev() {
        merge::sync_parent(directory, path)?;
    }
    data::analysis::install(directory, snapshot, data::analysis::managed_limit)?;
    directory.sync()
}

fn apply_replace(
    root: &Path,
    directory: &Directory,
    id: &str,
    snapshot: &Snapshot,
    protect_pins: &impl Fn() -> bool,
    allow_headers: &impl Fn() -> bool,
) -> io::Result<()> {
    check_pins(directory, snapshot, protect_pins())?;

    let obsolete_backgrounds = data::installed_background_ids(directory)?.unwrap_or_default();
    let removals: BTreeSet<String> = data::STATIC_PATHS
        .iter()
        .filter(|path| **path != agent_history::BACKUP_PATH)
        .map(|path| (*path).to_owned())
        .chain(data::existing_project_paths(root)?)
        .chain(old_key_paths(root))
        .filter(|path| !snapshot.contains_key(path))
        .collect();
    let paths = snapshot
        .keys()
        .chain(removals.iter())
        .filter(|path| data::analysis::filename(path).is_none());
    for path in paths {
        with_target(directory, path, false, |parent, name| {
            missing(parent.open_file(name)).map(|_| ())
        })
        .map_err(|error| path_error(path, error))?;
    }
    preserve_job_history(
        directory,
        id,
        snapshot.get(JOBS).map(|data| data.as_slice()),
    )?;

    for path in removals {
        if path == PINS && protect_pins() {
            check_pins(directory, snapshot, true)?;
            continue;
        }
        with_target(directory, &path, false, |parent, name| {
            if missing(parent.remove_file(name))?.is_some() {
                parent.sync()?;
            }
            Ok(())
        })
        .map_err(|error| path_error(&path, error))?;
    }
    let mut ai = data::ai::Restore::default();
    for (path, data) in snapshot {
        if self::data::analysis::filename(path).is_some() {
            continue;
        }
        if path == PINS && protect_pins() {
            check_pins(directory, snapshot, true)?;
            continue;
        }
        if !ai.may_install(directory, snapshot, path)? {
            continue;
        }
        if self::data::ai::only_missing(path) {
            merge::publish(directory, path, data)?;
            continue;
        }
        let rebound = ai.rebind(directory, snapshot, path)?;
        let data = rebound.as_ref().unwrap_or(data);
        with_target(directory, path, true, |parent, name| {
            if path == snippets::FILE_NAME && !allow_headers() {
                snippets::check_restore_headers(Some(directory), data)?;
            }
            parent.replace_file(name, data)?;
            parent.sync()
        })
        .map_err(|error| path_error(path, error))?;
    }
    data::analysis::install(directory, snapshot, data::analysis::managed_limit)?;
    // Make the new settings durable before retiring any old image. Ordinary
    // Settings saves share the profile lease and never remove these copies.
    directory.sync()?;
    for id in obsolete_backgrounds {
        if !snapshot.contains_key(&id.relative_path())
            && let Err(error) = crate::terminal_view::background_image::retire(root, id)
        {
            eprintln!("kortty: could not retire a terminal background: {error}");
        }
    }
    Ok(())
}

pub(super) fn with_target<T>(
    directory: &Directory,
    path: &str,
    create: bool,
    operation: impl FnOnce(&Directory, &str) -> io::Result<T>,
) -> io::Result<Option<T>> {
    let Some((parents, name)) = path.rsplit_once('/') else {
        return operation(directory, path).map(Some);
    };
    let mut child = None;
    for parent in parents.split('/') {
        let current = child.as_ref().unwrap_or(directory);
        let result = if parent == "ssh-keys"
            || parent == agent_history::FOLDER
            || parent == crate::terminal_view::background_image::DIRECTORY
            || cfg!(unix)
            || data::ai::requires_private_parent(path)
        {
            current.private_child(parent, create)
        } else {
            // Existing Windows memory and profile directories may inherit ACLs.
            // Their restored files still use the private file creation path.
            current.subdirectory(parent, create)
        };
        child = if create {
            Some(result?)
        } else {
            missing(result)?
        };
        if child.is_none() {
            return Ok(None);
        }
    }
    operation(child.as_ref().expect("target has a parent"), name).map(Some)
}

fn old_key_paths(root: &Path) -> Vec<String> {
    let Ok(catalog) = Catalog::open(root.to_owned()) else {
        // A corrupt old catalog is replaceable. Unknown files are left alone.
        return Vec::new();
    };
    catalog
        .records()
        .iter()
        .filter_map(|key| match &key.source {
            KeySource::Managed(name) => {
                Some([format!("ssh-keys/{name}"), format!("ssh-keys/{name}.pub")])
            }
            KeySource::External(_) => None,
        })
        .flatten()
        .collect()
}

fn check_pins(directory: &Directory, snapshot: &Snapshot, protected: bool) -> io::Result<()> {
    if !protected {
        return Ok(());
    }
    let current = with_target(directory, PINS, false, |parent, name| {
        missing(parent.open_file(name))?
            .map(|file| read_bounded(file, archive::MAX_PAYLOAD_BYTES))
            .transpose()
    })?
    .flatten();
    if current.as_deref() != snapshot.get(PINS).map(|bytes| &**bytes) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Managed policy blocks replacing trusted SSH host keys from this backup.",
        ));
    }
    Ok(())
}

fn check_script_headers(
    directory: &Directory,
    snapshot: &Snapshot,
    mode: RestoreMode,
    allow_headers: impl FnOnce() -> bool,
) -> io::Result<()> {
    if let Some(incoming) = snapshot.get(snippets::FILE_NAME)
        && mode != RestoreMode::JavaAdditive
        && !(mode == RestoreMode::KeepExisting && directory.has_entry(snippets::FILE_NAME)?)
        && !allow_headers()
    {
        snippets::check_restore_headers(
            (mode == RestoreMode::Replace).then_some(directory),
            incoming,
        )?;
    }
    Ok(())
}

fn preserve_job_history(
    directory: &Directory,
    transaction: &str,
    desired_jobs: Option<&[u8]>,
) -> io::Result<()> {
    let jobs = missing(directory.open_file(JOBS))?
        .map(|file| read_bounded(file, kortty_jobs::MAX_STORE_BYTES as usize))
        .transpose()?;
    let recordings = missing(directory.subdirectory(RECORDINGS, false))?.is_some();
    if !recordings
        && jobs
            .as_ref()
            .is_none_or(|bytes| Some(bytes.as_slice()) == desired_jobs)
    {
        return Ok(());
    }
    let history = directory.private_child(JOB_HISTORY, true)?;
    let previous = history.private_child(transaction, true)?;
    if let Some(jobs) = jobs
        && missing(previous.open_private_file(JOBS))?.is_none()
    {
        previous.publish_copy(JOBS, &jobs)?;
        previous.sync()?;
    }
    if recordings {
        directory.move_subdirectory(RECORDINGS, &previous)?;
        previous.sync()?;
        directory.sync()?;
    }
    Ok(())
}

fn read_bounded(file: File, limit: usize) -> io::Result<Zeroizing<Vec<u8>>> {
    let len = file.metadata()?.len();
    if len > limit as u64 {
        return Err(invalid("Profile restore file exceeds its size limit."));
    }
    let mut data = Zeroizing::new(Vec::new());
    file.take(limit as u64 + 1).read_to_end(&mut data)?;
    if data.len() as u64 != len {
        return Err(invalid("Profile restore file changed while reading."));
    }
    Ok(data)
}

fn missing<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        result => result.map(Some),
    }
}

fn lock_error(error: TryLockError) -> io::Error {
    match error {
        TryLockError::WouldBlock => io::Error::new(
            io::ErrorKind::WouldBlock,
            "Close the other kortty instances before applying the pending backup, then start kortty again.",
        ),
        TryLockError::Error(error) => error,
    }
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn path_error(path: &str, error: io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("Could not restore {path} ({error})."))
}
