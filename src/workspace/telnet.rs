use iced::{Task, window};

use crate::{
    connection_store::{AiAssignments, TelnetProfile, TerminalAppearance},
    session::{Session, StreamOptions},
    session_security::IsolationLevel,
    terminal_effects::Selection,
};

use super::{
    Message, Workspace, profile_tools::RuntimePreferences, server_access,
    split_connection::SplitTarget,
};

#[derive(Default)]
pub(super) struct Options {
    pub(super) runtime: Option<RuntimePreferences>,
    pub(super) split: Option<SplitTarget>,
    pub(super) font: Option<u8>,
    pub(super) incognito: bool,
    pub(super) appearance: Option<TerminalAppearance>,
    pub(super) effect: Option<Option<Selection>>,
    pub(super) ai: Option<AiAssignments>,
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
        let result = crate::connection_store::Store::open(path.to_owned()).and_then(|store| {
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
                ..Default::default()
            },
        ))
    }

    pub(super) fn open_telnet(
        &mut self,
        owner: window::Id,
        profile: TelnetProfile,
        options: Options,
    ) -> Task<Message> {
        if !self.windows.contains_key(&owner) {
            return Task::none();
        }
        if let Some(reason) = self.telnet_block_reason(&profile.host, profile.port) {
            self.notice(owner, reason);
            return Task::none();
        }
        let Some(emulation) = profile.profile() else {
            self.notice(owner, "Unsupported Telnet terminal emulation.".into());
            return Task::none();
        };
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
        let terminal = runtime.map(|runtime| &runtime.settings.terminal);
        let appearance = options
            .appearance
            .map(|appearance| appearance.display_overrides(terminal));
        let active_appearance = appearance.as_ref().or(terminal);
        let grid = self.configured_initial_grid(emulation, active_appearance, Default::default());
        let effect = options
            .effect
            .or_else(|| runtime.and_then(|runtime| runtime.settings.terminal_effect.map(Some)));
        let logging =
            self.native_logging(runtime, incognito, &profile.display_name(), &profile.host);
        let session = match Session::start_telnet(
            profile.host.clone(),
            profile.port,
            grid,
            emulation,
            self.terminal_base_appearance(active_appearance),
            logging,
            StreamOptions {
                strict_escapes: terminal.and_then(|settings| settings.strict_terminal_mode),
                encoding: terminal.and_then(|settings| settings.encoding),
                scrollback: self.terminal_scrollback(terminal),
            },
        ) {
            Ok(session) => session,
            Err(error) => {
                self.notice(
                    owner,
                    format!("Could not start the Telnet connection ({error})"),
                );
                return Task::none();
            }
        };
        let id = self.store_connected_session(session, grid, None, options.font);
        if let Some(pane) = self.sessions.get_mut(&id) {
            pane.telnet = Some(profile);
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
        if let Some(effect) = effect {
            self.apply_terminal_effect_selection(id, effect);
        }
        if let Some(target) = options.split {
            self.start_split_worker_with_effect(owner, target, id, effect.is_none());
        } else {
            self.add_tab_with_privacy(owner, id, incognito);
            self.refresh_connection_counts();
        }
        self.reconcile_journal_sources()
    }
}
