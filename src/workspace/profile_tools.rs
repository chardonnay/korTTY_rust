use std::collections::{BTreeSet, VecDeque};
use std::io;
use std::sync::Arc;
use std::time::Duration;

use iced::{Element, Size, Task, window};
use kortty_vault::Secret;

use crate::connection_store::{Connection, LocalProfile, SerialProfile, Store};
use crate::connection_window::{self, ConnectionWindow, CredentialChoice, OpenCounts, ViewChoices};
use crate::profile;
use crate::ssh_dialog::LoginTarget;
use crate::terminal_effects::Effect;
use crate::vault_window::{self, Kind, VaultWindow};
use crate::workspace::dialog_placement::Kind as DialogKind;

use super::{
    Message, SessionId, SshTarget, Status, Workspace,
    chrome::{connection_export, connection_import},
    os_badge_manager,
    ssh_access::TeamworkSelection,
    window_lifecycle,
};

mod color_editor;
#[cfg(test)]
mod connection_manager_tests;
pub(super) mod connection_overview;
mod runtime;
#[cfg(all(test, unix))]
mod runtime_tests;
pub(super) mod teamwork_restore;
mod terminal_preferences;
mod tunnel_editor;
#[cfg(test)]
mod vault_editor_tests;
pub(super) mod vault_modal;
pub(super) use terminal_preferences::{RuntimePreferences, SavedTerminalPreferences};

#[derive(Default)]
pub(super) struct ConnectionUsage {
    active: bool,
    pending: VecDeque<(u64, UsedConnection, u64)>,
    store_revision: u64,
}

pub(super) struct ConnectionManager {
    pub(super) owner: window::Id,
    pub(super) window: ConnectionWindow,
    refresh_pending: bool,
    closing: bool,
    launch: Option<ConnectionLaunch>,
    editor: Option<window::Id>,
    editor_closing: bool,
    tunnel: Option<tunnel_editor::Window>,
    color_editor: Option<color_editor::Window>,
}

impl ConnectionManager {
    pub(super) fn new(owner: window::Id, window: ConnectionWindow) -> Self {
        Self {
            owner,
            window,
            refresh_pending: false,
            closing: false,
            launch: None,
            editor: None,
            editor_closing: false,
            tunnel: None,
            color_editor: None,
        }
    }
}

enum ConnectionLaunch {
    Ssh(Box<Connection>, bool),
    SshInNewWindow(Box<Connection>),
    Teamwork(TeamworkSelection, bool),
    Serial(SerialProfile),
    Telnet(
        crate::connection_store::TelnetProfile,
        std::path::PathBuf,
        bool,
    ),
    Local(Box<LocalProfile>),
    LocalInNewWindow(Box<LocalProfile>),
    SerialInNewWindow(SerialProfile),
}

enum UsedConnection {
    Ssh(SshTarget),
    Serial(SerialProfile),
    Telnet(Box<super::telnet::Connection>),
    Local(Box<LocalProfile>),
}

impl Workspace {
    pub(super) fn connection_store_revision(&self) -> u64 {
        self.connection_usage.store_revision
    }

    pub(super) fn show_connections(&mut self, source: window::Id) -> Task<Message> {
        if self.exiting || !self.windows.contains_key(&source) {
            return Task::none();
        }
        if let Some(id) = self.connection_manager_for_owner(source) {
            return self.focus_connection_manager(id);
        }
        if let Some((id, _)) = self.owner_dialog(source) {
            return window::gain_focus(id);
        }
        self.refresh_ssh_key_choices();
        match profile::connections_path()
            .map_err(|error| error.to_string())
            .and_then(ConnectionWindow::open)
        {
            Ok(connections) => self.install_connection_manager(source, connections).1,
            Err(error) => {
                self.notice(
                    source,
                    format!("Could not open the connection manager ({error})"),
                );
                Task::none()
            }
        }
    }

    fn install_connection_manager(
        &mut self,
        owner: window::Id,
        mut connections: ConnectionWindow,
    ) -> (window::Id, Task<Message>) {
        let (id, opened) = self.open_owned_placed_dialog(
            owner,
            DialogKind::ConnectionManager,
            window::Settings {
                size: Size::new(1240.0, 760.0),
                min_size: Some(Size::new(940.0, 520.0)),
                exit_on_close_request: false,
                ..window::Settings::default()
            },
            None,
        );
        connections.set_server_access(self.clipboard.policy.server_access().clone());
        self.initialize_teamwork_manager(&mut connections);
        self.initialize_teamwork_auth(&mut connections);
        self.connection_managers
            .insert(id, ConnectionManager::new(owner, connections));
        self.refresh_connection_counts();
        (
            id,
            opened.chain(Task::done(Message::Connections(
                id,
                connection_window::Message::FocusSearch,
            ))),
        )
    }

    pub(super) fn connection_manager_for_owner(&self, owner: window::Id) -> Option<window::Id> {
        self.connection_managers
            .iter()
            .find_map(|(&id, manager)| (manager.owner == owner).then_some(id))
    }

    pub(super) fn focus_connection_manager(&self, id: window::Id) -> Task<Message> {
        if self
            .connection_managers
            .get(&id)
            .is_none_or(|manager| manager.closing)
        {
            return Task::none();
        }
        window::gain_focus(
            self.connection_manager_modal(id)
                .map_or(id, |(child, _)| child),
        )
    }

    pub(super) fn connection_window_closed(&mut self, id: window::Id) -> Option<Task<Message>> {
        if let Some(owner) = self.connection_manager_open_after_close.remove(&id) {
            return Some(self.show_connections(owner));
        }
        if let Some(manager) = self.tunnel_editor_manager(id) {
            return Some(self.tunnel_editor_closed(manager));
        }
        if let Some(manager) = self.color_editor_manager(id) {
            self.connection_managers
                .get_mut(&manager)
                .expect("current manager")
                .color_editor = None;
            return Some(Task::none());
        }
        if let Some(owner) = self.connection_editor_manager(id) {
            let manager = self
                .connection_managers
                .get_mut(&owner)
                .expect("current manager");
            manager.editor = None;
            manager.editor_closing = false;
            let tunnel = manager.tunnel.take();
            let colors = manager.color_editor.take();
            let focus = if manager.closing || self.exiting {
                Task::none()
            } else {
                window::gain_focus(owner)
            };
            let close =
                tunnel.map_or_else(Task::none, |tunnel| self.close_placed_dialog(tunnel.id));
            let close_colors =
                colors.map_or_else(Task::none, |colors| self.close_placed_dialog(colors.id));
            return Some(Task::batch([focus, close, close_colors]));
        }
        let manager = self.connection_managers.remove(&id)?;
        if self.quit_waiting_profile == Some(id) || self.should_exit_after_window_close() {
            self.quit_waiting_profile = None;
            return Some(self.quit());
        }
        let owner = manager.owner;
        if self.exiting || !self.windows.contains_key(&owner) {
            return Some(Task::none());
        }
        Some(match manager.launch {
            Some(ConnectionLaunch::Ssh(connection, sftp)) => {
                self.show_saved_ssh(owner, *connection, sftp)
            }
            Some(ConnectionLaunch::SshInNewWindow(connection)) => {
                self.show_saved_ssh_in_new_window(owner, *connection)
            }
            Some(ConnectionLaunch::Teamwork(selection, sftp)) => {
                self.show_teamwork_ssh(owner, selection, sftp)
            }
            Some(ConnectionLaunch::Serial(profile)) => self.open_saved_serial(owner, profile),
            Some(ConnectionLaunch::Telnet(profile, path, new_window)) => {
                self.open_saved_telnet(owner, &path, &profile, new_window)
            }
            Some(ConnectionLaunch::Local(profile)) => self.open_saved_local(owner, *profile),
            Some(ConnectionLaunch::LocalInNewWindow(profile)) => {
                self.open_saved_local_in_new_window(owner, *profile)
            }
            Some(ConnectionLaunch::SerialInNewWindow(profile)) => {
                self.open_saved_serial_in_new_window(owner, profile)
            }
            None => window::gain_focus(owner),
        })
    }

