use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;
pub(crate) use view::icons::Icon as ConnectionIcon;

use iced::keyboard::Modifiers;
use iced::{Point, Task};

use crate::connection_store::custom_os_badges::Catalog;
use crate::connection_store::teamwork;
use crate::connection_store::{
    Connection, JavaGroupColor, JavaGroupIsolation, LocalProfile, Search, SerialProfile, Store,
    TabColor,
};
use crate::serial_dialog;
use crate::session_security::{IsolationChoice, IsolationLevel};
use crate::terminal_effects::Effect;

mod color;
pub(crate) mod color_picker;
pub(crate) mod custom_color;
mod folder_moves;
mod form;
mod inline_credentials;
mod journal_settings;
mod local;
mod navigation;
pub(crate) use navigation::PromptAction;
pub(crate) mod network_map;
mod os_badge;
pub(crate) mod overview;
mod selection;
mod temporary_ssh_key;
mod terminal_overrides;
pub(crate) mod tunnels;
pub(crate) use terminal_overrides::{ai_profile_choices, theme_choices};
#[cfg(test)]
mod tests;
mod tree_context;
mod view;
use color::ColorDraft;
use form::Draft;
pub use form::Edit;
#[cfg(test)]
pub(crate) use form::Page;
pub(crate) use form::pick_private_key;
pub(crate) use journal_settings::Policy as JournalEditorPolicy;
use selection::{RowKey, Selection};
pub use temporary_ssh_key::CredentialSaveReply;
pub(crate) use view::{HighlightChoices, ViewChoices};

const TEAMWORK_USERNAME_DRAFT_BYTES: usize = 259;

#[derive(Clone, Debug)]
pub enum Message {
    PromptAction(navigation::PromptToken, PromptAction),
    FocusPrompt(navigation::PromptToken),
    FocusSearch,
    FocusTree,
    FocusNext(bool),
    NavigateSelection(RowKey, Modifiers, bool),
    FocusAccessibleRow(RowKey, bool),
    Search(String),
    Scope(Scope),
    MapView(bool),
    MapJumpRoutes(bool),
    MapTunnels(bool),
    MapZoom(f32),
    MapFit,
    MapSelect(RowKey),
    MapMove(u64, Option<String>),
    TreeMove(folder_moves::Profile, String),
    UndoFolderMove,
    ExportMapPdf,
    Select(u64),
    SelectShared(teamwork::Identity),
    TeamworkAuthEdit(teamwork::DefaultAuth),
    SaveTeamworkAuth,
    ResetTeamworkAuth,
    SelectGroup(String),
    SelectSharedGroup(String),
    OpenTreeContext(RowKey, Point),
    TreeContext(tree_context::Message),
    ToggleGroup(String),
    ToggleSharedGroup(String),
    NewGroup,
    RenameGroup,
    DeleteGroup,
    EditGroupColor,
    EditGroupIsolation,
    GroupIsolation(IsolationChoice),
    GroupColorEnabled(bool),
    GroupColorInput(String),
    PickJavaGroupColor(JavaGroupColor),
    PickJavaGroupIsolation(JavaGroupIsolation),
    GroupName(String),
    CommitGroup,
    CancelGroup,
    DraftGroup(Option<String>),
    ToggleFavorite,
    ReviewJavaFavorite(u64, bool),
    ToggleOsBadgePicker(u64),
    SetOsBadge(u64, Option<String>),
    ManageOsBadges,
    QuickName(String),
    QuickTag(String),
    SaveQuick,
    CancelQuick,
    New,
    NewSerial,
    NewLocal,
    SelectLocal(u64),
    Local(local::Edit),
    SelectSerial(u64),
    SelectTelnet(u64),
    SerialName(String),
    SerialTag(String),
    SerialJournal(journal_settings::Edit),
    SerialPasteLineDelay(String),
    SerialStrictTerminalMode(Option<bool>),
    SerialHighlightSet(String),
    SerialEffect(Option<crate::terminal_effects::Effect>),
    SerialEffectSpeed(String),
    ToggleSerialPin,
    Serial(serial_dialog::Message),
    EditSelected,
    Duplicate,
    Edit(Edit),
    Protocol(crate::connection_store::protocol::Kind),
    FocusEditor(bool),
    FocusEditorInitial,
    NavigateOsBadge(String),
    SelectTunnel(usize),
    OpenTunnelEditor(tunnels::Request),
    BrowseTerminalLogFolder,
    TerminalLogFolderPicked(Arc<()>, Option<PathBuf>),
    BrowsePrivateKey(bool),
    PrivateKeyPicked(Arc<()>, bool, Option<PathBuf>),
    PasteTemporaryKey,
    TemporaryKeyPasted(u64, bool, crate::ssh_dialog::Password),
    Save,
    CancelEdit,
    Delete,
    ConfirmDelete(bool),
    ConfirmTeamworkHide(bool),
    RefreshTeamwork,
    RestoreTeamwork,
    Reload,
    ImportConnections,
    ExportConnections,
    ExportOverview,
    Completed(Result<Box<Persisted>, String>),
    CredentialSaveCompleted(CredentialSaveReply),
    Connect(bool),
    ConnectInNewWindow,
    OpenVault,
    Close,
    KeepEditing,
    DiscardAndClose,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Scope {
    #[default]
    All,
    Favorites,
    Recent,
    Open,
    Teamwork,
    Group(String),
    Tag(String),
}

#[derive(Clone, Default, PartialEq, Eq)]
pub(crate) struct OpenCounts {
    pub(crate) saved: BTreeMap<u64, usize>,
    pub(crate) teamwork: BTreeMap<teamwork::Identity, usize>,
}

impl Message {
    pub(crate) fn opens_custom_color(&self) -> bool {
        matches!(
            self,
            Self::Edit(Edit::ColorPicker(color_picker::Edit::Custom))
        )
    }

    pub(crate) fn opens_connection_memory(&self) -> bool {
        matches!(
            self,
            Self::Edit(Edit::Terminal(terminal_overrides::Edit::OpenMemory))
        )
    }

