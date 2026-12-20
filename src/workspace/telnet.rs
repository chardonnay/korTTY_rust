use std::{borrow::Cow, path::PathBuf};

use iced::{Task, window};
use kortty_terminal::TextEncoding;

use crate::{
    connection_store::{AiAssignments, Store, TelnetProfile, TerminalAppearance},
    session::{Frame, GridSize, Session, SessionId, Status, StreamOptions},
    session_security::IsolationLevel,
    terminal_effects::Selection,
};

use super::{
    Message, Workspace, profile_tools::RuntimePreferences, reconnect::ReconnectTarget,
    server_access, split_connection::SplitTarget, ssh_access::KeySnapshots,
};

#[derive(Clone)]
pub(super) struct Connection {
    pub(super) profile: TelnetProfile,
    pub(super) encoding: Option<TextEncoding>,
    pub(super) store: Option<PathBuf>,
    pub(super) ad_hoc_logging: Option<crate::terminal_logging::Config>,
}

impl Connection {
    pub(super) fn pane_status(&self, frame: &Frame) -> String {
        let state: Cow<'_, str> = match &frame.status {
            Status::Disconnected => "Disconnected".into(),
            Status::Starting => "Connecting".into(),
            Status::Running if !frame.at_live_viewport() => {
                format!("Scrollback · {}", frame.viewport_scroll_offset()).into()
            }
            Status::Running => "Connected".into(),
            Status::Exited(_) => "Remote host closed the connection".into(),
            Status::Error(error) | Status::SshTransportLost(error) => error.as_str().into(),
        };
        format!("{} · {state}", self.profile.terminal_label())
    }
}

#[derive(Default)]
pub(super) struct Options {
    pub(super) runtime: Option<RuntimePreferences>,
    pub(super) split: Option<SplitTarget>,
    pub(super) font: Option<u8>,
    pub(super) incognito: bool,
    pub(super) appearance: Option<TerminalAppearance>,
    pub(super) effect: Option<Option<Selection>>,
    pub(super) ai: Option<AiAssignments>,
    pub(super) encoding: Option<TextEncoding>,
    pub(super) store: Option<PathBuf>,
}

impl Workspace {
    pub(super) fn telnet_block_reason(&self, host: &str, port: u16) -> Option<String> {
        if !self.telnet_profiles_allowed() {
            Some("Managed policy blocks Telnet connections.".into())
        } else if !self.clipboard.policy.server_access().allows(host, port) {
            Some(server_access::blocked_notice(host, port))
        } else {
            None
        }
    }

    pub(super) fn open_saved_telnet(
        &mut self,
        owner: window::Id,
        path: &std::path::Path,
        expected: &TelnetProfile,
        new_window: bool,
    ) -> Task<Message> {
        if let Some(reason) = self.telnet_block_reason(&expected.host, expected.port) {
            self.notice(owner, reason);
            return Task::none();
        }
        let result = Store::open(path.to_owned()).and_then(|store| {
            if store.telnet(expected.id) != Some(expected) {
                return Err(std::io::Error::other(
                    "The saved Telnet connection changed. Open it again.",
                ));
            }
            Ok(RuntimePreferences::telnet(expected, &store))
        });
        let runtime = match result {
            Ok(runtime) => runtime,
            Err(error) => {
                self.notice(owner, error.to_string());
                return Task::none();
            }
        };
        let (window, opened) = if new_window {
            self.open_window(false)
        } else {
            (owner, Task::none())
        };
        opened.chain(self.open_telnet(
            window,
            expected.clone(),
            Options {
                runtime: Some(runtime),
                store: Some(path.to_owned()),
                ..Default::default()
            },
        ))
    }