    pub(super) fn connection_editor_manager(&self, id: window::Id) -> Option<window::Id> {
        self.connection_managers
            .iter()
            .find_map(|(&manager_id, manager)| (manager.editor == Some(id)).then_some(manager_id))
    }

    pub(super) fn connection_editor_title(&self, id: window::Id) -> Option<&'static str> {
        let manager = self.connection_editor_manager(id)?;
        Some(
            self.connection_managers[&manager]
                .window
                .editor_title()
                .unwrap_or("Connection Editor"),
        )
    }

    fn sync_connection_editor(&mut self, id: window::Id) -> Task<Message> {
        let Some(manager) = self
            .connection_managers
            .get_mut(&id)
            .filter(|manager| !manager.closing)
        else {
            return Task::none();
        };
        let editing = manager.window.editor_title().is_some();
        if let Some(editor) = manager.editor {
            if !editing && !manager.editor_closing {
                manager.editor_closing = true;
                return self.close_placed_dialog(editor);
            }
            return Task::none();
        }
        if !editing {
            return Task::none();
        }
        let (editor, open) = self.open_owned_placed_dialog(
            id,
            DialogKind::ConnectionEditor,
            window::Settings {
                // Preferred content bounds from the tagged Java editor. Native placement
                // fits a smaller work area and retains the user's remembered dimensions.
                size: Size::new(1044.0, 1081.0),
                min_size: Some(Size::new(640.0, 430.0)),
                exit_on_close_request: false,
                ..window::Settings::default()
            },
            None,
        );
        self.connection_managers
            .get_mut(&id)
            .expect("current manager")
            .editor = Some(editor);
        open.chain(Task::done(Message::ConnectionEditor(
            editor,
            connection_window::Message::FocusEditorInitial,
        )))
    }

    pub(super) fn close_connection_editor(&mut self, editor: window::Id) -> Option<Task<Message>> {
        let id = self.connection_editor_manager(editor)?;
        if let Some((child, _)) = self.connection_editor_child(editor) {
            return Some(window::gain_focus(child));
        }
        if let Some(memory) = self.connection_memory_for_editor(editor) {
            return Some(window::gain_focus(memory));
        }
        let manager = &self.connection_managers[&id];
        if manager.closing || manager.editor_closing || manager.window.store_busy() {
            return Some(Task::none());
        }
        self.cancel_profile_quit(id);
        self.connection_managers
            .get_mut(&id)
            .expect("current manager")
            .window
            .discard_editor();
        Some(self.sync_connection_editor(id))
    }

    pub(super) fn refresh_connection_counts(&mut self) {
        if self.connection_managers.is_empty() {
            return;
        }
        let mut counts = OpenCounts::default();
        for tab in self
            .windows
            .values()
            .flat_map(|window| window.terminal_tabs())
            .filter(|tab| !tab.incognito)
        {
            let mut saved = BTreeSet::new();
            let mut teamwork = BTreeSet::new();
            for pane in tab.grid.iter().filter_map(|(_, id)| self.sessions.get(id)) {
                if let Some(shared) = &pane.teamwork_ssh {
                    teamwork.insert(shared.identity());
                } else if let Some(id) = pane
                    .ssh
                    .as_ref()
                    .and_then(SshTarget::saved_id)
                    .or_else(|| pane.saved_serial.as_ref().map(|profile| profile.id))
                    .or_else(|| pane.saved_local.as_ref().map(|profile| profile.id))
                    .or_else(|| {
                        pane.telnet
                            .as_ref()
                            .map(|telnet| telnet.profile.id)
                            .filter(|id| *id != 0)
                    })
                {
                    saved.insert(id);
                }
            }
            for id in saved {
                *counts.saved.entry(id).or_default() += 1;
            }
            for id in teamwork {
                *counts.teamwork.entry(id.clone()).or_default() += 1;
            }
        }
        for manager in self.connection_managers.values_mut() {
            manager.window.set_open_counts(counts.clone());
        }
    }

    pub(super) fn show_vault(&mut self, source: window::Id) -> Task<Message> {
        self.show_vault_in_scope(source, vault_window::Scope::Credentials)
    }

    pub(super) fn show_vault_in_scope(
        &mut self,
        source: window::Id,
        scope: vault_window::Scope,
    ) -> Task<Message> {
        if let Some(id) = self.vault_id {
            if self.environment_for_vault(id).is_none()
                && self.placed_dialog_modal_owner(id).is_none()
                && self.vault_editor_id.is_none()
                && let Some(vault) = &mut self.vault
            {
                vault.set_scope(scope);
            }
            return window::gain_focus(self.vault_focus_target(id));
        }
        if self.vault.is_none() {
            match profile::vault_path()
                .map_err(|error| error.to_string())
                .and_then(VaultWindow::open)
            {
                Ok(vault) => {
                    self.vault = Some(vault);
                    self.vault_change_revision = Arc::new(());
                }
                Err(error) => {
                    let target = self
                        .windows
                        .contains_key(&source)
                        .then_some(source)
                        .or_else(|| self.scheduler_owners.get(&source).copied())
                        .or_else(|| {
                            self.connection_managers
                                .get(&source)
                                .map(|manager| manager.owner)
                        });
                    if let Some(target) = target {
                        self.notice(target, format!("Could not open the vault ({error})"));
                        return window::gain_focus(target);
                    }
                    return Task::none();
                }
            }
        }
        if let Some(vault) = &mut self.vault {
            vault.set_scope(scope);
            if let Ok(store) = profile::connections_path().and_then(Store::open) {
                vault.set_sudo_groups(store.groups());
            }
        }
        let webhook_targets = scope == vault_window::Scope::WebhookTargets;
        let settings = window::Settings {
            size: if webhook_targets {
                Size::new(760.0, 476.0)
            } else {
                Size::new(750.0, 636.0)
            },
            min_size: Some(if webhook_targets {
                Size::new(690.0, 410.0)
            } else {
                Size::new(500.0, 340.0)
            }),
            exit_on_close_request: false,
            ..window::Settings::default()
        };
        let (id, opened) = if webhook_targets {
            self.open_owned_placed_dialog(source, DialogKind::CredentialVault, settings, None)
        } else if self.windows.contains_key(&source) || self.has_live_dialog_placement(source) {
            self.open_modeless_placed_dialog(source, DialogKind::CredentialVault, settings)
        } else {
            let (id, opened) = self.open_placed_dialog(DialogKind::CredentialVault, settings);
            (id, opened.map(|_| Message::Noop))
        };
        self.vault_id = Some(id);
        opened
    }

    pub(super) fn load_vault_status(&mut self) {
        self.vault = profile::vault_path()
            .ok()
            .and_then(|path| VaultWindow::open(path).ok())
            .filter(VaultWindow::can_unlock_existing);
        self.vault_change_revision = Arc::new(());
    }

    pub(in crate::workspace) fn vault_change_revision(&self) -> std::sync::Weak<()> {
        Arc::downgrade(&self.vault_change_revision)
    }

    pub(super) fn refresh_vault_authority(&mut self) {
        self.vault_change_revision = Arc::new(());
        self.revalidate_journal_questions();
        self.revalidate_remote_snippet_analysis();
        self.refresh_scheduler_credentials();
    }

    pub(super) fn vault_unlock_available(&self) -> bool {
        self.vault
            .as_ref()
            .is_some_and(VaultWindow::can_unlock_existing)
    }

    pub(super) fn show_vault_unlock(&mut self, owner: window::Id) -> Task<Message> {
        if !self.windows.contains_key(&owner) || !self.vault_unlock_available() {
            return Task::none();
        }
        if let Some(id) = self.vault_id {
            return window::gain_focus(self.vault_focus_target(id));
        }
        let Some(vault) = self.vault.as_mut() else {
            return Task::none();
        };
        vault.open_unlock_prompt(owner);
        let (id, opened) = window::open(window::Settings {
            size: Size::new(420.0, 190.0),
            min_size: Some(Size::new(380.0, 170.0)),
            position: window::Position::Centered,
            resizable: false,
            exit_on_close_request: false,
            ..window::Settings::default()
        });
        self.vault_id = Some(id);
        opened.map(move |_| Message::Vault(id, vault_window::Message::FocusUnlock))
    }

    pub(super) fn current_vault_unlock(&self) -> Option<window::Id> {
        let id = self.vault_id?;
        self.vault_unlock_prompt_owner(id)?;
        Some(id)
    }

    pub(super) fn vault_unlock_modal(&self, surface: window::Id) -> Option<window::Id> {
        self.current_vault_unlock().filter(|&id| id != surface)
    }

    pub(super) fn vault_unlock_for_owner(&self, owner: window::Id) -> Option<window::Id> {
        let id = self.vault_id?;
        (self.vault_unlock_prompt_owner(id) == Some(owner)).then_some(id)
    }

    pub(super) fn vault_unlock_prompt_owner(&self, id: window::Id) -> Option<window::Id> {
        if self.vault_id != Some(id) {
            return None;
        }
        self.vault.as_ref()?.unlock_prompt_owner()
    }

    pub(super) fn is_profile_tool(&self, id: window::Id) -> bool {
        self.connection_managers.contains_key(&id)
            || self.connection_editor_manager(id).is_some()
            || self.tunnel_editor_manager(id).is_some()
            || self.color_editor_manager(id).is_some()
            || self.connection_memory.contains_key(&id)
            || self.teamwork_restore.contains_key(&id)
            || self.vault_id == Some(id)
            || self.vault_editor_id == Some(id)
    }

    pub(super) fn connection_manager_modal(
        &self,
        owner: window::Id,
    ) -> Option<(window::Id, Message)> {
        if !self.connection_managers.contains_key(&owner) {
            return None;
        }
        self.connection_managers[&owner]
            .editor
            .map(|id| {
                self.connection_editor_child(id)
                    .unwrap_or((id, Message::FocusConnectionEditor(id)))
            })
            .or_else(|| {
                self.connection_overview_for_owner(owner)
                    .map(|id| (id, connection_overview::focus(id)))
            })
            .or_else(|| {
                self.teamwork_restore_for_owner(owner).map(|id| {
                    (
                        id,
                        Message::TeamworkRestore(id, teamwork_restore::Event::Focus),
                    )
                })
            })
            .or_else(|| {
                self.connection_export_for_owner(owner)
                    .map(|id| (id, connection_export::focus(id)))
            })
            .or_else(|| {
                self.connection_import_for_owner(owner).map(|id| {
                    (
                        id,
                        connection_import::event(id, connection_import::Event::Focus),
                    )
                })
            })
            .or_else(|| {
                self.os_badge_manager_for_owner(owner).map(|id| {
                    (
                        id,
                        os_badge_manager::message(id, os_badge_manager::Event::Focus),
                    )
                })
            })
    }

    pub(super) fn profile_tool_view(&self, id: window::Id) -> Option<Element<'_, Message>> {
        if let Some(tunnel) = self.tunnel_editor_view(id) {
            return Some(tunnel);
        }
        if let Some(colors) = self.color_editor_view(id) {
            return Some(colors);
        }
        if self.connection_memory.contains_key(&id) {
            return self.connection_memory_view(id);
        }
        let editor_owner = self.connection_editor_manager(id);
        if let Some(manager) = self.connection_managers.get(&editor_owner.unwrap_or(id)) {
            let effects = self.terminal_effects_enabled().then(|| {
                Effect::ALL
                    .into_iter()
                    .filter(|&effect| self.allowed_terminal_effect(effect))
                    .collect::<Vec<_>>()
            });
            let mut passwords = self.credential_choices(Kind::Password);
            passwords.extend(self.credential_choices(Kind::PasswordCommand));
            let passphrases = self.credential_choices(Kind::KeyPassphrase);
            let mut java_ai_profiles = Vec::new();
            let ai_profiles = self.ai_configuration().map_or_else(Vec::new, |config| {
                config
                    .interactive_chat_profiles()
                    .filter_map(|(id, name, ..)| {
                        let label = if config.is_server_selected_profile(id) {
                            format!("{name} · Server selects the model")
                        } else {
                            name.to_owned()
                        };
                        let reference = config.profile_reference(id)?;
                        if let Some(source) = config.java_profile_source(&reference) {
                            java_ai_profiles.push((
                                source.clone(),
                                reference.clone(),
                                label.clone(),
                            ));
                        }
                        Some((config.legacy_policy_alias(id), reference, label))
                    })
                    .collect()
            });
            let skill_config = self.ai_configuration();
            let ai_skills = skill_config.as_deref().map_or_else(
                Vec::new,
                crate::ai_manager::Configuration::connection_editor_skill_choices,
            );
            let ai_agent_designs = self
                .window_settings
                .ai_agent_designs
                .connection_choices(self.window_settings.ai_agent_design);
            let choices = ViewChoices {
                primer_light: self.window_settings.appearance.design()
                    == crate::workspace::appearance::Design::AtlantaFxPrimerLight,
                ai_skills: &ai_skills,
                ai_agent_designs: &ai_agent_designs,
                highlighting: self.highlight.connection_choices(),
                themes: &self.window_settings.themes,
                terminal_style: self.default_connection_terminal_style(),
                logging_policy: self
                    .clipboard
                    .policy
                    .terminal_logging
                    .managed_terminal_fields(),
                journal_policy: connection_window::JournalEditorPolicy {
                    allowed: self.journal_allowed(),
                    required: self.journal_required(),
                    summaries_allowed: crate::session_journal::topic_ai_settings::allowed(
                        &self.clipboard.policy,
                    ),
                    max_parts: self
                        .clipboard
                        .policy
                        .terminal_logging
                        .journal_max_log_parts(),
                },
                passwords: &passwords,
                passphrases: &passphrases,
                keys: &self.ssh_key_choices,
                temporary_keys: self.quick_temporary_key_enabled(),
                vault_unlocked: self.vault.as_ref().is_some_and(VaultWindow::is_unlocked),
                temporary_key_vault: self.vault.as_ref(),
                ai_profiles: &ai_profiles,
                java_ai_profiles: &java_ai_profiles,
                incognito_allowed: self.clipboard.policy.incognito_allowed,
                serial_allowed: self.serial_profiles_allowed(),
                telnet_allowed: self.telnet_profiles_allowed(),
                terminal_effects: effects.as_deref(),
                default_paste_warning: self.window_settings.paste_warning,
                default_paste_line_delay_ms: self.window_settings.paste_line_delay_ms,
                minimum_paste_warning: self.clipboard.policy.minimum_paste_warning,
                isolation: (
                    self.window_settings
                        .default_session_isolation
                        .unwrap_or_default(),
                    self.clipboard.policy.minimum_isolation,
                ),
                local_isolation_default: self.default_local_isolation(),
            };
            if editor_owner.is_some() {
                let content = manager.window.editor_view(choices).map_or_else(
                    || iced::widget::text("Closing…").into(),
                    |content| content.map(move |message| Message::ConnectionEditor(id, message)),
                );
                let modal = self.connection_editor_child(id).map(|(_, focus)| focus);
                return Some(vault_modal::gate(content, modal));
            }
            let content = manager
                .window
                .view(choices)
                .map(move |message| Message::Connections(id, message));
            return Some(vault_modal::gate(
                content,
                self.connection_manager_modal(id).map(|(_, focus)| focus),
            ));
        }
        if self.vault_editor_id == Some(id) {
            return self.vault.as_ref().map(|vault| {
                vault
                    .credential_editor_view(
                        self.environments.catalog(),
                        self.clipboard.policy.job_webhooks_allowed,
                    )
                    .map(move |message| Message::Vault(id, message))
            });
        }
        if self.vault_id == Some(id) {
            return self.vault.as_ref().map(|vault| {
                let content = vault
                    .view(
                        self.environments.catalog(),
                        self.clipboard.policy.job_webhooks_allowed,
                    )
                    .map(move |message| Message::Vault(id, message));
                vault_modal::gate(content, self.vault_editor_modal(id).map(|(_, focus)| focus))
            });
        }
        None
    }

    fn default_connection_terminal_style(&self) -> crate::connection_store::TerminalStyle {
        use crate::connection_store::{TerminalAppearance, TerminalStyle};
        use crate::terminal_theme::{CursorStyle, MONOSPACED, Rgb};

        let settings = &self.window_settings;
        let scheme = settings.themes.appearance();
        let style = settings.terminal_appearance();
        let scrollback = settings.scrollback_config();
        let family = settings.terminal_font_face(scheme).family;
        let family = match family {
            iced::font::Family::Name(name) => name,
            _ => MONOSPACED,
        };
        TerminalStyle {
            appearance: TerminalAppearance {
                theme: settings.themes.selected().map(Into::into),
                font_family: Some(family.to_owned()),
                font_size: Some(settings.themes.font_size(
                    scheme,
                    settings.terminal_font,
                    settings.terminal_font,
                )),
                foreground: Some(style.foreground),
                background: Some(style.background),
                sgr_enabled: Some(style.sgr_enabled),
            },
            cursor: Some(style.cursor),
            cursor_style: CursorStyle::ALL
                .into_iter()
                .find(|cursor| cursor.behavior() == (style.cursor_shape, style.cursor_blink)),
            selection: style.selection,
            ansi: std::array::from_fn(|index| {
                Some(Rgb::from_bytes(style.palette.rgb(index as u8)))
            }),
            bold: Some(style.bold_text_mode),
            scrollback_lines: Some(scrollback.lines),
            scrollback_memory_mib: Some(scrollback.memory_mib),
            scrollback_compression: Some(scrollback.compression),
            confirm_close: Some(settings.confirm_busy_terminal_close),
            command_timestamps: Some(settings.command_timestamps_enabled),
        }
    }

    pub(super) fn credential_choices(&self, kind: Kind) -> Vec<CredentialChoice> {
        self.vault
            .as_ref()
            .map_or_else(Vec::new, |vault| vault.choices(kind))
    }

    pub(super) fn refresh_ssh_key_choices(&mut self) {
        self.ssh_key_choices = crate::ssh_key_catalog::Catalog::open_profile().map_or_else(
            |_| Vec::new(),
            |catalog| {
                catalog
                    .records()
                    .iter()
                    .map(|record| crate::ssh_dialog::KeyChoice {
                        id: record.id,
                        name: record.name.clone(),
                    })
                    .collect()
            },
        );
    }

    pub(super) fn scoped_credential_choices(
        &self,
        kind: Kind,
        endpoint: &LoginTarget,
    ) -> Vec<CredentialChoice> {
        self.vault
            .as_ref()
            .map_or_else(Vec::new, |vault| vault.choices_for(kind, Some(endpoint)))
    }

    pub(super) fn vault_credential(
        &self,
        id: &str,
        kind: Kind,
        endpoint: &LoginTarget,
    ) -> Result<Secret, &'static str> {
        self.vault
            .as_ref()
            .ok_or(crate::vault_window::VAULT_LOCKED)?
            .resolve(id, kind, endpoint)
    }

    pub(super) fn saved_connection(&self, id: u64) -> Option<Connection> {
        Store::open(profile::connections_path().ok()?)
            .ok()?
            .get(id)
            .cloned()
    }

    pub(super) fn saved_connection_with_group(
        &mut self,
        id: u64,
    ) -> Option<(Connection, Option<String>)> {
        let store = profile::connections_path().and_then(Store::open).ok();
        self.saved_terminal_preferences.remember(id, store.as_ref());
        let store = store?;
        let connection = store.get(id)?.clone();
        let group = store.group_of(id).and_then(profile::normalize_tab_group);
        Some((connection, group))
    }

    pub(super) fn update_connection_store(&mut self, store: Store) {
        self.refresh_saved_terminal_preferences(&store);
        self.connection_usage.store_revision = self.connection_usage.store_revision.wrapping_add(1);
        self.set_open_recent_connections(&store);
        self.refresh_quick_connect(&store);
        self.chrome.refresh_toolbar_connections(&store);
        if let Some(scheduler) = &mut self.scheduler {
            scheduler.set_connections(Some(&store));
        }
        if let Some(vault) = &mut self.vault {
            vault.set_sudo_groups(store.groups());
        }
        self.refresh_connection_managers(&store, None);
    }

    pub(in crate::workspace) fn refresh_connection_managers(
        &mut self,
        store: &Store,
        except: Option<window::Id>,
    ) {
        for (&id, manager) in &mut self.connection_managers {
            if Some(id) == except || manager.closing || manager.window.store_path() != store.path()
            {
                continue;
            }
            if manager.window.store_busy() {
                manager.refresh_pending = true;
            } else {
                manager.window.update_store(store.clone());
            }
        }
    }

    pub(super) fn record_connection_used(&mut self, target: SshTarget) -> Task<Message> {
        let Some(id) = target.saved_id() else {
            return Task::none();
        };
        self.queue_connection_use(id, UsedConnection::Ssh(target))
    }

    pub(super) fn telnet_profiles_allowed(&self) -> bool {
        self.clipboard.policy.problem.is_none()
            && self.clipboard.policy.telnet_allowed
            && !self.isolation_required()
    }

    pub(super) fn serial_profiles_allowed(&self) -> bool {
        self.clipboard.policy.problem.is_none()
            && self.clipboard.policy.serial_allowed
            && !self.isolation_required()
    }

    pub(super) fn record_telnet_session_used(&mut self, id: SessionId) -> Task<Message> {
        let Some(pane) = self.sessions.get_mut(&id) else {
            return Task::none();
        };
        if !pane.telnet_use_pending || pane.session.frame().status != Status::Running {
            return Task::none();
        }
        let Some(incognito) = self.windows.values().find_map(|window| {
            let (index, _) = window.pane_location(id)?;
            Some(window.tabs[index].terminal()?.incognito)
        }) else {
            return Task::none();
        };
        pane.telnet_use_pending = false;
        let Some(connection) = pane.telnet.clone().filter(|_| !incognito) else {
            return Task::none();
        };
        self.queue_connection_use(
            connection.profile.id,
            UsedConnection::Telnet(Box::new(connection)),
        )
    }

    pub(super) fn record_serial_session_used(&mut self, id: SessionId) -> Task<Message> {
        let Some(pane) = self.sessions.get_mut(&id) else {
            return Task::none();
        };
        if !pane.serial_use_pending || pane.frame.status != Status::Running {
            return Task::none();
        }
        let Some(incognito) = self.windows.values().find_map(|window| {
            let (index, _) = window.pane_location(id)?;
            Some(window.tabs[index].terminal()?.incognito)
        }) else {
            return Task::none();
        };
        pane.serial_use_pending = false;
        if incognito {
            return Task::none();
        }
        let Some(profile) = pane.saved_serial.clone() else {
            return Task::none();
        };
        self.queue_connection_use(profile.id, UsedConnection::Serial(profile))
    }

    pub(super) fn open_saved_local(
        &mut self,
        owner: window::Id,
        profile: LocalProfile,
    ) -> Task<Message> {
        if !self.windows.contains_key(&owner) || self.exiting || self.scheduler_draining {
            return Task::none();
        }
        match self.store_saved_local_session(profile, None) {
            Ok(session) => {
                self.add_tab(owner, session);
                Task::batch([
                    self.record_local_session_used(session),
                    self.reconcile_journal_sources(),
                ])
            }
            Err(error) => {
                self.notice(owner, format!("Could not start the local shell ({error})"));
                Task::none()
            }
        }
    }

    pub(super) fn record_local_session_used(&mut self, id: SessionId) -> Task<Message> {
        let Some(pane) = self.sessions.get_mut(&id) else {
            return Task::none();
        };
        if !pane.local_use_pending
            || !matches!(
                pane.session.frame().status,
                Status::Running | Status::Exited(_)
            )
        {
            return Task::none();
        }
        let Some(incognito) = self.windows.values().find_map(|window| {
            let (index, _) = window.pane_location(id)?;
            Some(window.tabs[index].terminal()?.incognito)
        }) else {
            return Task::none();
        };
        pane.local_use_pending = false;
        if incognito {
            return Task::none();
        }
        let Some(profile) = pane.saved_local.clone() else {
            return Task::none();
        };
        self.queue_connection_use(profile.id, UsedConnection::Local(Box::new(profile)))
    }

    fn queue_connection_use(&mut self, id: u64, target: UsedConnection) -> Task<Message> {
        let time = crate::connection_store::use_timestamp()
            .max(self.open_recent_cutoff().saturating_add(1));
        self.connection_usage.pending.push_back((id, target, time));
        self.write_connection_use()
    }

    fn write_connection_use(&mut self) -> Task<Message> {
        if self.connection_usage.active {
            return Task::none();
        }
        let Some((id, target, time)) = self.connection_usage.pending.pop_front() else {
            return Task::none();
        };
        self.connection_usage.active = true;
        let revision = self.connection_usage.store_revision;
        Task::future(async move {
            Message::ConnectionUsed(revision, record_use(id, &target, time).ok().flatten())
        })
    }

    pub(super) fn connection_use_finished(
        &mut self,
        revision: u64,
        store: Option<Store>,
    ) -> Task<Message> {
        let latest = self.connection_usage.store_revision;
        if revision != latest && store.is_some() {
            return Task::future(async move {
                Message::ConnectionUsed(
                    latest,
                    profile::connections_path().and_then(Store::open).ok(),
                )
            });
        }
        self.connection_usage.active = false;
        if let Some(store) = store {
            self.refresh_saved_terminal_preferences(&store);
            self.set_open_recent_connections(&store);
            self.refresh_quick_connect(&store);
            self.refresh_connection_managers(&store, None);
        }
        self.write_connection_use()
    }

    pub(super) fn update_connections(
        &mut self,
        id: window::Id,
        message: connection_window::Message,
    ) -> Task<Message> {
        self.update_connection_profile(id, message, false)
    }

    #[cfg(target_os = "macos")]
    pub(super) fn native_connection_find_enabled(&self, id: window::Id) -> Option<bool> {
        self.connection_managers.get(&id).map(|manager| {
            !self.exiting
                && !self.scheduler_draining
                && !manager.closing
                && self.current_vault_unlock().is_none()
                && self.owner_dialog(id).is_none()
                && self.connection_manager_modal(id).is_none()
                && manager.window.search_available()
        })
    }

    #[cfg(target_os = "macos")]
    pub(super) fn native_connection_find(&self, id: window::Id) -> Option<Task<Message>> {
        let enabled = self.native_connection_find_enabled(id)?;
        Some(if enabled {
            self.connection_managers[&id]
                .window
                .focus_search()
                .map(move |message| Message::Connections(id, message))
        } else {
            Task::none()
        })
    }

    pub(super) fn update_connection_editor(
        &mut self,
        editor: window::Id,
        message: connection_window::Message,
    ) -> Task<Message> {
        let Some(id) = self
            .connection_editor_manager(editor)
            .filter(|id| !self.connection_managers[id].editor_closing)
        else {
            return Task::none();
        };
        use connection_window::{Edit, Message as Profile};
        if let Some((child, _)) = self.connection_editor_child(editor)
            && !matches!(
                message,
                Profile::TerminalLogFolderPicked(..) | Profile::PrivateKeyPicked(..)
            )
        {
            return window::gain_focus(child);
        }
        if message.opens_custom_color() {
            return self.open_color_editor(id, editor);
        }
        if message.opens_connection_memory() {
            return self.open_connection_memory(id, editor);
        }
        if let Profile::OpenTunnelEditor(request) = message {
            return self.open_tunnel_editor(id, editor, request);
        }
        if matches!(message, Profile::BrowseTerminalLogFolder) {
            let Some((ticket, directory)) = self
                .connection_managers
                .get_mut(&id)
                .and_then(|manager| manager.window.start_terminal_log_folder_picker())
            else {
                return Task::none();
            };
            return crate::terminal_logging::pick_folder(editor, directory).map(move |path| {
                Message::ConnectionEditor(
                    editor,
                    Profile::TerminalLogFolderPicked(ticket.clone(), path),
                )
            });
        }
        if let Profile::BrowsePrivateKey(jump) = message {
            let Some((ticket, path)) = self
                .connection_managers
                .get_mut(&id)
                .and_then(|manager| manager.window.start_private_key_picker(jump))
            else {
                return Task::none();
            };
            return connection_window::pick_private_key(editor, path).map(move |path| {
                Message::ConnectionEditor(
                    editor,
                    Profile::PrivateKeyPicked(ticket.clone(), jump, path),
                )
            });
        }
        if let Profile::Edit(Edit::Logging(edit)) = &message
            && !self
                .clipboard
                .policy
                .terminal_logging
                .managed_terminal_fields()
                .allows(edit)
        {
            return Task::none();
        }
        if matches!(
            message,
            connection_window::Message::Save
                | connection_window::Message::CancelEdit
                | connection_window::Message::DiscardAndClose
        ) && let Some(memory) = self.connection_memory_for_editor(editor)
        {
            return window::gain_focus(memory);
        }
        self.update_connection_profile(id, message, true)
    }

    fn update_connection_profile(
        &mut self,
        id: window::Id,
        message: connection_window::Message,
        editing: bool,
    ) -> Task<Message> {
        use connection_window::{Edit, Message as Profile};
        let message = match message {
            Profile::CredentialSaveCompleted(reply) => {
                let Some((vault, result)) = reply.take() else {
                    return Task::none();
                };
                if let Some(window) = self.vault.as_mut() {
                    window.restore_after_ssh_keys(vault);
                    self.vault_change_revision = Arc::new(());
                }
                Profile::Completed(result)
            }
            other => other,
        };
        let Some(manager) = self
            .connection_managers
            .get(&id)
            .filter(|manager| !manager.closing)
        else {
            return Task::none();
        };
        let owner = manager.owner;
        if !editing
            && let Some((dialog, _)) = self.connection_manager_modal(id)
            && !matches!(
                message,
                Profile::Completed(_)
                    | Profile::TemporaryKeyPasted(..)
                    | Profile::Serial(crate::serial_dialog::Message::Ports(..))
                    | Profile::Serial(crate::serial_dialog::Message::Focus(_))
            )
        {
            return window::gain_focus(dialog);
        }
        let message = if let Profile::PromptAction(token, action) = message {
            let Some(message) = manager.window.accept_prompt_action(&token, action) else {
                return Task::none();
            };
            message
        } else {
            message
        };
        if let Some((reference, source)) = message.java_ai_adoption()
            && !self.ai_configuration().is_some_and(|config| {
                config.java_profile_source(reference) == Some(source)
                    && config
                        .resolve_profile_reference(reference)
                        .is_some_and(|id| config.interactive_chat_transport(id).is_ok())
            })
        {
            self.notice(
                owner,
                "The imported AI profile changed. Review it in AI Manager.".into(),
            );
            return Task::none();
        }
        let task = match message {
            Profile::PasteTemporaryKey
                if editing
                    && self.quick_temporary_key_enabled()
                    && self.vault.as_ref().is_some_and(VaultWindow::is_unlocked) =>
            {
                let request = self.allocate();
                let internal = self.clipboard.policy.internal;
                if self
                    .connection_managers
                    .get_mut(&id)
                    .is_some_and(|manager| manager.window.begin_temporary_key_paste(request))
                {
                    self.read_clipboard().map(move |value| {
                        Message::Connections(
                            id,
                            Profile::TemporaryKeyPasted(
                                request,
                                internal,
                                crate::ssh_dialog::Password::new(value.unwrap_or_default()),
                            ),
                        )
                    })
                } else {
                    Task::none()
                }
            }
            Profile::TemporaryKeyPasted(request, internal, key) => {
                if internal == self.clipboard.policy.internal
                    && self.quick_temporary_key_enabled()
                    && self.vault.as_ref().is_some_and(VaultWindow::is_unlocked)
                    && let Some(manager) = self.connection_managers.get_mut(&id)
                {
                    manager.window.finish_temporary_key_paste(request, key);
                }
                Task::none()
            }
            Profile::Save if manager.window.credential_save_needs_vault() => {
                if manager.window.has_pending_temporary_key() && !self.quick_temporary_key_enabled()
                {
                    self.connection_managers
                        .get_mut(&id)
                        .expect("current manager")
                        .window
                        .set_notice("Enable temporary SSH keys in Security settings.".into());
                    return Task::none();
                }
                let Some(vault) = self.vault.as_mut().and_then(VaultWindow::take_for_ssh_keys)
                else {
                    self.connection_managers
                        .get_mut(&id)
                        .expect("current manager")
                        .window
                        .set_notice(
                            "Unlock the vault before saving passwords, passphrases or temporary SSH keys.".into(),
                        );
                    return Task::none();
                };
                self.vault_change_revision = Arc::new(());
                self.connection_managers
                    .get_mut(&id)
                    .expect("current manager")
                    .window
                    .save_connection_with_credentials(vault)
                    .map(move |message| Message::Connections(id, message))
            }
            Profile::SaveTeamworkAuth if !editing => self.save_teamwork_auth(id),
            Profile::RestoreTeamwork if !editing => self.open_teamwork_restore(id),
            Profile::RefreshTeamwork if !editing && manager.window.can_restore_teamwork() => {
                self.reload_teamwork_snapshot()
            }
            Profile::ExportOverview => self.open_connection_overview(id),
            Profile::ExportMapPdf => self.open_connection_map_pdf(id),
            Profile::ExportConnections => self.show_connection_manager_export(id),
            Profile::ImportConnections => self.show_connection_import(id),
            Profile::NewSerial if !self.serial_profiles_allowed() => Task::none(),
            Profile::Protocol(crate::connection_store::protocol::Kind::Serial)
                if !self.serial_profiles_allowed() =>
            {
                Task::none()
            }
            Profile::Protocol(crate::connection_store::protocol::Kind::Telnet)
                if !self.telnet_profiles_allowed() =>
            {
                Task::none()
            }
            Profile::ManageOsBadges if manager.window.can_import_connections() => {
                self.show_os_badge_manager(id)
            }
            Profile::Edit(Edit::TerminalEffect(effect))
                if !self.terminal_effects_enabled()
                    || effect.is_some_and(|effect| !self.allowed_terminal_effect(effect)) =>
            {
                Task::none()
            }
            Profile::Edit(Edit::TerminalEffectSpeed(_))
                if !manager
                    .window
                    .editing_terminal_effect()
                    .is_some_and(|effect| self.allowed_terminal_effect(effect)) =>
            {
                Task::none()
            }
            Profile::ConnectInNewWindow if !editing && self.windows.contains_key(&owner) => {
                if let Some(profile) = manager.window.selected_local().cloned() {
                    return self.close_connection_manager(
                        id,
                        false,
                        Some(ConnectionLaunch::LocalInNewWindow(Box::new(profile))),
                    );
                }
                if let Some(profile) = manager.window.selected_serial().cloned() {
                    return self.close_connection_manager(
                        id,
                        false,
                        Some(ConnectionLaunch::SerialInNewWindow(profile)),
                    );
                }
                if let Some(profile) = manager.window.selected_telnet().cloned() {
                    let path = manager.window.store_path().to_owned();
                    let launch = ConnectionLaunch::Telnet(profile, path, true);
                    return self.close_connection_manager(id, false, Some(launch));
                }
                let Some(connection) = manager.window.selected() else {
                    return Task::none();
                };
                if let Some((host, port)) =
                    connection.blocked_server(self.clipboard.policy.server_access())
                {
                    let notice = super::server_access::blocked_notice(host, port);
                    self.connection_managers
                        .get_mut(&id)
                        .expect("current manager")
                        .window
                        .set_notice(notice);
                    return Task::none();
                }
                let launch = ConnectionLaunch::SshInNewWindow(Box::new(connection.clone()));
                self.close_connection_manager(id, false, Some(launch))
            }
            Profile::Connect(sftp) => {
                if !self.windows.contains_key(&owner) {
                    return Task::none();
                }
                let serial = (!sftp)
                    .then(|| manager.window.selected_serial())
                    .flatten()
                    .cloned()
                    .map(ConnectionLaunch::Serial);
                let local = (!sftp)
                    .then(|| manager.window.selected_local())
                    .flatten()
                    .cloned()
                    .map(|profile| ConnectionLaunch::Local(Box::new(profile)));
                let telnet = (!sftp)
                    .then(|| manager.window.selected_telnet())
                    .flatten()
                    .cloned()
                    .map(|profile| {
                        ConnectionLaunch::Telnet(
                            profile,
                            manager.window.store_path().to_owned(),
                            false,
                        )
                    });
                let ssh = if sftp {
                    manager.window.selected()
                } else {
                    manager.window.connect_selection()
                }
                .cloned()
                .map(|connection| ConnectionLaunch::Ssh(Box::new(connection), sftp));
                let shared = manager.window.selected_shared().map(|entry| {
                    let path = manager.window.store_path().to_owned();
                    ConnectionLaunch::Teamwork(TeamworkSelection::new(entry, path), sftp)
                });
                if let Some(launch) = local.or(serial).or(telnet).or(ssh).or(shared) {
                    let connection = match &launch {
                        ConnectionLaunch::Ssh(connection, _) => Some(connection.as_ref()),
                        ConnectionLaunch::Teamwork(selection, _) => Some(selection.connection()),
                        ConnectionLaunch::Serial(_)
                        | ConnectionLaunch::Telnet(..)
                        | ConnectionLaunch::Local(_)
                        | ConnectionLaunch::SshInNewWindow(_)
                        | ConnectionLaunch::LocalInNewWindow(_)
                        | ConnectionLaunch::SerialInNewWindow(_) => None,
                    };
                    if let Some((host, port)) = connection.and_then(|connection| {
                        connection.blocked_server(self.clipboard.policy.server_access())
                    }) {
                        self.connection_managers
                            .get_mut(&id)
                            .expect("current manager")
                            .window
                            .set_notice(super::server_access::blocked_notice(host, port));
                        return Task::none();
                    }
                    self.close_connection_manager(id, false, Some(launch))
                } else {
                    Task::none()
                }
            }
            Profile::OpenVault => self.show_vault(id),
            Profile::Close => self.close_profile_tool(id, false),
            Profile::DiscardAndClose if editing && self.quit_waiting_profile != Some(id) => {
                let manager = self
                    .connection_managers
                    .get_mut(&id)
                    .expect("current manager");
                if !manager.window.store_busy() {
                    manager.window.discard_editor();
                }
                Task::none()
            }
            Profile::DiscardAndClose => self.close_profile_tool(id, true),
            Profile::KeepEditing => {
                self.cancel_profile_quit(id);
                self.connection_managers
                    .get_mut(&id)
                    .map_or_else(Task::none, |manager| {
                        manager
                            .window
                            .update(Profile::KeepEditing)
                            .map(move |message| Message::Connections(id, message))
                    })
            }
            Profile::Completed(result) => {
                if let (Ok(saved), Some(scheduler)) = (&result, &mut self.scheduler) {
                    scheduler.set_connections(Some(saved.store()));
                }
                let apply = result.as_ref().map_or_else(
                    |_| Task::none(),
                    |saved| self.apply_saved_tunnel_profiles(saved.store()),
                );
                let toolbar = if let Ok(saved) = &result {
                    self.connection_usage.store_revision =
                        self.connection_usage.store_revision.wrapping_add(1);
                    self.refresh_saved_terminal_preferences(saved.store());
                    self.set_open_recent_connections(saved.store());
                    self.refresh_quick_connect(saved.store());
                    self.apply_saved_tab_groups(saved.store());
                    self.chrome.refresh_toolbar_connections(saved.store());
                    self.refresh_connection_managers(saved.store(), Some(id));
                    saved.folder_rename().map_or_else(Task::none, |rename| {
                        self.chrome.rename_toolbar_folder(owner, rename)
                    })
                } else {
                    Task::none()
                };
                let failed = result.is_err();
                let manager = self
                    .connection_managers
                    .get_mut(&id)
                    .expect("current manager");
                let update = manager
                    .window
                    .update(Profile::Completed(result))
                    .map(move |message| Message::Connections(id, message));
                let refresh = if std::mem::take(&mut manager.refresh_pending) || failed {
                    let path = manager.window.store_path().to_path_buf();
                    let revision = self.connection_usage.store_revision;
                    Task::future(async move {
                        Message::ConnectionCatalogReloaded(revision, Store::open(path).ok())
                    })
                } else {
                    Task::none()
                };
                Task::batch([apply, toolbar, update, refresh])
            }
            message => self
                .connection_managers
                .get_mut(&id)
                .map_or_else(Task::none, |manager| {
                    manager
                        .window
                        .update(message)
                        .map(move |message| Message::Connections(id, message))
                }),
        };
        Task::batch([task, self.sync_connection_editor(id)])
    }

    fn vault_focus_target(&self, parent: window::Id) -> window::Id {
        self.environment_focus_for_vault(parent)
            .or(self.vault_editor_id)
            .unwrap_or(parent)
    }

    pub(super) fn vault_editor_title(&self, id: window::Id) -> Option<&'static str> {
        (self.vault_editor_id == Some(id)).then(|| {
            self.vault
                .as_ref()
                .and_then(VaultWindow::credential_editor_title)
                .unwrap_or("Credential operation")
        })
    }

    pub(super) fn vault_editor_modal(&self, owner: window::Id) -> Option<(window::Id, Message)> {
        let child = self.vault_editor_id?;
        (self.vault_id == Some(owner))
            .then_some((child, Message::Vault(child, vault_window::Message::Focus)))
    }

    fn sync_vault_editor(&mut self, parent: window::Id) -> Task<Message> {
        if self.vault_id != Some(parent) {
            return Task::none();
        }
        let Some(vault) = self.vault.as_ref() else {
            return Task::none();
        };
        if vault.busy() {
            return Task::none();
        }
        match (self.vault_editor_id, vault.credential_editor_title()) {
            (None, Some(_)) => {
                let delete = vault.deleting_credential();
                let input = vault.credential_name_input();
                let (child, opened) = self.open_owned_placed_dialog(
                    parent,
                    if delete {
                        DialogKind::CredentialDelete
                    } else {
                        DialogKind::CredentialEditor
                    },
                    window::Settings {
                        size: if delete {
                            Size::new(450.0, 180.0)
                        } else {
                            Size::new(634.0, 403.0)
                        },
                        min_size: Some(if delete {
                            Size::new(360.0, 165.0)
                        } else {
                            Size::new(460.0, 280.0)
                        }),
                        exit_on_close_request: false,
                        ..window::Settings::default()
                    },
                    None,
                );
                self.vault_editor_id = Some(child);
                opened.chain(input.map_or_else(Task::none, iced::widget::operation::focus))
            }
            (Some(child), None) => {
                self.vault_editor_id = None;
                self.close_placed_dialog_and_focus(child, parent)
            }
            _ => Task::none(),
        }
    }

    fn close_vault_editor(&mut self, child: window::Id, discard: bool) -> Task<Message> {
        let Some(parent) = self
            .vault_id
            .filter(|_| self.vault_editor_id == Some(child))
        else {
            return Task::none();
        };
        let Some(vault) = self.vault.as_mut() else {
            return Task::none();
        };
        if vault.busy() || (!discard && !vault.request_close()) {
            return Task::none();
        }
        vault.clear_form();
        if self.quit_waiting_profile == Some(parent) {
            return self.close_profile_tool(parent, true);
        }
        self.sync_vault_editor(parent)
    }

    pub(super) fn vault_editor_window_closed(&mut self, id: window::Id) -> Task<Message> {
        if self.vault_editor_id == Some(id) {
            self.vault_editor_id = None;
            if let Some(vault) = self.vault.as_mut().filter(|vault| !vault.busy()) {
                vault.clear_form();
            }
            if let Some(parent) = self.vault_id {
                self.cancel_profile_quit(parent);
            }
        } else if self.vault_id == Some(id) {
            // A native owner can close an associated modeless vault after its
            // close guard has admitted the owner shutdown.
            if let Some(vault) = &mut self.vault {
                if vault.busy() {
                    self.vault_closed_while_busy = true;
                } else {
                    vault.close_form();
                    self.vault_id = None;
                }
            }
            if let Some(child) = self.vault_editor_id.take() {
                return self.close_placed_dialog(child);
            }
        }
        Task::none()
    }

    pub(super) fn update_vault(
        &mut self,
        id: window::Id,
        message: vault_window::Message,
    ) -> Task<Message> {
        use vault_window::Message as VaultMessage;
        let Some(parent) = self.vault_id else {
            return Task::none();
        };
        let child = self.vault_editor_id == Some(id);
        if self.vault_closed_while_busy
            && !matches!(
                message,
                VaultMessage::Completed(_) | VaultMessage::WebhookTestFinished(..)
            )
        {
            return Task::none();
        }
        if parent != id && !child {
            return Task::none();
        }
        if child {
            match message {
                VaultMessage::Close => return self.close_vault_editor(id, false),
                VaultMessage::DiscardAndClose => return self.close_vault_editor(id, true),
                VaultMessage::Focus
                | VaultMessage::Field(_)
                | VaultMessage::SaveEntry
                | VaultMessage::CancelEdit
                | VaultMessage::ConfirmDelete
                | VaultMessage::KeepEditing
                | VaultMessage::TestWebhook(vault_window::WebhookTestSource::Draft(_)) => {}
                _ => return Task::none(),
            }
        } else if let Some(editor) = self.vault_editor_id
            && !matches!(
                message,
                VaultMessage::Focus
                    | VaultMessage::Completed(_)
                    | VaultMessage::PasswordCommandInspected(_)
                    | VaultMessage::WebhookTestFinished(..)
            )
        {
            return window::gain_focus(editor);
        }
        let id = parent;
        let message = match message {
            VaultMessage::Focus => {
                let target = self.vault_focus_target(id);
                return self.placed_dialog_owner(id).map_or_else(
                    || window::gain_focus(target),
                    |owner| iced_runtime::window::gain_focus_from(target, owner),
                );
            }
            VaultMessage::FocusUnlock => return self.focus_vault_unlock(id),
            VaultMessage::ManageEnvironments => return self.show_environment(id),
            VaultMessage::ReviewStartupUnlock | VaultMessage::RememberStartupUnlock
                if self.exiting
                    || self.scheduler_draining
                    || self.clipboard.policy.require_master_password
                    || self.clipboard.policy.problem.is_some() =>
            {
                return Task::none();
            }
            VaultMessage::Environment(dialog, message) => {
                return self.update_environment(dialog, message);
            }
            message => message,
        };
        if let Some(dialog) = self.environment_focus_for_vault(id)
            && !matches!(
                message,
                VaultMessage::Close
                    | VaultMessage::DiscardAndClose
                    | VaultMessage::WebhookTestFinished(..)
            )
        {
            return window::gain_focus(dialog);
        }
        let completed = matches!(message, VaultMessage::Completed(_));
        let recovery_key_changed =
            matches!(&message, VaultMessage::Completed(reply) if reply.recovery_key_changed());
        let credentials_changed = completed || matches!(message, VaultMessage::Lock);
        let task = match message {
            VaultMessage::Close => self.close_profile_tool(id, false),
            VaultMessage::DiscardAndClose => self.close_profile_tool(id, true),
            VaultMessage::TestWebhook(source) if !self.exiting && !self.scheduler_draining => {
                self.vault.as_mut().map_or_else(Task::none, |vault| {
                    vault
                        .test_webhook(&source, &self.clipboard.policy)
                        .map(move |message| Message::Vault(id, message))
                })
            }
            VaultMessage::KeepEditing => {
                self.cancel_profile_quit(id);
                self.vault.as_mut().map_or_else(Task::none, |vault| {
                    vault
                        .update(VaultMessage::KeepEditing)
                        .map(move |message| Message::Vault(id, message))
                })
            }
            message => self.vault.as_mut().map_or_else(Task::none, |vault| {
                vault
                    .update(message)
                    .map(move |message| Message::Vault(id, message))
            }),
        };
        if recovery_key_changed {
            self.purge_session_output();
        }
        let task = Task::batch([task, self.cancel_revoked_password_commands()]);
        if credentials_changed {
            self.refresh_vault_authority();
        }
        if completed
            && self.vault_closed_while_busy
            && self.vault.as_ref().is_some_and(|vault| !vault.busy())
        {
            if let Some(vault) = &mut self.vault {
                vault.close_form();
            }
            self.vault_id = None;
            self.vault_closed_while_busy = false;
            return task;
        }
        if completed && self.vault_unlock_prompt_owner(id).is_some() {
            if self
                .vault
                .as_ref()
                .is_some_and(VaultWindow::unlocked_prompt)
            {
                return self.close_profile_tool(id, false);
            }
            return Task::batch([task, self.focus_vault_unlock(id)]);
        }
        Task::batch([task, self.sync_vault_editor(id)])
    }

    fn focus_vault_unlock(&self, id: window::Id) -> Task<Message> {
        self.vault
            .as_ref()
            .and_then(VaultWindow::unlock_prompt_input)
            .map_or_else(Task::none, |input| {
                window::gain_focus(id).chain(iced::widget::operation::focus(input))
            })
    }

    pub(super) fn request_profile_quit(&mut self) -> Option<Task<Message>> {
        self.quit_waiting_profile = None;
        if let Some(child) = self.connection_managers.values().find_map(|manager| {
            manager
                .tunnel
                .as_ref()
                .map(|tunnel| tunnel.id)
                .or_else(|| manager.color_editor.as_ref().map(|colors| colors.id))
        }) {
            return Some(self.defer_profile_quit(child, true));
        }
        if let Some((id, busy)) = self.connection_memory_needing_attention() {
            if busy {
                return Some(self.defer_profile_quit(id, true));
            }
            self.quit_waiting_profile = Some(id);
            return Some(
                self.update_connection_memory(
                    id,
                    crate::ai_manager::connection_memory::Event::Close,
                ),
            );
        }
        if let Some(id) = self.connection_overview_busy() {
            return Some(self.defer_profile_quit(id, true));
        }
        if let Some(id) = self.teamwork_restore_busy() {
            return Some(self.defer_profile_quit(id, true));
        }
        let blocked = self
            .connection_managers
            .iter_mut()
            .find_map(|(&id, manager)| {
                (!manager.closing && !manager.window.request_close())
                    .then(|| (id, manager.window.busy()))
            });
        if let Some((id, busy)) = blocked {
            return Some(self.defer_profile_quit(id, busy));
        }
        if let Some(id) = self.vault_id
            && let Some(vault) = &mut self.vault
            && !vault.request_close()
        {
            let busy = vault.busy();
            return Some(self.defer_profile_quit(id, busy));
        }
        None
    }

    fn defer_profile_quit(&mut self, id: window::Id, busy: bool) -> Task<Message> {
        if busy {
            window_lifecycle::reply_to_native_quit(false);
        } else {
            self.quit_waiting_profile = Some(id);
        }
        if self.connection_managers.contains_key(&id) {
            let focus = self.focus_connection_manager(id);
            if busy {
                return focus;
            }
            let manager = &self.connection_managers[&id];
            let editor = manager.editor;
            focus.chain(
                manager
                    .window
                    .queue_prompt_focus()
                    .map(move |message| match editor {
                        Some(editor) => Message::ConnectionEditor(editor, message),
                        None => Message::Connections(id, message),
                    }),
            )
        } else {
            window::gain_focus(if self.vault_id == Some(id) {
                self.vault_focus_target(id)
            } else {
                id
            })
        }
    }

    pub(super) fn cancel_profile_quit(&mut self, id: window::Id) {
        if self.quit_waiting_profile == Some(id) {
            self.quit_waiting_profile = None;
            window_lifecycle::reply_to_native_quit(false);
        }
    }

    fn close_connection_manager(
        &mut self,
        id: window::Id,
        discard: bool,
        launch: Option<ConnectionLaunch>,
    ) -> Task<Message> {
        if let Some((dialog, _)) = self.connection_manager_modal(id)
            && !(discard
                && self.quit_waiting_profile == Some(id)
                && self.connection_editor_manager(dialog) == Some(id))
        {
            return window::gain_focus(dialog);
        }
        let Some(manager) = self.connection_managers.get_mut(&id) else {
            return Task::none();
        };
        if manager.closing || manager.window.busy() {
            return Task::none();
        }
        if !discard && !manager.window.request_close() {
            return manager
                .window
                .queue_prompt_focus()
                .map(move |message| Message::Connections(id, message));
        }
        manager.closing = true;
        manager.launch = launch;
        let close = self.close_placed_dialog(id);
        self.close_placed_dialogs_for_owner_shutdown(id, close)
    }

    pub(super) fn close_profile_tool(&mut self, id: window::Id, discard: bool) -> Task<Message> {
        if self.vault_editor_id == Some(id) {
            return self.close_vault_editor(id, discard);
        }
        if self.tunnel_editor_manager(id).is_some() {
            return self.update_tunnel_editor(id, connection_window::tunnels::Event::Cancel);
        }
        if self.color_editor_manager(id).is_some() {
            return self.update_color_editor(id, connection_window::custom_color::Event::Cancel);
        }
        if self.connection_memory.contains_key(&id) {
            return self
                .update_connection_memory(id, crate::ai_manager::connection_memory::Event::Close);
        }
        if self.teamwork_restore.contains_key(&id) {
            return self.close_teamwork_restore(id);
        }
        if let Some(close) = self.close_connection_editor(id) {
            return close;
        }
        if self.connection_managers.contains_key(&id) {
            return self.close_connection_manager(id, discard, None);
        }
        if self.vault_id != Some(id) {
            return Task::none();
        }
        if !discard && let Some(child) = self.vault_editor_id {
            return window::gain_focus(child);
        }
        let unlock = self.vault_unlock_prompt_owner(id);
        let focus = unlock
            .filter(|owner| self.windows.contains_key(owner))
            .map_or_else(Task::none, window::gain_focus);
        if let Some(vault) = &mut self.vault {
            if vault.busy() || (!discard && !vault.request_close()) {
                return Task::none();
            }
            vault.close_form();
        }
        self.vault_id = None;
        let editor = self
            .vault_editor_id
            .take()
            .map_or_else(Task::none, |child| self.close_placed_dialog(child));
        let environment = self.close_environment_owner(id);
        let close = if unlock.is_some() {
            window::close(id)
        } else {
            self.close_placed_dialog_with_focus(id, self.placed_dialog_owner(id))
        };
        let close = Task::batch([close, environment, editor]).chain(focus);
        if self.quit_waiting_profile == Some(id) || self.should_exit_after_window_close() {
            self.quit_waiting_profile = None;
            Task::batch([close, self.quit()])
        } else {
            close
        }
    }
}

fn record_use(id: u64, target: &UsedConnection, time: u64) -> io::Result<Option<Store>> {
    let path = profile::connections_path()?;
    if let UsedConnection::Telnet(connection) = target
        && connection.store.as_deref() != Some(path.as_path())
    {
        return Ok(None);
    }
    let mut retries = 4;
    loop {
        let mut store = Store::open(path.clone())?;
        let result = match target {
            UsedConnection::Ssh(target) => {
                if store
                    .get(id)
                    .is_none_or(|connection| connection.incognito || !target.matches(connection))
                {
                    return Ok(None);
                }
                store.record_used_at(id, time)
            }
            UsedConnection::Serial(profile) => store.record_serial_used_at(profile, time),
            UsedConnection::Telnet(connection) => {
                store.record_telnet_used_at(&connection.profile, time)
            }
            UsedConnection::Local(profile) => store.record_local_used_at(profile, time),
        };
        match result {
            Ok(()) => return Ok(Some(store)),
            Err(error) if retries != 0 && error.kind() == io::ErrorKind::Other => {
                retries -= 1;
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(error) => return Err(error),
        }
    }
}