    pub(crate) fn java_ai_adoption(
        &self,
    ) -> Option<(
        &crate::ai_manager::ProfileRef,
        &crate::ai_manager::JavaProfileSource,
    )> {
        match self {
            Self::Edit(Edit::Terminal(terminal_overrides::Edit::AdoptJavaAiProfile(
                reference,
                source,
            )))
            | Self::Local(local::Edit::Terminal(terminal_overrides::Edit::AdoptJavaAiProfile(
                reference,
                source,
            ))) => Some((reference, source)),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Persisted {
    store: Store,
    selection: SelectionChange,
    scope: Option<Scope>,
    status: &'static str,
    folder_rename: Option<FolderRename>,
}

#[derive(Clone, Copy, Debug)]
enum SelectionChange {
    Preserve,
    Replace(Option<u64>),
}

#[derive(Clone, Debug)]
pub(crate) struct FolderRename {
    pub(crate) old: String,
    pub(crate) new: String,
}

impl Persisted {
    pub(crate) fn store(&self) -> &Store {
        &self.store
    }

    pub(crate) fn folder_rename(&self) -> Option<&FolderRename> {
        self.folder_rename.as_ref()
    }

    pub(crate) fn saved(store: Store, id: u64) -> Self {
        Self {
            store,
            selection: SelectionChange::Replace(Some(id)),
            scope: None,
            status: "Connection saved.",
            folder_rename: None,
        }
    }

    fn preserving_selection(store: Store, status: &'static str) -> Self {
        Self {
            store,
            selection: SelectionChange::Preserve,
            scope: None,
            status,
            folder_rename: None,
        }
    }
}

#[derive(Clone)]
enum FolderDialog {
    Create {
        parent: Option<String>,
        name: String,
    },
    Rename {
        path: String,
        name: String,
    },
    Delete {
        path: String,
        count: usize,
    },
    Color {
        path: String,
        original: Option<TabColor>,
        draft: ColorDraft,
        imported: Option<JavaGroupColor>,
    },
    Isolation {
        path: String,
        original: Option<IsolationLevel>,
        draft: IsolationChoice,
        imported: Option<JavaGroupIsolation>,
    },
}

struct QuickEdit {
    name: String,
    tag: String,
}

struct TeamworkAuthDraft {
    saved: teamwork::DefaultAuth,
    draft: teamwork::DefaultAuth,
    conflict: bool,
}

pub(crate) struct JavaTeamworkAuth {
    pub(crate) credential: Option<String>,
    pub(crate) key: Option<String>,
    pub(crate) username: Option<String>,
    pub(crate) temporary_key: Option<bool>,
}

impl TeamworkAuthDraft {
    fn new(saved: teamwork::DefaultAuth) -> Self {
        Self {
            draft: saved.clone(),
            saved,
            conflict: false,
        }
    }

    fn dirty(&self) -> bool {
        self.draft != self.saved
    }

    fn refresh(&mut self, saved: teamwork::DefaultAuth) {
        if self.saved == saved {
            return;
        }
        if !self.dirty() || self.draft == saved {
            *self = Self::new(saved);
        } else {
            self.saved = saved;
            self.conflict = true;
        }
    }

    fn change(&self) -> Option<(teamwork::DefaultAuth, teamwork::DefaultAuth)> {
        (self.dirty() && !self.conflict && self.draft.validate().is_ok())
            .then(|| (self.saved.clone(), self.draft.clone()))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CredentialChoice {
    pub id: String,
    pub label: String,
    pub username: String,
}

impl fmt::Display for CredentialChoice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.label)
    }
}

impl CredentialChoice {
    fn options(
        credentials: &[Self],
        current: &str,
        allow_empty: bool,
    ) -> (Vec<Self>, Option<Self>) {
        let mut choices = credentials.to_vec();
        if allow_empty {
            choices.insert(
                0,
                Self {
                    id: String::new(),
                    label: "No stored passphrase".into(),
                    username: String::new(),
                },
            );
        }
        if !current.is_empty() && choices.iter().all(|credential| credential.id != current) {
            choices.push(Self {
                id: current.to_owned(),
                label: "Existing vault reference (locked or missing)".into(),
                username: String::new(),
            });
        }
        let selected = choices
            .iter()
            .find(|credential| credential.id == current)
            .cloned();
        (choices, selected)
    }
}

pub struct ConnectionWindow {
    store: Store,
    server_access: crate::clipboard_policy::ServerAccess,
    teamwork: teamwork::Catalog,
    teamwork_available: bool,
    teamwork_auth: Option<TeamworkAuthDraft>,
    java_teamwork_auth: Option<JavaTeamworkAuth>,
    teamwork_auth_saving: bool,
    custom_badges: Arc<Catalog>,
    path: PathBuf,
    selection: Selection,
    navigation: navigation::Navigation,
    modifiers: Modifiers,
    tree_context: tree_context::TreeContext,
    badge_picker: Option<u64>,
    scope: Scope,
    network_map: network_map::State,
    folder_moves: folder_moves::History,
    collapsed: BTreeSet<String>,
    shared_collapsed: BTreeSet<String>,
    open_counts: Option<OpenCounts>,
    draft: Option<Draft>,
    serial_draft: Option<serial::Draft>,
    local_draft: Option<local::Draft>,
    draft_store: Option<Store>,
    draft_expected: Option<crate::connection_store::protocol::Profile>,
    draft_group: Option<String>,
    draft_conflict: bool,
    quick: Option<QuickEdit>,
    folder: Option<FolderDialog>,
    query: String,
    notice: Option<String>,
    teamwork_notice: Option<String>,
    confirming_delete: Vec<u64>,
    confirming_teamwork_hide: Vec<teamwork::HiddenEntry>,
    confirming_close: bool,
    busy: bool,
}

mod serial;

pub(crate) struct OverviewSources<'a> {
    pub(crate) store: &'a Store,
    pub(crate) custom_badges: &'a Catalog,
    pub(crate) shared: Vec<&'a teamwork::Entry>,
    pub(crate) selected: Vec<overview::OverviewId>,
    pub(crate) shown: Vec<overview::OverviewId>,
    pub(crate) all: Vec<overview::OverviewId>,
}

impl ConnectionWindow {
    pub(crate) fn begin_custom_color(&mut self) -> Option<custom_color::Editor> {
        if self.busy || self.confirming_close {
            return None;
        }
        self.draft.as_mut()?.begin_custom_color()
    }

    pub(crate) fn finish_custom_color(
        &mut self,
        editor: &custom_color::Editor,
        apply: bool,
        remember: bool,
    ) -> Task<Message> {
        if self.busy || self.confirming_close {
            return Task::none();
        }
        self.draft.as_mut().map_or_else(Task::none, |draft| {
            draft.finish_custom_color(editor, apply, remember)
        })
    }

    pub(crate) fn begin_tunnel_editor(&self, request: tunnels::Request) -> Option<tunnels::Editor> {
        if self.busy || self.confirming_close {
            return None;
        }
        self.draft.as_ref()?.begin_tunnel_editor(request)
    }

    pub(crate) fn commit_tunnel_editor(&mut self, editor: &tunnels::Editor) {
        if !self.busy
            && !self.confirming_close
            && let Some(draft) = &mut self.draft
        {
            draft.commit_tunnel_editor(editor);
        }
    }

    pub(crate) fn focus_tunnel_opener(
        &self,
        editor: &tunnels::Editor,
        request: tunnels::Request,
    ) -> Task<Message> {
        if self.busy || self.confirming_close {
            return Task::none();
        }
        self.draft.as_ref().map_or_else(Task::none, |draft| {
            draft.focus_tunnel_opener(editor, request)
        })
    }

    pub(crate) fn start_terminal_log_folder_picker(&mut self) -> Option<(Arc<()>, PathBuf)> {
        if self.busy || self.confirming_close {
            return None;
        }
        self.draft
            .as_mut()?
            .start_terminal_log_folder_picker(self.path.parent()?)
    }

    pub(crate) fn start_private_key_picker(&mut self, jump: bool) -> Option<(Arc<()>, PathBuf)> {
        if self.busy || self.confirming_close {
            return None;
        }
        self.draft.as_mut()?.start_private_key_picker(jump)
    }

    pub(crate) fn saved_editor_identity(&self) -> Option<(u64, String)> {
        let id = self.draft.as_ref()?.id();
        self.store
            .get(id)
            .map(|profile| (id, profile.name.clone()))
            .or_else(|| {
                self.store
                    .telnet(id)
                    .map(|profile| (id, profile.display_name()))
            })
            .or_else(|| {
                self.store
                    .local(id)
                    .map(|profile| (id, profile.display_name()))
            })
            .or_else(|| {
                self.store
                    .serial(id)
                    .map(|profile| (id, profile.display_name()))
            })
    }

    pub fn open(path: PathBuf) -> Result<Self, String> {
        let store = Store::open(path.clone()).map_err(|error| error.to_string())?;
        let profile_root = path
            .parent()
            .ok_or_else(|| "The connection store has no profile directory.".to_owned())?;
        let (custom_badges, notice) = match Catalog::load(profile_root) {
            Ok(catalog) => (catalog, None),
            Err(error) => (
                Catalog::empty(profile_root),
                Some(format!("Could not load custom OS symbols ({error}).")),
            ),
        };
        let mut selection = Selection::default();
        selection.replace(
            store
                .connections()
                .first()
                .map(|entry| RowKey::Connection(entry.id))
                .or_else(|| {
                    store
                        .serial_profiles()
                        .first()
                        .map(|entry| RowKey::Serial(entry.id))
                })
                .or_else(|| {
                    store
                        .telnet_profiles()
                        .first()
                        .map(|profile| RowKey::Telnet(profile.id))
                })
                .or_else(|| {
                    store
                        .local_profiles()
                        .first()
                        .map(|entry| RowKey::Local(entry.id))
                }),
        );
        Ok(Self {
            selection,
            navigation: navigation::Navigation::default(),
            modifiers: Modifiers::empty(),
            tree_context: tree_context::TreeContext::default(),
            badge_picker: None,
            scope: Scope::All,
            network_map: network_map::State::default(),
            folder_moves: folder_moves::History::default(),
            collapsed: BTreeSet::new(),
            shared_collapsed: BTreeSet::new(),
            open_counts: None,
            store,
            server_access: Default::default(),
            teamwork: teamwork::Catalog::default(),
            teamwork_available: false,
            teamwork_auth: None,
            java_teamwork_auth: None,
            teamwork_auth_saving: false,
            custom_badges: Arc::new(custom_badges),
            path,
            draft: None,
            serial_draft: None,
            local_draft: None,
            draft_store: None,
            draft_expected: None,
            draft_group: None,
            draft_conflict: false,
            quick: None,
            folder: None,
            query: String::new(),
            notice,
            teamwork_notice: None,
            confirming_delete: Vec::new(),
            confirming_teamwork_hide: Vec::new(),
            confirming_close: false,
            busy: false,
        })
    }

    pub(crate) fn custom_badges(&self) -> Arc<Catalog> {
        Arc::clone(&self.custom_badges)
    }

    pub(crate) fn replace_custom_badges(&mut self, catalog: Arc<Catalog>) {
        if let Some(draft) = &mut self.draft {
            draft.close_badge_picker();
        }
        self.custom_badges = catalog;
    }

    pub(crate) fn set_notice(&mut self, text: String) {
        self.notice = Some(text);
    }

    fn valid_os_badge(&self, reference: Option<&str>) -> bool {
        reference.is_none_or(|id| os_badge::Badge::resolve(Some(id), &self.custom_badges).is_some())
    }

    fn connection_badge(&self, id: u64) -> Option<os_badge::Badge<'_>> {
        os_badge::Badge::resolve(self.store.os_badge_id(id), &self.custom_badges)
    }