    pub(super) fn open_telnet(
        &mut self,
        owner: window::Id,
        profile: TelnetProfile,
        mut options: Options,
    ) -> Task<Message> {
        if !self.windows.contains_key(&owner) {
            return Task::none();
        }
        if let Some(reason) = self.telnet_block_reason(&profile.host, profile.port) {
            self.notice(owner, reason);
            return Task::none();
        }
        let runtime = options.runtime.as_ref();
        if let Some(runtime) = runtime
            && self.serial_runtime_isolation(runtime) != IsolationLevel::None
        {
            self.notice(
                owner,
                "This Telnet connection requires session isolation.".into(),
            );
            return Task::none();
        }
        let private =
            options.incognito || runtime.is_some_and(|runtime| runtime.settings.incognito);
        let incognito = if let Some(target) = options.split {
            match self.split_connection_privacy(owner, target, private) {
                Ok(value) => value,
                Err(reason) => {
                    self.notice(owner, reason.into());
                    return Task::none();
                }
            }
        } else {
            private
        };
        if incognito && !self.clipboard.policy.incognito_allowed {
            self.notice(
                owner,
                "Managed policy blocks this incognito connection.".into(),
            );
            return Task::none();
        }
        let split = options.split;
        let effect = options
            .effect
            .or_else(|| runtime.and_then(|runtime| runtime.settings.terminal_effect.map(Some)));
        let connection = Connection {
            ad_hoc_logging: (!incognito && profile.id == 0)
                .then(|| runtime.map(|runtime| runtime.settings.logging.clone()))
                .flatten()
                .filter(crate::terminal_logging::Config::enabled),
            profile,
            encoding: options
                .encoding
                .or_else(|| runtime.and_then(|runtime| runtime.settings.terminal.encoding)),
            store: options.store.take(),
        };
        let id = match self.store_telnet_session(connection, options, incognito, None) {
            Ok(id) => id,
            Err(error) => {
                self.notice(owner, error);
                return Task::none();
            }
        };
        if let Some(pane) = self.sessions.get_mut(&id) {
            pane.telnet_use_pending = !incognito
                && pane
                    .telnet
                    .as_ref()
                    .is_some_and(|connection| connection.profile.id != 0);
        }
        if let Some(effect) = effect {
            self.apply_terminal_effect_selection(id, effect);
        }
        if let Some(target) = split {
            self.start_split_worker_with_effect(owner, target, id, effect.is_none());
        } else {
            self.add_tab_with_privacy(owner, id, incognito);
            self.refresh_connection_counts();
        }
        Task::batch([
            self.record_telnet_session_used(id),
            self.reconcile_journal_sources(),
        ])
    }

    fn store_telnet_session(
        &mut self,
        connection: Connection,
        options: Options,
        incognito: bool,
        grid: Option<GridSize>,
    ) -> Result<SessionId, String> {
        let profile = &connection.profile;
        let emulation = profile
            .profile()
            .ok_or_else(|| "Unsupported Telnet terminal emulation.".to_owned())?;
        let runtime = options.runtime.as_ref();
        let terminal = runtime.map(|runtime| &runtime.settings.terminal);
        let appearance = options
            .appearance
            .map(|appearance| appearance.display_overrides(terminal));
        let active_appearance = appearance.as_ref().or(terminal);
        let grid = grid.unwrap_or_else(|| {
            self.configured_initial_grid(emulation, active_appearance, Default::default())
        });
        let logging =
            self.native_logging(runtime, incognito, &profile.display_name(), &profile.host);
        let session = Session::start_telnet(
            profile,
            self.window_settings
                .interactive_dial_options(profile.startup),
            grid,
            emulation,
            self.terminal_base_appearance(active_appearance),
            logging,
            StreamOptions {
                strict_escapes: terminal.and_then(|settings| settings.strict_terminal_mode),
                encoding: connection.encoding,
                scrollback: self.terminal_scrollback(terminal),
            },
        )
        .map_err(|error| format!("Could not start the Telnet connection ({error})"))?;
        let id = self.store_connected_session(session, grid, None, options.font);
        if let Some(pane) = self.sessions.get_mut(&id) {
            pane.telnet = Some(connection);
            pane.quick_ai = options.ai;
            pane.quick_appearance = appearance;
            pane.strict_escapes = terminal
                .and_then(|settings| settings.strict_terminal_mode)
                .unwrap_or_default();
            pane.saved_strict_escapes =
                terminal.is_some_and(|settings| settings.strict_terminal_mode.is_some());
            pane.journal_config = terminal
                .map(|settings| settings.journal)
                .unwrap_or_default();
            pane.saved_runtime = options.runtime.map(Box::new);
        }
        self.refresh_highlight(id);
        Ok(id)
    }

    pub(super) fn telnet_reconnect_preferences(
        &self,
        connection: &Connection,
        incognito: bool,
    ) -> Result<Option<RuntimePreferences>, String> {
        let profile = &connection.profile;
        if profile.id == 0 {
            return Ok(connection
                .ad_hoc_logging
                .clone()
                .map(|logging| RuntimePreferences {
                    settings: crate::connection_store::protocol::EditorSettings {
                        logging,
                        ..Default::default()
                    },
                    ..Default::default()
                }));
        }
        let path = match &connection.store {
            Some(path) => path.clone(),
            None => crate::profile::connections_path().map_err(|error| error.to_string())?,
        };
        let store = Store::open(path).map_err(|error| error.to_string())?;
        let current = store
            .telnet(profile.id)
            .filter(|current| current.host == profile.host && current.port == profile.port)
            .ok_or_else(|| {
                "The saved Telnet destination changed or was removed. Open it again.".to_owned()
            })?;
        let runtime = RuntimePreferences::telnet(current, &store);
        if self.serial_runtime_isolation(&runtime) != IsolationLevel::None {
            return Err("This Telnet connection requires session isolation.".into());
        }
        if runtime.settings.incognito && !incognito {
            return Err(
                "The saved Telnet connection now requires an incognito tab. Open it again.".into(),
            );
        }
        Ok(Some(runtime))
    }