    pub(crate) fn set_server_access(&mut self, access: crate::clipboard_policy::ServerAccess) {
        self.server_access = access;
    }

    pub(crate) fn set_teamwork(&mut self, catalog: teamwork::Catalog, notice: Option<String>) {
        let changed = !self.teamwork.same_entries(&catalog);
        self.teamwork = catalog;
        self.teamwork_notice = notice;
        if changed {
            if self
                .confirming_teamwork_hide
                .iter()
                .any(|entry| self.teamwork.get(entry.identity()).is_none())
            {
                self.cancel_changed_teamwork_hide();
            }
            self.reconcile_selection();
        }
    }

    pub(crate) fn set_teamwork_available(&mut self, available: bool) {
        self.teamwork_available = available;
    }

    pub(crate) fn can_restore_teamwork(&self) -> bool {
        self.teamwork_available && self.can_browse()
    }

    pub(crate) fn set_teamwork_auth(&mut self, value: Option<teamwork::DefaultAuth>) {
        match (&mut self.teamwork_auth, value) {
            (Some(draft), Some(saved)) => draft.refresh(saved),
            (_, value) => self.teamwork_auth = value.map(TeamworkAuthDraft::new),
        }
    }

    pub(crate) fn set_java_teamwork_auth(&mut self, proposal: JavaTeamworkAuth) {
        if proposal.credential.is_some()
            || proposal.key.is_some()
            || proposal.username.is_some()
            || proposal.temporary_key.is_some()
        {
            self.java_teamwork_auth = Some(proposal);
        }
    }

    pub(crate) fn teamwork_auth_change(
        &self,
    ) -> Option<(teamwork::DefaultAuth, teamwork::DefaultAuth)> {
        if !self.can_edit_teamwork_auth() {
            return None;
        }
        self.teamwork_auth.as_ref()?.change()
    }

    pub(crate) fn set_teamwork_auth_saving(&mut self, saving: bool) {
        self.teamwork_auth_saving = saving;
    }

    fn can_edit_teamwork_auth(&self) -> bool {
        !self.teamwork_auth_saving && self.scope == Scope::Teamwork && self.can_browse()
    }

    pub(crate) fn selected_shared(&self) -> Option<&teamwork::Entry> {
        self.can_browse()
            .then(|| self.selection.single_shared())
            .flatten()
            .and_then(|identity| self.shared_entry(identity))
    }

    fn shared_entry(&self, identity: &teamwork::Identity) -> Option<&teamwork::Entry> {
        self.teamwork
            .get(identity)
            .filter(|_| !self.store.is_teamwork_hidden(identity))
    }

    fn shared_entries(&self) -> impl Iterator<Item = &teamwork::Entry> {
        self.teamwork
            .entries()
            .filter(|entry| !self.store.is_teamwork_hidden(entry.identity()))
    }

    fn selected_shared_entries(&self) -> impl Iterator<Item = &teamwork::Entry> {
        self.selection
            .shared()
            .filter_map(|identity| self.shared_entry(identity))
    }

    fn favorite_count(&self) -> usize {
        self.store
            .profile_ids()
            .filter(|id| self.store.is_favorite(*id))
            .count()
            + self
                .shared_entries()
                .filter(|entry| self.store.is_teamwork_favorite(entry.identity()))
                .count()
    }

    fn visible_shared(&self) -> Vec<&teamwork::Entry> {
        let search = Search::new(&self.query);
        let mut entries: Vec<_> = self
            .shared_entries()
            .filter(|entry| {
                let in_scope = match &self.scope {
                    Scope::All | Scope::Teamwork => true,
                    Scope::Favorites => self.store.is_teamwork_favorite(entry.identity()),
                    Scope::Open => self.shared_open_count(entry.identity()) > 0,
                    Scope::Tag(tag) => entry.connection.tag.to_lowercase() == *tag,
                    _ => false,
                };
                in_scope && search.manager(&entry.connection)
            })
            .collect();
        entries.sort_by_cached_key(|entry| {
            (
                entry.group.to_lowercase(),
                &entry.group,
                entry.connection.name.to_lowercase(),
            )
        });
        entries
    }

    pub fn selected(&self) -> Option<&Connection> {
        if !self.can_browse() {
            return None;
        }
        self.single_connection()
    }

    fn single_connection(&self) -> Option<&Connection> {
        self.selection
            .single_connection()
            .and_then(|id| self.store.get(id))
    }

    pub(crate) fn connect_selection(&self) -> Option<&Connection> {
        if !self.can_browse() || self.selection.has_native_non_ssh() {
            return None;
        }
        if let Some(connection) = self.single_connection() {
            return Some(connection);
        }
        let id = self.selected_connection_ids().into_iter().next()?;
        self.store.get(id)
    }

    pub(crate) fn selected_serial(&self) -> Option<&SerialProfile> {
        if !self.can_browse() {
            return None;
        }
        self.single_serial()
    }

    fn single_serial(&self) -> Option<&SerialProfile> {
        self.store.serial(self.selection.single_serial()?)
    }

    pub(crate) fn selected_telnet(&self) -> Option<&crate::connection_store::TelnetProfile> {
        self.can_browse().then(|| self.single_telnet()).flatten()
    }

    fn single_telnet(&self) -> Option<&crate::connection_store::TelnetProfile> {
        self.store.telnet(self.selection.single_telnet()?)
    }

    fn visible_telnet(&self) -> Vec<&crate::connection_store::TelnetProfile> {
        let mut profiles: Vec<_> = self
            .store
            .search_telnet(&self.query)
            .filter(|profile| match &self.scope {
                Scope::All => true,
                Scope::Open => self.open_count(profile.id) > 0,
                Scope::Favorites => self.store.is_favorite(profile.id),
                Scope::Group(path) => self.store.is_in_group(profile.id, path),
                Scope::Tag(tag) => self
                    .profile_tag(profile.id)
                    .is_some_and(|value| value.to_lowercase() == *tag),
                _ => false,
            })
            .collect();
        profiles.sort_by_cached_key(|profile| profile.display_name().to_lowercase());
        profiles
    }

    pub(crate) fn selected_local(&self) -> Option<&LocalProfile> {
        if !self.can_browse() {
            return None;
        }
        self.single_local()
    }

    fn single_local(&self) -> Option<&LocalProfile> {
        self.store.local(self.selection.single_local()?)
    }

    fn selected_connection_ids(&self) -> Vec<u64> {
        if !self.can_browse() {
            return Vec::new();
        }
        if let Some(id) = self.selection.single_connection() {
            return vec![id];
        }
        if self.selection.connections().next().is_none() {
            return Vec::new();
        }
        self.visible_rows(self.visible_entries())
            .into_iter()
            .filter_map(|row| match row {
                selection::VisualRow::Connection(entry, _)
                    if self.selection.contains(&RowKey::Connection(entry.id)) =>
                {
                    Some(entry.id)
                }
                _ => None,
            })
            .collect()
    }

    fn selected_profile_ids(&self) -> Vec<u64> {
        if !self.can_browse() {
            return Vec::new();
        }
        self.visible_rows(self.visible_entries())
            .into_iter()
            .filter(|row| self.selection.contains(&row.key()))
            .filter_map(|row| match row {
                selection::VisualRow::Connection(entry, _) => Some(entry.id),
                selection::VisualRow::Serial(entry, _) => Some(entry.id),
                selection::VisualRow::Telnet(entry, _) => Some(entry.id),
                selection::VisualRow::Local(entry, _) => Some(entry.id),
                _ => None,
            })
            .collect()
    }

    fn profile_tag(&self, id: u64) -> Option<&str> {
        self.store.profile_tag(id)
    }

    fn library_tags(&self) -> impl Iterator<Item = &str> {
        self.store
            .profile_ids()
            .filter_map(|id| self.store.profile_tag(id))
            .chain(
                self.shared_entries()
                    .map(|entry| entry.connection.tag.as_str()),
            )
            .filter(|tag| !tag.is_empty())
    }

    pub(crate) fn set_modifiers(&mut self, modifiers: Modifiers) {
        self.modifiers = modifiers;
    }

    pub(crate) fn dismiss_tree_context(&mut self) {
        self.tree_context.dismiss();
    }

    fn select_context_group(&mut self, path: &str) -> bool {
        let row = RowKey::Group(path.to_owned());
        if !self.can_browse() || !self.selection.contains(&row) {
            return false;
        }
        self.selection.replace(Some(row));
        true
    }

    pub(crate) fn overview_sources(&self) -> Option<OverviewSources<'_>> {
        use overview::OverviewId;
        if !self.can_export_overview() {
            return None;
        }
        let shared: Vec<_> = self.shared_entries().collect();
        let mut selected: Vec<_> = self
            .selected_export_ids()
            .into_iter()
            .map(OverviewId::Saved)
            .collect();
        if let Some(path) = self.selection.single_shared_group() {
            selected.extend(
                shared
                    .iter()
                    .filter(|entry| {
                        let group = entry.group.to_lowercase();
                        path.is_empty()
                            || group == path
                            || group
                                .strip_prefix(path)
                                .is_some_and(|suffix| suffix.starts_with('/'))
                    })
                    .map(|entry| OverviewId::Shared(entry.identity.clone())),
            );
        } else {
            selected.extend(
                self.visible_shared()
                    .into_iter()
                    .filter(|entry| {
                        self.selection
                            .contains(&RowKey::Shared(entry.identity.clone()))
                    })
                    .map(|entry| OverviewId::Shared(entry.identity.clone())),
            );
        }
        let shown = self
            .visible_entries()
            .into_iter()
            .filter_map(|row| match row {
                selection::VisualRow::Connection(entry, _) => Some(OverviewId::Saved(entry.id)),
                selection::VisualRow::Serial(entry, _) => Some(OverviewId::Saved(entry.id)),
                selection::VisualRow::Telnet(entry, _) => Some(OverviewId::Saved(entry.id)),
                selection::VisualRow::Local(entry, _) => Some(OverviewId::Saved(entry.id)),
                selection::VisualRow::Shared(entry, _) => {
                    Some(OverviewId::Shared(entry.identity.clone()))
                }
                _ => None,
            })
            .collect();
        let all = self
            .store
            .profile_ids()
            .map(OverviewId::Saved)
            .chain(
                shared
                    .iter()
                    .map(|entry| OverviewId::Shared(entry.identity.clone())),
            )
            .collect();
        Some(OverviewSources {
            store: &self.store,
            custom_badges: &self.custom_badges,
            shared,
            selected,
            shown,
            all,
        })
    }

    fn can_export_overview(&self) -> bool {
        self.can_browse()
            && (self.store.profile_ids().next().is_some() || self.shared_entries().next().is_some())
    }

    pub(crate) fn can_import_connections(&self) -> bool {
        self.can_browse()
    }

    pub(crate) fn export_connections_sources(&self) -> Option<(&Store, Vec<u64>)> {
        if !self.can_browse() {
            return None;
        }
        let ids = self.selected_export_ids();
        (!ids.is_empty()).then_some((&self.store, ids))
    }

    fn can_export_connections(&self) -> bool {
        self.can_browse() && !self.selected_export_ids().is_empty()
    }