    pub(super) fn store_telnet_from_origin(
        &mut self,
        connection: Connection,
        incognito: bool,
        font: Option<u8>,
    ) -> Result<SessionId, String> {
        if let Some(reason) =
            self.telnet_block_reason(&connection.profile.host, connection.profile.port)
        {
            return Err(reason);
        }
        let runtime = self.telnet_reconnect_preferences(&connection, incognito)?;
        let effect = runtime
            .as_ref()
            .and_then(|runtime| runtime.settings.terminal_effect);
        let id = self.store_telnet_session(
            connection,
            Options {
                runtime,
                font,
                ..Default::default()
            },
            incognito,
            None,
        )?;
        if let Some(effect) = effect {
            self.apply_terminal_effect_selection(id, Some(effect));
        }
        Ok(id)
    }

    pub(super) fn duplicate_telnet(
        &mut self,
        owner: window::Id,
        source_tab: u64,
        connection: Connection,
        incognito: bool,
        font: Option<u8>,
    ) -> Task<Message> {
        match self.store_telnet_from_origin(connection, incognito, font) {
            Ok(id) => {
                self.add_tab_with_privacy(owner, id, incognito);
                self.place_duplicate_tab(owner, source_tab);
                self.refresh_connection_counts();
                self.reconcile_journal_sources()
            }
            Err(error) => {
                self.notice(owner, error);
                Task::none()
            }
        }
    }

    pub(super) fn start_telnet_reconnect(
        &mut self,
        owner: window::Id,
        target: ReconnectTarget,
        connection: Connection,
        incognito: bool,
        grid: GridSize,
    ) -> Task<Message> {
        let candidate = self
            .telnet_reconnect_preferences(&connection, incognito)
            .and_then(|runtime| {
                self.store_telnet_session(
                    connection,
                    Options {
                        runtime,
                        ..Default::default()
                    },
                    incognito,
                    Some(grid),
                )
            });
        match candidate {
            Ok(id) => {
                self.start_reconnect_worker(owner, target, id, None, KeySnapshots::default(), None)
            }
            Err(error) => {
                self.notice(owner, error);
                Task::none()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection_store::protocol::{EditorSettings, Profile};

    #[test]
    fn telnet_reconnect_rechecks_the_saved_destination_privacy_and_isolation() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("connections.json");
        let mut store = Store::open(path.clone()).unwrap();
        let profile = TelnetProfile {
            id: 0,
            name: "Original".into(),
            host: "127.0.0.1".into(),
            port: 23,
            emulation: "xterm-256color".into(),
            startup: Default::default(),
        };
        let id = store
            .save_protocol(None, Profile::Telnet(Box::new(profile)), vec![], None, None)
            .unwrap();
        let profile = store.telnet(id).unwrap().clone();
        let connection = Connection {
            profile: profile.clone(),
            encoding: None,
            store: Some(path),
            ad_hoc_logging: None,
        };
        let workspace = Workspace::default();
        assert!(
            workspace
                .telnet_reconnect_preferences(&connection, false)
                .unwrap()
                .is_some()
        );

        let original = Profile::Telnet(Box::new(profile.clone()));
        let mut settings = EditorSettings {
            incognito: true,
            ..Default::default()
        };
        store
            .save_protocol(
                Some(&original),
                original.clone(),
                vec![],
                None,
                Some(settings.clone()),
            )
            .unwrap();
        assert!(matches!(
            workspace.telnet_reconnect_preferences(&connection, false),
            Err(reason) if reason.contains("incognito")
        ));
        assert!(
            workspace
                .telnet_reconnect_preferences(&connection, true)
                .is_ok()
        );

        settings.isolation = IsolationLevel::Process;
        store
            .save_protocol(
                Some(&original),
                original.clone(),
                vec![],
                None,
                Some(settings),
            )
            .unwrap();
        assert!(matches!(
            workspace.telnet_reconnect_preferences(&connection, true),
            Err(reason) if reason.contains("isolation")
        ));

        store
            .save_protocol(
                Some(&original),
                Profile::Telnet(Box::new(TelnetProfile {
                    port: 2323,
                    ..profile
                })),
                vec![],
                None,
                None,
            )
            .unwrap();
        assert!(matches!(
            workspace.telnet_reconnect_preferences(&connection, true),
            Err(reason) if reason.contains("destination changed")
        ));
    }
}