    fn selected_export_ids(&self) -> Vec<u64> {
        if let Some(id) = self
            .selection
            .single_local()
            .or(self.selection.single_telnet())
        {
            return vec![id];
        }
        let selected = self.selected_profile_ids();
        if !selected.is_empty() {
            return selected;
        }
        self.selection
            .single_group()
            .map(|path| {
                self.store
                    .profile_ids()
                    .filter(|id| self.store.is_in_group(*id, path))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn folder_profile_count(&self, path: &str) -> usize {
        self.store
            .profile_ids()
            .filter(|id| self.store.is_in_group(*id, path))
            .count()
    }

    fn visible_connections(&self) -> Vec<&Connection> {
        let search = Search::new(&self.query);
        let mut rows = self
            .store
            .connections()
            .iter()
            .filter(|entry| self.scope_accepts(entry) && search.manager(entry))
            .collect::<Vec<_>>();
        rows.sort_by_cached_key(|entry| entry.name.to_lowercase());
        rows
    }

    pub(crate) fn editing_terminal_effect(&self) -> Option<Effect> {
        self.draft.as_ref()?.terminal_effect()
    }

    pub fn request_close(&mut self) -> bool {
        self.dismiss_tree_context();
        if self.busy() {
            self.notice = Some("A profile update is in progress.".into());
            return false;
        }
        self.confirming_close = self.tree_context.has_unsaved_prompt()
            || self
                .teamwork_auth
                .as_ref()
                .is_some_and(TeamworkAuthDraft::dirty)
            || self.draft.as_ref().is_some_and(|draft| draft.changed)
            || self
                .serial_draft
                .as_ref()
                .is_some_and(|draft| draft.changed)
            || self.local_draft.as_ref().is_some_and(|draft| draft.changed)
            || self.quick.is_some()
            || self.folder.as_ref().is_some_and(|action| match action {
                FolderDialog::Create { name, .. } => !name.is_empty(),
                FolderDialog::Rename { path, name } => path.rsplit('/').next() != Some(name),
                FolderDialog::Delete { .. } => false,
                FolderDialog::Isolation {
                    original,
                    draft,
                    imported,
                    ..
                } => imported.is_some() || *original != draft.0,
                FolderDialog::Color {
                    original,
                    draft,
                    imported,
                    ..
                } => imported.is_some() || draft.value() != Ok(*original),
            });
        self.refresh_prompt_navigation();
        !self.confirming_close
    }

    pub fn busy(&self) -> bool {
        self.store_busy() || self.teamwork_auth_saving
    }

    pub(crate) fn store_busy(&self) -> bool {
        self.busy
    }

    pub(crate) fn discard_editor(&mut self) {
        if self.busy
            || (self.draft.is_none() && self.serial_draft.is_none() && self.local_draft.is_none())
        {
            return;
        }
        self.confirming_close = false;
        let _ = self.update(Message::CancelEdit);
    }

    pub(crate) fn store_path(&self) -> &std::path::Path {
        &self.path
    }

    pub fn update_store(&mut self, store: Store) {
        if self.busy || self.store.path() != store.path() {
            return;
        }
        let edit_id = self
            .draft
            .as_ref()
            .map(Draft::id)
            .filter(|id| *id != 0)
            .or(self
                .selection
                .single_connection()
                .filter(|_| self.quick.is_some()));
        if let Some(id) = edit_id
            && (self.store.get(id) != store.get(id)
                || self.store.group_of(id) != store.group_of(id))
        {
            self.draft_conflict = true;
            self.notice = Some("This connection changed in another window. Discard the draft and reopen it before saving.".into());
        }
        if let (Some(base), Some(draft)) = (&self.draft_store, &self.draft) {
            let id = draft.id();
            if (id != 0
                && (base.protocol_profile(id) != store.protocol_profile(id)
                    || base.retained_protocols(id) != store.retained_protocols(id)
                    || base.editor_settings(id) != store.editor_settings(id)))
                || self
                    .draft_group
                    .as_deref()
                    .is_some_and(|group| !store.has_group(group))
            {
                self.draft_conflict = true;
                self.notice = Some("This connection changed in another window. Discard the draft and reopen it before saving.".into());
            }
        }
        if self.serial_draft.as_ref().is_some_and(|draft| {
            self.store.serial(draft.id) != store.serial(draft.id)
                || self.store.group_of(draft.id) != store.group_of(draft.id)
                || self
                    .draft_group
                    .as_deref()
                    .is_some_and(|group| !store.has_group(group))
        }) || self.local_draft.as_ref().is_some_and(|draft| {
            self.store.local(draft.id) != store.local(draft.id)
                || self.store.group_of(draft.id) != store.group_of(draft.id)
                || self
                    .draft_group
                    .as_deref()
                    .is_some_and(|group| !store.has_group(group))
        }) {
            self.draft_conflict = true;
            self.notice = Some("This connection changed in another window. Discard the draft and reopen it before saving.".into());
        }
        if self.confirming_delete.iter().any(|&id| {
            self.store.get(id) != store.get(id)
                || self.store.serial(id) != store.serial(id)
                || self.store.telnet(id) != store.telnet(id)
                || self.store.local(id) != store.local(id)
                || self.store.editor_settings(id) != store.editor_settings(id)
                || self.store.group_of(id) != store.group_of(id)
        }) {
            self.confirming_delete.clear();
            self.notice =
                Some("The selection changed. Review the connections before deleting them.".into());
        }
        if self
            .confirming_teamwork_hide
            .iter()
            .any(|entry| store.is_teamwork_hidden(entry.identity()))
        {
            self.cancel_changed_teamwork_hide();
        }
        if let Some(FolderDialog::Delete { path, .. }) = &self.folder
            && (!self.store.groups().eq(store.groups())
                || !self.store.in_group(path).eq(store.in_group(path))
                || !self
                    .store
                    .serial_in_group(path)
                    .eq(store.serial_in_group(path))
                || !self
                    .store
                    .telnet_in_group(path)
                    .eq(store.telnet_in_group(path))
                || !self
                    .store
                    .local_in_group(path)
                    .eq(store.local_in_group(path))
                || self
                    .store
                    .profile_ids()
                    .filter(|id| self.store.is_in_group(*id, path))
                    .any(|id| self.store.editor_settings(id) != store.editor_settings(id)))
        {
            self.folder = None;
            self.notice =
                Some("The folder changed. Review its contents before deleting it.".into());
        }
        if let Some(FolderDialog::Color { path, original, .. }) = &self.folder
            && (!store.has_group(path) || store.group_color(path) != *original)
        {
            self.folder = None;
            self.notice =
                Some("The folder's tab color changed. Reopen the editor before saving.".into());
        }
        if let Some(FolderDialog::Isolation { path, original, .. }) = &self.folder
            && (!store.has_group(path) || store.group_isolation(path) != *original)
        {
            self.folder = None;
            self.notice = Some("Folder isolation changed. Open the folder settings again.".into());
        }
        self.store = store;
        self.reconcile_selection();
    }

    pub(crate) fn set_open_counts(&mut self, counts: OpenCounts) {
        if self.open_counts.as_ref() != Some(&counts) {
            self.open_counts = Some(counts);
            self.reconcile_selection();
        }
    }

    fn can_browse(&self) -> bool {
        !self.busy
            && !self.confirming_close
            && self.confirming_delete.is_empty()
            && self.confirming_teamwork_hide.is_empty()
            && !self.tree_context.has_prompt()
            && self.draft.is_none()
            && self.serial_draft.is_none()
            && self.local_draft.is_none()
            && self.folder.is_none()
            && self.quick.is_none()
    }

    fn scope_accepts(&self, connection: &Connection) -> bool {
        match &self.scope {
            Scope::All => true,
            Scope::Teamwork | Scope::Recent => false,
            Scope::Favorites => self.store.is_favorite(connection.id),
            Scope::Open => self.open_count(connection.id) > 0,
            Scope::Group(group) => self.store.is_in_group(connection.id, group),
            Scope::Tag(tag) => connection.tag.to_lowercase() == tag.to_lowercase(),
        }
    }

    fn cancel_changed_teamwork_hide(&mut self) {
        self.confirming_teamwork_hide.clear();
        self.notice = Some(
            "The Teamwork selection changed. Review the connections before hiding them.".into(),
        );
    }

    fn open_count(&self, id: u64) -> usize {
        self.open_counts
            .as_ref()
            .and_then(|counts| counts.saved.get(&id))
            .copied()
            .unwrap_or(0)
    }

    fn shared_open_count(&self, id: &teamwork::Identity) -> usize {
        self.open_counts
            .as_ref()
            .and_then(|counts| counts.teamwork.get(id))
            .copied()
            .unwrap_or(0)
    }

    fn reconcile_selection(&mut self) {
        self.dismiss_tree_context();
        if let Scope::Group(path) = &self.scope
            && !self.store.has_group(path)
        {
            self.scope = Scope::All;
        }
        if self.draft.is_none()
            && self.serial_draft.is_none()
            && self.local_draft.is_none()
            && self.quick.is_none()
        {
            let visible: BTreeSet<_> = self.visible_row_keys().into_iter().collect();
            if self
                .navigation
                .lead
                .as_ref()
                .is_some_and(|row| !visible.contains(row))
            {
                self.navigation.lead = None;
            }
            self.selection.retain(|row| {
                visible.contains(row)
                    || matches!((row, &self.scope),
                        (RowKey::Group(folder), Scope::Group(root)) if folder == root)
            });
        }
    }

    fn set_scope(&mut self, scope: Scope) {
        self.badge_picker = None;
        if self.scope != scope {
            self.shared_collapsed.clear();
        }
        if let Scope::Group(path) = &scope {
            self.selection.replace(Some(RowKey::Group(path.clone())));
        } else {
            self.selection.retain(|row| {
                matches!(
                    row,
                    RowKey::Connection(_)
                        | RowKey::Shared(_)
                        | RowKey::Serial(_)
                        | RowKey::Telnet(_)
                        | RowKey::Local(_)
                )
            });
        }
        self.scope = scope;
        self.reconcile_selection();
    }

    fn active_group(&self) -> Option<&str> {
        self.selection.single_group().or(match &self.scope {
            Scope::Group(path) => Some(path.as_str()),
            _ => None,
        })
    }

    fn select_row(&mut self, row: RowKey) {
        let mut visible = self.visible_row_keys();
        if visible.contains(&row) {
            self.navigation.lead = Some(row.clone());
            self.badge_picker = None;
            self.dismiss_tree_context();
            if matches!(row, RowKey::Local(_)) || self.selection.single_local().is_some() {
                self.selection.replace(Some(row));
            } else {
                visible.retain(|key| !matches!(key, RowKey::Local(_)));
                self.selection.press(row, &visible, self.modifiers);
            }
            self.notice = None;
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        self.refresh_prompt_navigation();
        let message = match message {
            Message::PromptAction(token, action) => {
                let Some(message) = self.accept_prompt_action(&token, action) else {
                    return Task::none();
                };
                message
            }
            Message::FocusPrompt(token) => return self.prompt_focus(&token),
            Message::FocusNext(backwards) if self.prompt_tab_available() => {
                return self.prompt_tab(backwards).unwrap_or_else(Task::none);
            }
            message => message,
        };
        let restoring = self.confirming_close && matches!(message, Message::KeepEditing);
        let task = self.update_inner(message);
        let focus = self.refresh_prompt_navigation();
        if restoring && let Some(draft) = &self.draft {
            return task.chain(draft.focus_initial());
        }
        if let Some(token) = focus.filter(|token| restoring || !token.is_quick()) {
            task.chain(Task::done(Message::FocusPrompt(token)))
        } else {
            task
        }
    }

    fn update_inner(&mut self, message: Message) -> Task<Message> {
        if let Message::PrivateKeyPicked(ticket, jump, path) = &message {
            if let Some(draft) = &mut self.draft {
                return draft.finish_private_key_picker(
                    ticket,
                    *jump,
                    path.as_deref(),
                    !self.busy && !self.confirming_close,
                );
            }
            return Task::none();
        }
        if let Message::TerminalLogFolderPicked(ticket, path) = &message {
            if let Some(draft) = &mut self.draft {
                return draft.finish_terminal_log_folder_picker(
                    ticket,
                    path.as_deref(),
                    !self.busy && !self.confirming_close,
                );
            }
            return Task::none();
        }
        if (self.busy && !matches!(message, Message::Completed(_)))
            || (self.confirming_close && !matches!(message, Message::KeepEditing))
            || (!self.confirming_teamwork_hide.is_empty()
                && !matches!(message, Message::ConfirmTeamworkHide(_)))
            || (self.confirming_teamwork_hide.is_empty()
                && !self.confirming_delete.is_empty()
                && !matches!(message, Message::ConfirmDelete(_) | Message::Completed(_)))
            || (self.tree_context.has_prompt()
                && !matches!(
                    message,
                    Message::TreeContext(_) | Message::Completed(_) | Message::KeepEditing
                ))
            || (self.folder.is_some()
                && !matches!(
                    message,
                    Message::GroupName(_)
                        | Message::GroupColorEnabled(_)
                        | Message::GroupColorInput(_)
                        | Message::GroupIsolation(_)
                        | Message::PickJavaGroupColor(_)
                        | Message::PickJavaGroupIsolation(_)
                        | Message::CommitGroup
                        | Message::CancelGroup
                        | Message::Completed(_)
                        | Message::KeepEditing
                ))
            || (self.quick.is_some()
                && !matches!(
                    message,
                    Message::QuickName(_)
                        | Message::QuickTag(_)
                        | Message::SaveQuick
                        | Message::CancelQuick
                        | Message::Completed(_)
                        | Message::KeepEditing
                ))
        {
            return Task::none();
        }
        if self
            .draft
            .as_mut()
            .is_some_and(|draft| draft.legacy_serial_edit(&message))
        {
            return Task::none();
        }
        match message {
            Message::FocusSearch if self.can_browse() => {
                return self.focus_search();
            }
            Message::FocusTree if self.can_browse() && !self.network_map.visible => {
                return self.navigation.focus_tree();
            }
            Message::FocusNext(backwards) if self.can_browse() => {
                return self.navigation.focus_next(backwards);
            }
            Message::NavigateSelection(row, modifiers, toggle) => {
                return self.navigate_selection(row, modifiers, toggle);
            }
            Message::FocusAccessibleRow(row, focus) => {
                return self.focus_accessible_row(row, focus);
            }
            Message::Search(query) if self.can_browse() && query.len() <= 240 => {
                self.badge_picker = None;
                if self.query != query {
                    self.shared_collapsed.clear();
                }
                self.query = query;
                self.reconcile_selection();
            }
            Message::Scope(scope) if self.can_browse() => self.set_scope(scope),
            Message::SelectShared(id) if self.can_browse() => {
                self.select_row(RowKey::Shared(id));
            }
            Message::TeamworkAuthEdit(value) if self.can_edit_teamwork_auth() => {
                if let Some(auth) = &mut self.teamwork_auth
                    && !matches!(
                        &value,
                        teamwork::DefaultAuth::Key { username, .. }
                            | teamwork::DefaultAuth::TemporaryKey { username }
                            if username.len() > TEAMWORK_USERNAME_DRAFT_BYTES
                    )
                    && !matches!(&value, teamwork::DefaultAuth::Ordered(settings)
                        if settings.username.len() > TEAMWORK_USERNAME_DRAFT_BYTES)
                {
                    auth.draft = value;
                    if !auth.dirty() {
                        auth.conflict = false;
                    }
                }
            }
            Message::ResetTeamworkAuth if self.can_edit_teamwork_auth() => {
                if let Some(auth) = &mut self.teamwork_auth {
                    auth.draft = auth.saved.clone();
                    auth.conflict = false;
                }
            }
            Message::MapView(enabled)
                if self.can_browse() && self.network_map.visible != enabled =>
            {
                self.network_map.visible = enabled;
                self.reconcile_selection();
            }
            Message::MapJumpRoutes(enabled) if self.network_map.visible => {
                self.network_map.jumps = enabled;
            }
            Message::MapTunnels(enabled) if self.network_map.visible => {
                self.network_map.tunnels = enabled;
            }
            Message::MapZoom(scale) if self.network_map.visible && scale.is_finite() => {
                self.network_map.zoom = network_map::Zoom::Manual(network_map::clamp_zoom(scale));
            }
            Message::MapFit if self.network_map.visible => {
                self.network_map.zoom = network_map::Zoom::Fit
            }
            Message::MapSelect(row) if self.network_map.visible && self.can_browse() => {
                self.select_map_row(row);
            }
            Message::MapMove(id, folder) if self.network_map.visible && self.can_browse() => {
                return self.move_map_connection(id, folder);
            }
            Message::TreeMove(profile, folder)
                if !self.network_map.visible && self.can_move_folders() =>
            {
                return self.move_tree_profile(profile, folder);
            }
            Message::UndoFolderMove if self.can_move_folders() => {
                return self.undo_folder_move();
            }
            Message::Select(id) if self.can_browse() => self.select_row(RowKey::Connection(id)),
            Message::SelectSerial(id) if self.can_browse() => self.select_row(RowKey::Serial(id)),
            Message::SelectTelnet(id) if self.can_browse() => self.select_row(RowKey::Telnet(id)),
            Message::SelectLocal(id) if self.can_browse() => self.select_row(RowKey::Local(id)),
            Message::SelectGroup(path) if self.can_browse() => {
                self.select_row(RowKey::Group(path));
            }
            Message::SelectSharedGroup(path) if self.can_browse() => {
                self.select_row(RowKey::SharedGroup(path));
            }
            Message::OpenTreeContext(row, point) if self.can_browse() => {
                if matches!(row, RowKey::SharedGroup(_)) {
                    self.select_row(row);
                    return Task::none();
                }
                if row == RowKey::Empty && self.scope == Scope::Teamwork {
                    return Task::none();
                }
                if row != RowKey::Empty && !self.visible_row_keys().contains(&row) {
                    return Task::none();
                }
                if row != RowKey::Empty && !self.selection.contains(&row) {
                    self.selection.replace(Some(row.clone()));
                }
                self.badge_picker = None;
                self.tree_context.open(row, point);
            }
            Message::TreeContext(message) => return self.update_tree_context(message),
            Message::ToggleGroup(path) if self.can_browse() => {
                if !self.collapsed.remove(&path) && self.store.has_group(&path) {
                    self.collapsed.insert(path);
                }
                self.reconcile_selection();
            }
            Message::ToggleSharedGroup(path) if self.can_browse() && !self.network_map.visible => {
                if self
                    .visible_row_keys()
                    .contains(&RowKey::SharedGroup(path.clone()))
                {
                    if !self.shared_collapsed.remove(&path) {
                        self.shared_collapsed.insert(path);
                    }
                    self.reconcile_selection();
                }
            }
            Message::New if self.can_browse() && self.scope != Scope::Teamwork => {
                self.badge_picker = None;
                self.dismiss_tree_context();
                self.draft_group = self.active_group().map(str::to_owned);
                self.draft = Some(Draft::new());
                self.draft_store = Some(self.store.clone());
                self.draft_expected = None;
                self.notice = None;
            }
            Message::NewSerial if self.can_browse() && self.scope != Scope::Teamwork => {
                return self.begin_serial(None, false);
            }
            Message::NewLocal if self.can_browse() && self.scope != Scope::Teamwork => {
                self.begin_local(None, false);
            }
            Message::EditSelected | Message::Duplicate => {
                if let Some(selected) = self.selected_local() {
                    self.begin_local(
                        Some(selected.clone()),
                        matches!(message, Message::Duplicate),
                    );
                } else if let Some(selected) = self.selected_telnet() {
                    use crate::connection_store::protocol::{Kind, Profile};
                    return self.begin_protocol_edit(
                        Some(Profile::Telnet(Box::new(selected.clone()))),
                        Kind::Telnet,
                        matches!(message, Message::Duplicate),
                    );
                } else if let Some(selected) = self.selected_serial() {
                    return self.begin_serial(
                        Some(selected.clone()),
                        matches!(message, Message::Duplicate),
                    );
                }
                if let Some(selected) = self.selected() {
                    let original =
                        crate::connection_store::protocol::Profile::Ssh(Box::new(selected.clone()));
                    let duplicate = matches!(message, Message::Duplicate);
                    let draft = Draft::from_protocol(&original, &self.store, duplicate);
                    self.draft_group = self.store.group_of(selected.id).map(str::to_owned);
                    self.draft = Some(draft);
                    self.draft_store = Some(self.store.clone());
                    self.draft_expected = (!duplicate).then_some(original);
                    self.badge_picker = None;
                    self.dismiss_tree_context();
                    self.notice = None;
                }
            }
            Message::ToggleOsBadgePicker(id)
                if self.selected().is_some_and(|selected| selected.id == id) =>
            {
                self.badge_picker = (self.badge_picker != Some(id)).then_some(id);
            }
            Message::SetOsBadge(id, badge)
                if self.badge_picker == Some(id)
                    && self.selected().is_some_and(|selected| selected.id == id)
                    && self.valid_os_badge(badge.as_deref()) =>
            {
                self.badge_picker = None;
                if self.store.os_badge_id(id) != badge.as_deref()
                    || self.store.java_badge_hint(id).is_some()
                {
                    let reviewed_image = badge.as_deref().and_then(|reference| {
                        self.custom_badges
                            .find(reference)
                            .map(|badge| badge.png().to_vec())
                    });
                    return self.persist(move |mut store| {
                        if let (Some(reference), Some(reviewed)) = (&badge, reviewed_image) {
                            let root = store.path().parent().ok_or_else(|| {
                                std::io::Error::other("Missing profile directory")
                            })?;
                            let catalog = Catalog::load(root)?;
                            if !catalog
                                .find(reference)
                                .is_some_and(|current| current.png() == reviewed)
                            {
                                return Err(std::io::Error::other(
                                    "The selected OS symbol changed. Reopen the symbol picker.",
                                ));
                            }
                        }
                        store.set_os_badge_id(id, badge.as_deref())?;
                        let mut done = Persisted::saved(store, id);
                        done.status = "OS symbol saved.";
                        Ok(done)
                    });
                }
            }
            Message::Edit(Edit::OsBadge(Some(ref id))) if !self.valid_os_badge(Some(id)) => {}
            Message::Edit(edit @ (Edit::ToggleOsBadgePicker | Edit::OsBadge(_))) => {
                if let Some(draft) = &mut self.draft {
                    if !self.draft_conflict {
                        self.notice = None;
                    }
                    return draft.edit_badge_picker(edit, &self.custom_badges);
                }
            }
            Message::Edit(Edit::Page(page)) => {
                if let Some(draft) = &mut self.draft {
                    let task = draft.select_page(page);
                    if !self.draft_conflict {
                        self.notice = None;
                    }
                    return task;
                }
            }
            Message::Protocol(kind) if !self.draft_conflict => {
                if let Some(draft) = &mut self.draft {
                    return draft.switch_protocol(kind);
                }
            }
            Message::FocusEditor(backwards) => {
                if let Some(draft) = &self.draft {
                    return draft.focus_editor(backwards);
                }
            }
            Message::FocusEditorInitial => {
                if let Some(draft) = &self.draft {
                    return draft.focus_initial();
                }
            }
            Message::SelectTunnel(index) => {
                if let Some(draft) = &mut self.draft {
                    return draft.select_tunnel(index);
                }
            }
            Message::NavigateOsBadge(reference)
                if reference.is_empty() || self.valid_os_badge(Some(&reference)) =>
            {
                if let Some(draft) = &mut self.draft {
                    return draft.navigate_badge_picker(reference);
                }
            }
            Message::Edit(Edit::Terminal(terminal_overrides::Edit::AiSkillNavigate(id))) => {
                if let Some(draft) = &mut self.draft {
                    draft.update(Edit::Terminal(terminal_overrides::Edit::AiSkillNavigate(
                        id,
                    )));
                    return draft.reveal_ai_skill(id);
                }
            }
            Message::Edit(edit) => {
                if let Some(draft) = &mut self.draft {
                    let focus = match &edit {
                        Edit::ColorPicker(edit) => draft.style_color_focus(edit),
                        _ => Task::none(),
                    };
                    draft.update(edit);
                    if !self.draft_conflict {
                        self.notice = None;
                    }
                    return focus;
                }
            }
            Message::DraftGroup(group) => {
                if group
                    .as_deref()
                    .is_none_or(|path| self.store.has_group(path))
                    && self.draft_group != group
                {
                    if let Some(draft) = &mut self.draft {
                        self.draft_group = group;
                        draft.changed = true;
                    } else if let Some(draft) = &mut self.serial_draft {
                        self.draft_group = group;
                        draft.changed = true;
                    } else if let Some(draft) = &mut self.local_draft {
                        self.draft_group = group;
                        draft.changed = true;
                    }
                }
            }
            Message::CancelEdit => {
                self.draft = None;
                self.serial_draft = None;
                self.local_draft = None;
                self.draft_store = None;
                self.draft_expected = None;
                self.draft_group = None;
                self.draft_conflict = false;
                self.notice = None;
                self.reconcile_selection();
            }
            Message::Save if !self.draft_conflict => {
                if self.local_draft.is_some() {
                    return self.save_local();
                }
                if self.serial_draft.is_some() {
                    return self.save_serial();
                }
                let Some(draft) = &self.draft else {
                    return Task::none();
                };
                if self.credential_save_needs_vault() {
                    return Task::none();
                }
                let prepared = match draft.prepared() {
                    Ok(value) => value,
                    Err(error) => {
                        self.notice = Some(error);
                        return Task::none();
                    }
                };
                let group = self.draft_group.clone();
                let select_folder = prepared.selected.id() == 0
                    || group.as_deref() != self.store.group_of(prepared.selected.id());
                let expected = self
                    .draft_expected
                    .clone()
                    .or_else(|| self.store.protocol_profile(prepared.selected.id()));
                let frozen = self.draft_store.clone();
                return self.persist(move |store| {
                    let mut store = frozen.unwrap_or(store);
                    let id = store.save_protocol(
                        expected.as_ref(),
                        prepared.selected,
                        prepared.retained,
                        group.as_deref(),
                        Some(prepared.settings),
                    )?;
                    let mut done = Persisted::saved(store, id);
                    if select_folder {
                        done.scope = Some(group.map_or(Scope::All, Scope::Group));
                    }
                    Ok(done)
                });
            }
            Message::SerialName(name) if name.len() <= 160 => {
                if let Some(draft) = &mut self.serial_draft {
                    draft.changed |= draft.name != name;
                    draft.name = name;
                }
            }
            Message::SerialTag(tag) if tag.len() <= 96 => {
                if let Some(draft) = &mut self.serial_draft {
                    draft.changed |= draft.tag != tag;
                    draft.tag = tag;
                }
            }
            Message::ToggleSerialPin if self.can_browse() => {
                if let Some(mut profile) = self.selected_serial().cloned() {
                    profile.pinned = !profile.pinned;
                    return self.persist(move |mut store| {
                        let status = if profile.pinned {
                            "Serial profile pinned."
                        } else {
                            "Serial profile unpinned."
                        };
                        store.save_serial(profile)?;
                        Ok(Persisted::preserving_selection(store, status))
                    });
                }
            }
            Message::SerialJournal(edit) => {
                if let Some(draft) = &mut self.serial_draft {
                    draft.journal.update(edit);
                    draft.changed = true;
                }
            }
            Message::SerialPasteLineDelay(value) => {
                if let Some(draft) = &mut self.serial_draft {
                    draft.paste_line_delay = value.chars().take(8).collect();
                    draft.changed = true;
                }
            }
            Message::SerialStrictTerminalMode(value) => {
                if let Some(draft) = &mut self.serial_draft {
                    draft.strict_terminal_mode = value;
                    draft.changed = true;
                }
            }
            Message::SerialHighlightSet(value) => {
                if let Some(draft) = &mut self.serial_draft {
                    draft.highlight_set = (!value.is_empty()).then_some(value);
                    draft.changed = true;
                }
            }
            Message::SerialEffect(effect) => {
                if let Some(draft) = &mut self.serial_draft {
                    draft.effect.effect = effect;
                    draft.changed = true;
                }
            }
            Message::SerialEffectSpeed(value) => {
                if let Some(draft) = &mut self.serial_draft {
                    draft.effect.set_speed(value);
                    draft.changed = true;
                }
            }
            Message::Serial(message) => return self.update_serial(message),
            Message::Local(local::Edit::Folder(group)) => {
                return self.update(Message::DraftGroup(group));
            }
            Message::Local(edit) => {
                if let Some(draft) = &mut self.draft {
                    return draft.local_edit(edit);
                }
                if let Some(draft) = &mut self.local_draft {
                    draft.update(edit);
                    if !self.draft_conflict {
                        self.notice = None;
                    }
                }
            }
            Message::QuickName(value) => self.edit_quick(value, true),
            Message::QuickTag(value) => self.edit_quick(value, false),
            Message::SaveQuick if !self.draft_conflict => {
                let Some((quick, entry)) = self.quick.as_ref().zip(self.single_connection()) else {
                    return Task::none();
                };
                let mut entry = entry.clone();
                entry.name = quick.name.trim().into();
                entry.tag = quick.tag.trim().into();
                if let Err(error) = entry.validate() {
                    self.notice = Some(error.to_string());
                    return Task::none();
                }
                return self.persist(move |mut store| {
                    let id = store.save(entry)?;
                    Ok(Persisted::saved(store, id))
                });
            }
            Message::CancelQuick => {
                self.quick = None;
                self.draft_conflict = false;
                self.notice = None;
                self.reconcile_selection();
            }
            Message::ToggleFavorite if self.can_browse() => {
                let local = self
                    .selection
                    .single_local()
                    .or(self.selection.single_telnet())
                    .map_or_else(|| self.selected_profile_ids(), |id| vec![id]);
                let shared = self
                    .selected_shared_entries()
                    .map(|entry| entry.identity().clone())
                    .collect::<Vec<_>>();
                if !local.is_empty() || !shared.is_empty() {
                    return self.persist(move |mut store| {
                        let favorite = store.toggle_connection_favorites(&local, &shared)?;
                        Ok(Persisted::preserving_selection(
                            store,
                            if favorite {
                                "Added to Favorites."
                            } else {
                                "Removed from Favorites."
                            },
                        ))
                    });
                }
            }
            Message::ReviewJavaFavorite(id, accept)
                if self.can_browse()
                    && self.store.has_java_favorite(id)
                    && (self.selection.single_connection() == Some(id)
                        || self.selection.single_local() == Some(id)
                        || self.selection.single_serial() == Some(id)) =>
            {
                return self.persist(move |mut store| {
                    store.review_java_favorite(id, accept)?;
                    Ok(Persisted::preserving_selection(
                        store,
                        if accept {
                            "Added to Favorites."
                        } else {
                            "Imported favorite dismissed."
                        },
                    ))
                });
            }
            Message::NewGroup if self.can_browse() && self.scope != Scope::Teamwork => {
                self.folder = Some(FolderDialog::Create {
                    parent: self.active_group().map(str::to_owned),
                    name: String::new(),
                });
                self.notice = None;
            }
            Message::RenameGroup if self.can_browse() => {
                if let Some(path) = self.selection.single_group() {
                    self.folder = Some(FolderDialog::Rename {
                        path: path.into(),
                        name: path.rsplit('/').next().unwrap_or_default().into(),
                    });
                    self.notice = None;
                }
            }
            Message::DeleteGroup if self.can_browse() => {
                if let Some(path) = self.selection.single_group() {
                    self.folder = Some(FolderDialog::Delete {
                        path: path.into(),
                        count: self.folder_profile_count(path),
                    });
                    self.notice = None;
                }
            }
            Message::EditGroupColor if self.can_browse() => {
                if let Some(path) = self.selection.single_group() {
                    let original = self.store.group_color(path);
                    let inherited = self
                        .store
                        .ancestor_group_color(path)
                        .map(|(_, color)| color);
                    self.folder = Some(FolderDialog::Color {
                        path: path.into(),
                        original,
                        draft: ColorDraft::new(original, inherited),
                        imported: None,
                    });
                    self.notice = None;
                }
            }
            Message::EditGroupIsolation if self.can_browse() => {
                if let Some(path) = self.selection.single_group() {
                    let original = self.store.group_isolation(path);
                    self.folder = Some(FolderDialog::Isolation {
                        path: path.to_owned(),
                        original,
                        draft: IsolationChoice(original),
                        imported: None,
                    });
                    self.notice = None;
                }
            }
            Message::GroupIsolation(choice) => {
                if let Some(FolderDialog::Isolation {
                    draft, imported, ..
                }) = &mut self.folder
                {
                    *draft = choice;
                    *imported = None;
                    self.notice = None;
                }
            }
            Message::PickJavaGroupIsolation(hint) => {
                if let Some(FolderDialog::Isolation {
                    draft, imported, ..
                }) = &mut self.folder
                    && self.store.java_group_isolation().contains(&hint)
                {
                    *draft = IsolationChoice(Some(hint.level));
                    *imported = Some(hint);
                    self.notice = None;
                }
            }
            Message::GroupColorEnabled(enabled) => {
                if let Some(FolderDialog::Color {
                    draft, imported, ..
                }) = &mut self.folder
                {
                    draft.set_enabled(enabled);
                    *imported = None;
                    self.notice = None;
                }
            }
            Message::GroupColorInput(input) => {
                if let Some(FolderDialog::Color {
                    draft, imported, ..
                }) = &mut self.folder
                    && draft.set_input(input)
                {
                    *imported = None;
                    self.notice = None;
                }
            }
            Message::PickJavaGroupColor(hint) => {
                if let Some(FolderDialog::Color {
                    draft, imported, ..
                }) = &mut self.folder
                    && self.store.java_group_colors().contains(&hint)
                {
                    *draft = ColorDraft::new(Some(hint.color), None);
                    *imported = Some(hint);
                    self.notice = None;
                }
            }
            Message::GroupName(value) if value.len() <= 96 => {
                if let Some(FolderDialog::Create { name, .. } | FolderDialog::Rename { name, .. }) =
                    &mut self.folder
                {
                    *name = value;
                    self.notice = None;
                }
            }
            Message::CommitGroup => return self.commit_group(),
            Message::CancelGroup => {
                self.folder = None;
                self.notice = None;
            }
            Message::Delete if self.can_browse() => {
                self.dismiss_tree_context();
                let local = self
                    .selection
                    .single_local()
                    .or(self.selection.single_telnet())
                    .map_or_else(|| self.selected_profile_ids(), |id| vec![id]);
                self.confirming_teamwork_hide = self
                    .selected_shared_entries()
                    .map(teamwork::HiddenEntry::from)
                    .collect();
                self.confirming_delete = local;
            }
            Message::ConfirmTeamworkHide(confirmed)
                if !self.confirming_teamwork_hide.is_empty() =>
            {
                let entries = std::mem::take(&mut self.confirming_teamwork_hide);
                if confirmed {
                    return self.persist(move |mut store| {
                        store.hide_teamwork(&entries)?;
                        Ok(Persisted::preserving_selection(
                            store,
                            if entries.len() == 1 {
                                "Teamwork connection hidden."
                            } else {
                                "Teamwork connections hidden."
                            },
                        ))
                    });
                }
            }
            Message::ConfirmDelete(confirmed) if !self.confirming_delete.is_empty() => {
                let ids = std::mem::take(&mut self.confirming_delete);
                if confirmed {
                    return self.persist(move |mut store| {
                        store.delete_connections(&ids)?;
                        Ok(Persisted::preserving_selection(
                            store,
                            if ids.len() == 1 {
                                "Connection deleted."
                            } else {
                                "Connections deleted."
                            },
                        ))
                    });
                }
            }
            Message::Reload if self.can_browse() => {
                let path = self.path.clone();
                return self.persist(move |_| {
                    let store = Store::open(path)?;
                    Ok(Persisted::preserving_selection(
                        store,
                        "Connections reloaded.",
                    ))
                });
            }
            Message::Completed(result) => {
                self.busy = false;
                self.folder_moves.finish(result.is_ok());
                match result {
                    Ok(done) => {
                        self.tree_context.clear_prompt();
                        self.draft = None;
                        self.serial_draft = None;
                        self.local_draft = None;
                        self.draft_store = None;
                        self.draft_expected = None;
                        self.draft_group = None;
                        self.draft_conflict = false;
                        self.quick = None;
                        self.folder = None;
                        self.store = done.store;
                        if let Some(scope) = done.scope {
                            self.set_scope(scope);
                        }
                        if let SelectionChange::Replace(id) = done.selection {
                            self.selection.replace(id.map(|id| {
                                if self.store.serial(id).is_some() {
                                    RowKey::Serial(id)
                                } else if self.store.telnet(id).is_some() {
                                    RowKey::Telnet(id)
                                } else if self.store.local(id).is_some() {
                                    RowKey::Local(id)
                                } else {
                                    RowKey::Connection(id)
                                }
                            }));
                        }
                        self.reconcile_selection();
                        self.notice = Some(done.status.into());
                    }
                    Err(error) => {
                        self.notice = Some(format!("Connection store operation failed ({error})"));
                    }
                }
            }
            Message::KeepEditing => self.confirming_close = false,
            _ => {}
        }
        Task::none()
    }

    fn edit_quick(&mut self, value: String, name_field: bool) {
        if value.len() > if name_field { 160 } else { 96 } || self.draft_conflict {
            return;
        }
        if self.quick.is_none() {
            let Some(entry) = self.selected() else {
                return;
            };
            self.quick = Some(QuickEdit {
                name: entry.name.clone(),
                tag: entry.tag.clone(),
            });
        }
        let Some(quick) = &mut self.quick else {
            return;
        };
        if name_field {
            quick.name = value;
        } else {
            quick.tag = value;
        }
        if self
            .selection
            .single_connection()
            .and_then(|id| self.store.get(id))
            .is_some_and(|entry| entry.name == quick.name && entry.tag == quick.tag)
        {
            self.quick = None;
        }
        self.notice = None;
    }

    fn commit_group(&mut self) -> Task<Message> {
        let Some(action) = self.folder.clone() else {
            return Task::none();
        };
        if let FolderDialog::Color {
            original,
            draft,
            imported,
            ..
        } = &action
        {
            match draft.value() {
                Ok(value) if value == *original && imported.is_none() => {
                    self.folder = None;
                    self.notice = None;
                    return Task::none();
                }
                Err(error) => {
                    self.notice = Some(error.into());
                    return Task::none();
                }
                Ok(_) => {}
            }
        }
        self.persist(move |mut store| {
            let (scope, status, folder_rename) = match action {
                FolderDialog::Create { parent, name } => (
                    Scope::Group(store.create_group(parent.as_deref(), &name)?),
                    "Folder created.",
                    None,
                ),
                FolderDialog::Rename { path, name } => {
                    let new = store.rename_group(&path, &name)?;
                    let rename = (path != new).then(|| FolderRename {
                        old: path,
                        new: new.clone(),
                    });
                    (Scope::Group(new), "Folder renamed.", rename)
                }
                FolderDialog::Delete { path, .. } => {
                    store.delete_group(&path)?;
                    (Scope::All, "Folder deleted.", None)
                }
                FolderDialog::Color {
                    path,
                    draft,
                    imported,
                    ..
                } => {
                    if let Some(hint) = imported {
                        store.adopt_java_group_color(&path, hint)?;
                    } else {
                        store.set_group_color(
                            &path,
                            draft.value().map_err(std::io::Error::other)?,
                        )?;
                    }
                    (Scope::Group(path), "Folder tab color saved.", None)
                }
                FolderDialog::Isolation {
                    path,
                    original,
                    draft,
                    imported,
                } => {
                    if let Some(hint) = imported {
                        store.adopt_java_group_isolation(&path, original, hint)?;
                    } else {
                        store.set_group_isolation(&path, original, draft.0)?;
                    }
                    (Scope::Group(path), "Folder isolation saved.", None)
                }
            };
            Ok(Persisted {
                store,
                selection: SelectionChange::Preserve,
                scope: Some(scope),
                status,
                folder_rename,
            })
        })
    }

    fn persist(
        &mut self,
        mutate: impl FnOnce(Store) -> std::io::Result<Persisted> + Send + 'static,
    ) -> Task<Message> {
        self.badge_picker = None;
        self.dismiss_tree_context();
        self.busy = true;
        let store = self.store.clone();
        Task::future(async move {
            Message::Completed(
                mutate(store)
                    .map(Box::new)
                    .map_err(|error| error.to_string()),
            )
        })
    }
}

#[cfg(test)]
#[test]
fn teamwork_auth_draft_keeps_conflicting_edits_and_accepts_a_matching_commit() {
    use teamwork::DefaultAuth;

    let key = DefaultAuth::Key {
        id: 4,
        username: "operator".into(),
    };
    let other = DefaultAuth::TemporaryKey {
        username: "reviewer".into(),
    };
    let mut draft = TeamworkAuthDraft::new(DefaultAuth::Prompt);
    draft.draft = key.clone();
    assert_eq!(draft.change(), Some((DefaultAuth::Prompt, key.clone())));
    draft.refresh(DefaultAuth::Prompt);
    assert!(draft.change().is_some());

    draft.refresh(other.clone());
    assert_eq!(draft.saved, other);
    assert_eq!(draft.draft, key);
    assert!(draft.conflict);
    assert!(draft.change().is_none());

    draft.refresh(key.clone());
    assert_eq!(draft.saved, key);
    assert!(!draft.dirty());
    assert!(!draft.conflict);
}
