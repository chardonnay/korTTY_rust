use std::collections::HashMap;

use iced::{Element, Size, Task, keyboard::Modifiers, window};

use crate::logfile_window::{Message, Window, style};
use crate::terminal_theme::Rgb;
use crate::workspace::dialog_placement::Kind as DialogKind;

use super::{Message as Desktop, Workspace, tool_tabs::Kind};

pub(super) use crate::logfile_window::MANAGER_TITLE;

#[derive(Default)]
pub(super) struct Windows(HashMap<window::Id, Window>);

impl Windows {
    pub(super) fn title(&self, id: window::Id) -> Option<String> {
        self.0.get(&id).map(Window::title)
    }

    pub(super) fn remove(&mut self, id: window::Id) {
        self.0.remove(&id);
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn contains(&self, id: window::Id) -> bool {
        self.0.contains_key(&id)
    }
}

impl Workspace {
    pub(super) fn open_logfiles(&mut self, owner: window::Id) -> Task<Desktop> {
        if self.exiting || self.scheduler_draining || !self.windows.contains_key(&owner) {
            return Task::none();
        }
        if let Some(id) = self.hosted_tool_in(owner, Kind::LogfileManager) {
            return self.focus_hosted_tool(id).unwrap_or_else(Task::none);
        }
        if let Some(id) = self
            .native_logfiles_for_owner(owner)
            .find_map(|(id, tool)| tool.is_manager().then_some(id))
        {
            return Self::focus_native_logfile(id, Some(owner));
        }
        if self.window_settings.open_tool_windows_as_tabs {
            self.open_hosted_logfile(owner, Kind::LogfileManager, Window::manager())
        } else {
            self.open_logfile_window(owner, Window::manager())
        }
    }

    fn native_logfiles_for_owner(
        &self,
        owner: window::Id,
    ) -> impl Iterator<Item = (window::Id, &Window)> {
        self.logfiles.0.iter().filter_map(move |(&id, tool)| {
            (self.placed_dialog_owner(id) == Some(owner)).then_some((id, tool))
        })
    }

    pub(super) fn focus_native_logfile(
        id: window::Id,
        source: Option<window::Id>,
    ) -> Task<Desktop> {
        let focus = source.map_or_else(
            || window::gain_focus(id),
            |source| iced_runtime::window::gain_focus_from(id, source),
        );
        window::minimize(id, false).chain(focus)
    }

    fn open_logfile_window(&mut self, owner: window::Id, tool: Window) -> Task<Desktop> {
        let (kind, size, minimum) = if tool.is_manager() {
            (
                DialogKind::LogfileManager,
                Size::new(1400.0, 620.0),
                Size::new(760.0, 420.0),
            )
        } else {
            (
                DialogKind::LogfileViewer,
                Size::new(1100.0, 700.0),
                Size::new(700.0, 440.0),
            )
        };
        let (id, opened) = self.open_modeless_placed_dialog(
            owner,
            kind,
            window::Settings {
                size,
                min_size: Some(minimum),
                exit_on_close_request: false,
                ..window::Settings::default()
            },
        );
        let initialized = self.insert_logfile(id, tool);
        Task::batch([opened, initialized])
    }

    fn open_hosted_logfile(
        &mut self,
        owner: window::Id,
        kind: Kind,
        tool: Window,
    ) -> Task<Desktop> {
        let id = window::Id::unique();
        let focus = self.host_tool(owner, kind, id);
        Task::batch([focus, self.insert_logfile(id, tool)])
    }

    fn insert_logfile(&mut self, id: window::Id, mut tool: Window) -> Task<Desktop> {
        let initialized = tool
            .initialize()
            .map(move |message| Desktop::Logfile(id, message));
        self.logfiles.0.insert(id, tool);
        initialized
    }

    fn open_logfile_viewer(&mut self, manager: window::Id, viewer: Window) -> Task<Desktop> {
        let hosted_owner = self.hosted_tool_owner(manager);
        let Some(owner) = hosted_owner
            .or_else(|| self.placed_dialog_owner(manager))
            .filter(|owner| self.windows.contains_key(owner))
        else {
            return Task::none();
        };
        let Some(path) = viewer.viewer_path() else {
            return Task::none();
        };
        if let Some(id) = self
            .hosted_tools_in(owner)
            .into_iter()
            .filter(|tool| tool.kind == Kind::LogfileViewer)
            .map(|tool| tool.instance)
            .find(|id| self.logfiles.0.get(id).and_then(Window::viewer_path) == Some(path))
        {
            return self.focus_hosted_tool(id).unwrap_or_else(Task::none);
        }
        if let Some(id) = self
            .native_logfiles_for_owner(owner)
            .find_map(|(id, tool)| (tool.viewer_path() == Some(path)).then_some(id))
        {
            return Self::focus_native_logfile(id, Some(hosted_owner.unwrap_or(manager)));
        }
        if self.window_settings.open_tool_windows_as_tabs {
            self.open_hosted_logfile(owner, Kind::LogfileViewer, viewer)
        } else {
            self.open_logfile_window(owner, viewer)
        }
    }

    pub(super) fn close_associated_logfile(&mut self, id: window::Id) -> Option<Task<Desktop>> {
        let owner = self.placed_dialog_owner(id)?;
        self.logfiles.0.remove(&id)?;
        Some(self.close_placed_dialog_and_focus(id, owner))
    }

    pub(super) fn remove_native_logfiles_for_owner(&mut self, owner: window::Id) {
        let dialogs: Vec<_> = self
            .native_logfiles_for_owner(owner)
            .map(|(id, _)| id)
            .collect();
        for id in dialogs {
            self.logfiles.remove(id);
        }
    }

    pub(super) fn logfile_view(&self, id: window::Id) -> Option<Element<'_, Desktop>> {
        self.logfiles.0.get(&id).map(|tool| {
            let owner = self.hosted_tool_owner(id).unwrap_or(id);
            let [r, g, b, _] = self.window_theme(owner).palette().text.into_rgba8();
            let preferences = &self.window_settings.logfile_presentation;
            let (options, rules) = self.highlight.logfile_styles(&preferences.keyword_set);
            tool.view(
                Rgb::from_bytes([r, g, b]),
                style::Context {
                    preferences,
                    options,
                    rules,
                    palette: self.window_settings.terminal_appearance().palette,
                },
            )
            .map(move |message| Desktop::Logfile(id, message))
        })
    }

    fn focused_logfile_instance(&self, id: window::Id) -> Option<window::Id> {
        if self.logfiles.0.contains_key(&id) {
            return Some(id);
        }
        let super::TabEntry::Tool(tool) = self.windows.get(&id)?.active_entry()? else {
            return None;
        };
        matches!(tool.kind, Kind::LogfileManager | Kind::LogfileViewer).then_some(tool.instance)
    }

    #[cfg(target_os = "macos")]
    pub(super) fn native_logfile_find_enabled(&self, id: window::Id) -> Option<bool> {
        let instance = self.focused_logfile_instance(id)?;
        self.logfiles.0.get(&instance).map(Window::search_available)
    }

    #[cfg(target_os = "macos")]
    pub(super) fn native_logfile_find(&self, id: window::Id) -> Option<Task<Desktop>> {
        self.focused_logfile_instance(id)?;
        Some(
            self.logfile_key(
                id,
                &iced::keyboard::Key::Character("f".into()),
                Modifiers::LOGO,
            )
            .unwrap_or_else(Task::none),
        )
    }

    pub(super) fn logfile_key(
        &self,
        id: window::Id,
        key: &iced::keyboard::Key,
        modifiers: Modifiers,
    ) -> Option<Task<Desktop>> {
        if self.owner_dialog(id).is_some()
            || self.quick_connect_title(id).is_some()
            || self.settings.title(id).is_some()
            || self.ai_manager_title(id).is_some()
        {
            return None;
        }
        let instance = self.focused_logfile_instance(id)?;
        self.logfiles
            .0
            .get(&instance)?
            .keyboard(key, modifiers)
            .map(|task| task.map(move |message| Desktop::Logfile(instance, message)))
    }

    pub(super) fn logfile_modifiers(&mut self, window: window::Id, modifiers: Modifiers) {
        if let Some(tool) = self.logfiles.0.get_mut(&window) {
            tool.modifiers(modifiers);
        }
        for hosted in self.hosted_tools_in(window) {
            if let Some(tool) = self.logfiles.0.get_mut(&hosted.instance) {
                tool.modifiers(modifiers);
            }
        }
    }

    pub(super) fn escape_logfile_window(&mut self, id: window::Id) -> Option<Task<Desktop>> {
        if self.owner_dialog(id).is_some() {
            return None;
        }
        let instance = self.focused_logfile_instance(id)?;
        let action = self.logfiles.0.get(&instance)?.escape_action();
        Some(self.update_logfile(instance, action))
    }

    pub(super) fn update_logfile(&mut self, id: window::Id, message: Message) -> Task<Desktop> {
        if !self.logfiles.0.contains_key(&id) {
            return Task::none();
        }
        if matches!(message, Message::Confirm) {
            let owner = self.hosted_tool_owner(id).unwrap_or(id);
            let request = self.allocate();
            let tool = self
                .logfiles
                .0
                .get_mut(&id)
                .expect("checked logfile window");
            if let Some(suggested) = tool.begin_export_destination(request) {
                return window::run(owner, move |parent| {
                    let mut picker = rfd::AsyncFileDialog::new()
                        .set_parent(parent)
                        .set_title("Save Logfile Export");
                    if let Some(name) = suggested.file_name().and_then(|name| name.to_str()) {
                        picker = picker.set_file_name(name);
                    }
                    if let Some(directory) = suggested.parent().filter(|path| path.is_absolute()) {
                        picker = picker.set_directory(directory);
                    }
                    picker.save_file()
                })
                .then(Task::future)
                .map(move |file| {
                    let path = file.map(|file| file.path().to_owned());
                    Desktop::Logfile(id, Message::ExportDestinationPicked(request, path))
                });
            }
        }
        match message {
            Message::CopyLink(link) => {
                if !self.window_settings.logfile_presentation.links {
                    return Task::none();
                }
                self.logfiles.0[&id]
                    .copy_link(&link)
                    .map_or_else(Task::none, |value| self.write_clipboard(value))
            }
            Message::HighlightLinks(_) | Message::HighlightKeywords(_) | Message::KeywordSet(_)
                if !self.logfiles.0[&id].is_manager() && !self.logfiles.0[&id].busy() =>
            {
                let preferences = &mut self.window_settings.logfile_presentation;
                match message {
                    Message::HighlightLinks(enabled) => preferences.links = enabled,
                    Message::HighlightKeywords(enabled) => preferences.keywords = enabled,
                    Message::KeywordSet(choice) => {
                        let (sets, _) = self.highlight.logfile_styles(&choice.id);
                        if !sets.iter().any(|(id, _)| *id == choice.id) {
                            return Task::none();
                        }
                        preferences.keyword_set = choice.id;
                    }
                    _ => unreachable!("matched logfile presentation messages"),
                }
                self.save_window_settings(None);
                Task::none()
            }
            Message::FolderPrepared(prepared) => self.open_logfile_folder(id, prepared),
            Message::View => {
                let viewer = self
                    .logfiles
                    .0
                    .get(&id)
                    .and_then(Window::viewer_for_selection);
                viewer.map_or_else(Task::none, |viewer| self.open_logfile_viewer(id, viewer))
            }
            Message::Close if self.hosted_tool_owner(id).is_some() => {
                self.request_hosted_tool_close(id)
            }
            Message::Close => self.close_window(id),
            Message::BadgeClose(token, approve) => {
                if self.logfiles.0[&id].badge_close_token() == Some(token) {
                    self.hosted_tool_close_answer(id, token, approve)
                } else {
                    Task::none()
                }
            }
            message => {
                let tool = self
                    .logfiles
                    .0
                    .get_mut(&id)
                    .expect("checked logfile window");
                let update = tool
                    .update(message)
                    .map(move |message| Desktop::Logfile(id, message));
                if tool.busy() {
                    update
                } else {
                    Task::batch([update, self.resume_hosted_tool_close(id)])
                }
            }
        }
    }

    fn open_logfile_folder(
        &mut self,
        id: window::Id,
        prepared: Result<std::path::PathBuf, String>,
    ) -> Task<Desktop> {
        if !self
            .logfiles
            .0
            .get(&id)
            .is_some_and(Window::operation_active)
        {
            return self.update_logfile(
                id,
                Message::FolderOpened(Err("Opening the logfile folder was cancelled.".into())),
            );
        }
        let path = match prepared {
            Ok(path) => path,
            Err(error) => return self.update_logfile(id, Message::FolderOpened(Err(error))),
        };
        let launch = move || {
            kortty_windowing::open_desktop_directory(&path)
                .then_some(())
                .ok_or_else(|| "The desktop could not open the logfile folder.".into())
        };
        #[cfg(target_os = "macos")]
        return self.update_logfile(id, Message::FolderOpened(launch()));
        #[cfg(not(target_os = "macos"))]
        Task::perform(async move { launch() }, move |result| {
            Desktop::Logfile(id, Message::FolderOpened(result))
        })
    }

    pub(super) fn hosted_logfile_busy(&self, id: window::Id) -> bool {
        self.logfiles.0.get(&id).is_some_and(Window::busy)
    }

    pub(super) fn logfile_badge_dirty(&self, id: window::Id) -> bool {
        self.logfiles.0.get(&id).is_some_and(Window::badge_dirty)
    }

    pub(super) fn logfile_badge_editor_open(&self, id: window::Id) -> bool {
        self.logfiles
            .0
            .get(&id)
            .is_some_and(Window::badge_editor_open)
    }

    pub(super) fn logfile_badge_needs_close_decision(&self, id: window::Id) -> bool {
        self.logfiles
            .0
            .get(&id)
            .is_some_and(Window::badge_needs_close_decision)
    }

    pub(super) fn native_logfile_close_targets(
        &self,
        owner: Option<window::Id>,
    ) -> Vec<window::Id> {
        let mut targets: Vec<_> = self
            .logfiles
            .0
            .iter()
            .filter(|(id, tool)| {
                tool.badge_needs_close_decision()
                    && self.hosted_tool_owner(**id).is_none()
                    && owner.is_none_or(|owner| self.placed_dialog_owner(**id) == Some(owner))
            })
            .map(|(&id, _)| id)
            .collect();
        targets.sort_unstable();
        targets
    }

    pub(super) fn prompt_logfile_close(&mut self, id: window::Id, token: u64) {
        if let Some(tool) = self.logfiles.0.get_mut(&id) {
            tool.prompt_badge_close(token);
        }
    }

    pub(super) fn cancel_logfile_close(&mut self, id: window::Id) {
        if let Some(tool) = self.logfiles.0.get_mut(&id) {
            tool.cancel_badge_close();
        }
    }

    pub(super) fn dismiss_hosted_logfile(&mut self, id: window::Id) -> Task<Desktop> {
        let Some(tool) = self.logfiles.0.get(&id) else {
            return Task::none();
        };
        self.update_logfile(id, tool.escape_action())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use crate::logfile_window::catalog;

    use super::*;

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Self {
            let mut nonce = [0; 16];
            getrandom::fill(&mut nonce).unwrap();
            let path = std::env::temp_dir().canonicalize().unwrap().join(format!(
                "kortty-hosted-logfile-{:032x}",
                u128::from_le_bytes(nonce)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn two_logs(&self) -> [PathBuf; 2] {
            let [default, additional] = [self.0.join("terminal-logs"), self.0.join("extra")];
            for directory in [&default, &additional] {
                fs::create_dir(directory).unwrap();
            }
            catalog::add_folder(&self.0, &additional).unwrap();
            let paths =
                [default, additional].map(|folder| folder.join("2026-11-06-13-00-00-local_1.log"));
            fs::write(&paths[0], b"first logfile\n").unwrap();
            fs::write(&paths[1], b"second logfile\n").unwrap();
            paths
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn active_viewer(workspace: &Workspace, owner: window::Id, path: &Path) -> window::Id {
        let active = workspace.windows[&owner].active_tab_id().unwrap();
        let viewer = workspace.hosted_tab_at(owner, active).unwrap();
        assert_eq!(viewer.kind, Kind::LogfileViewer);
        assert_eq!(
            workspace.logfiles.0[&viewer.instance].viewer_path(),
            Some(path)
        );
        viewer.instance
    }

    #[test]
    fn logfile_keyboard_routing_preserves_other_tabs_and_inline_and_owned_dialogs() {
        use iced::keyboard::{Key, Location, key::Named};

        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let manager = window::Id::unique();
        let _ = workspace.host_tool(owner, Kind::LogfileManager, manager);
        let manager_tab = workspace.windows[&owner].active_tab_id().unwrap();
        workspace.logfiles.0.insert(manager, Window::manager());
        assert!(
            workspace
                .logfile_key(owner, &Key::Named(Named::Tab), Modifiers::empty())
                .is_some()
        );
        let other = window::Id::unique();
        let _ = workspace.host_tool(owner, Kind::SavedChats, other);
        assert!(
            workspace
                .logfile_key(owner, &Key::Named(Named::Tab), Modifiers::empty())
                .is_none()
        );
        assert!(workspace.escape_logfile_window(owner).is_none());
        assert!(workspace.logfiles.contains(manager));
        let _ = workspace.update(Desktop::SelectTab(owner, manager_tab));

        // An inline SSH form owns Escape while the Logfile tab remains active beneath it.
        let _ = workspace.update(Desktop::Ssh(crate::workspace::ssh_access::Message::Show(
            owner, None,
        )));
        assert!(workspace.windows[&owner].pending_ssh.is_some());
        let _ = workspace.key(
            owner,
            Key::Named(Named::Escape),
            Location::Standard,
            Modifiers::empty(),
            None,
        );
        assert!(workspace.windows[&owner].pending_ssh.is_none());
        assert!(workspace.logfiles.contains(manager));

        // An owned Quick Connect dialog also prevents owner-window navigation and close.
        let _ = workspace.open_quick_connect(owner, None);
        assert!(workspace.owner_dialog(owner).is_some());
        assert!(
            workspace
                .logfile_key(owner, &Key::Named(Named::Tab), Modifiers::empty())
                .is_none()
        );
        let _ = workspace.key(
            owner,
            Key::Named(Named::Escape),
            Location::Standard,
            Modifiers::empty(),
            None,
        );
        assert!(workspace.logfiles.contains(manager));
        let quick = workspace.quick_connect_for_owner(owner).unwrap();
        let _ = workspace.close_quick_connect(quick);

        let _ = workspace.key(
            owner,
            Key::Named(Named::Escape),
            Location::Standard,
            Modifiers::empty(),
            None,
        );
        assert!(!workspace.logfiles.contains(manager));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn native_find_targets_the_current_logfile_without_falling_back_through_prompts() {
        use iced::futures::{StreamExt, executor::block_on};
        use iced_runtime::{Action, task};

        fn widget_effects(task: Task<Desktop>) -> usize {
            let Some(stream) = task::into_stream(task) else {
                return 0;
            };
            let actions = block_on(stream.collect::<Vec<_>>());
            assert!(
                actions
                    .iter()
                    .all(|action| matches!(action, Action::Widget(_)))
            );
            actions.len()
        }

        let fixture = Fixture::new();
        let paths = fixture.two_logs();
        let report = catalog::scan(&fixture.0, || false).unwrap();
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        workspace.add_tab(owner, crate::session::SessionId(987));
        for hosted in [false, true] {
            workspace.window_settings.open_tool_windows_as_tabs = hosted;
            let manager = window::Id::unique();
            workspace.logfiles.0.insert(manager, Window::manager());
            if hosted {
                let _ = workspace.host_tool(owner, Kind::LogfileManager, manager);
            }
            let _ = workspace.update_logfile(manager, Message::Scanned(Ok(report.clone())));
            let focused = if hosted { owner } else { manager };
            let _ = workspace.update(Desktop::Window(focused, window::Event::Focused));
            assert_eq!(
                widget_effects(workspace.native_menu(super::super::chrome::Action::Find as u16)),
                1
            );
            assert_eq!(workspace.native_logfile_find_enabled(focused), Some(true));
            let _ = workspace.update_logfile(manager, Message::AddFolder);
            assert_eq!(
                widget_effects(workspace.native_menu(super::super::chrome::Action::Find as u16)),
                0
            );
            assert!(matches!(
                workspace.logfiles.0[&manager].escape_action(),
                Message::Dismiss
            ));
            assert_eq!(workspace.native_logfile_find_enabled(focused), Some(false));
            let _ = workspace.update_logfile(manager, Message::Dismiss);
            if hosted {
                let _ = workspace.update(Desktop::Ssh(
                    crate::workspace::ssh_access::Message::Show(owner, None),
                ));
                assert!(workspace.windows[&owner].pending_ssh.is_some());
                assert_eq!(
                    widget_effects(
                        workspace.native_menu(super::super::chrome::Action::Find as u16)
                    ),
                    0
                );
                assert!(workspace.windows[&owner].pending_ssh.is_some());
                let _ = workspace.key(
                    owner,
                    iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                    iced::keyboard::Location::Standard,
                    Modifiers::empty(),
                    None,
                );
                assert!(workspace.windows[&owner].pending_ssh.is_none());
            }
            let _ = workspace.update_logfile(manager, Message::Select(paths[0].clone()));
            let viewer = window::Id::unique();
            let tool = workspace.logfiles.0[&manager]
                .viewer_for_selection()
                .unwrap();
            workspace.logfiles.0.insert(viewer, tool);
            if hosted {
                let _ = workspace.host_tool(owner, Kind::LogfileViewer, viewer);
            }
            let focused = if hosted { owner } else { viewer };
            let _ = workspace.update(Desktop::Window(focused, window::Event::Focused));
            assert_eq!(
                widget_effects(workspace.native_menu(super::super::chrome::Action::Find as u16)),
                1
            );
            let _ = workspace.logfiles.0.get_mut(&viewer).unwrap().initialize();
            assert_eq!(workspace.native_logfile_find_enabled(focused), Some(false));
            assert_eq!(
                widget_effects(workspace.native_menu(super::super::chrome::Action::Find as u16)),
                0
            );
            assert!(workspace.logfiles.0[&viewer].busy());
        }
        assert_eq!(std::fs::read(&paths[0]).unwrap(), b"first logfile\n");
        assert_eq!(std::fs::read(&paths[1]).unwrap(), b"second logfile\n");
    }

    #[test]
    fn hosted_logfile_viewers_follow_the_manager_and_dedupe_by_path() {
        let fixture = Fixture::new();
        let [first, second] = fixture.two_logs();
        let report = catalog::scan(&fixture.0, || false).unwrap();
        assert_eq!(report.entries.len(), 2);
        let mut workspace = Workspace::default();
        let (source, _) = workspace.open_window(false);
        let (destination, _) = workspace.open_window(false);
        workspace.window_settings.open_tool_windows_as_tabs = true;

        // Supply the actual fixture catalog through the scan completion message
        // so test setup never opens the desktop user's profile.
        let manager = window::Id::unique();
        let _ = workspace.host_tool(source, Kind::LogfileManager, manager);
        let manager_tab = workspace.windows[&source].active_tab_id().unwrap();
        workspace.logfiles.0.insert(manager, Window::manager());
        let _ = workspace.update(Desktop::Logfile(manager, Message::Scanned(Ok(report))));
        let view = |workspace: &mut Workspace, path: &Path| {
            let _ = workspace.update(Desktop::Logfile(manager, Message::Select(path.to_owned())));
            let _ = workspace.update(Desktop::Logfile(manager, Message::View));
        };

        view(&mut workspace, &first);
        let original = active_viewer(&workspace, source, &first);
        let _ = workspace.update(Desktop::SelectTab(source, manager_tab));
        let _ = workspace.update(Desktop::Transfer {
            from: source,
            to: Some(destination),
            tab: manager_tab,
        });
        assert_eq!(workspace.hosted_tool_owner(manager), Some(destination));
        view(&mut workspace, &first);
        let moved_owner_viewer = active_viewer(&workspace, destination, &first);
        assert_ne!(moved_owner_viewer, original);
        assert_eq!(workspace.hosted_tool_owner(original), Some(source));

        view(&mut workspace, &second);
        let other = active_viewer(&workspace, destination, &second);
        assert_ne!(other, moved_owner_viewer);
        view(&mut workspace, &first);
        assert_eq!(
            active_viewer(&workspace, destination, &first),
            moved_owner_viewer
        );
        assert_eq!(workspace.hosted_tools_in(source).len(), 1);
        assert_eq!(workspace.hosted_tools_in(destination).len(), 3);
    }

    #[test]
    fn native_logfile_viewers_dedupe_within_their_modeless_owner() {
        use iced::futures::{StreamExt, executor::block_on, future::ready};
        use iced_runtime::{Action as RuntimeAction, task, window::Action as WindowAction};

        let fixture = Fixture::new();
        let [path, _] = fixture.two_logs();
        let report = catalog::scan(&fixture.0, || false).unwrap();
        let mut workspace = Workspace::default();
        workspace.window_settings.open_tool_windows_as_tabs = false;
        let (first, _) = workspace.open_window(false);
        let (second, _) = workspace.open_window(false);
        let [
            (first_manager, first_viewer),
            (second_manager, second_viewer),
        ] = [first, second].map(|owner| {
            let _ = workspace.open_logfiles(owner);
            let (manager, _) = workspace.native_logfiles_for_owner(owner).next().unwrap();
            assert!(workspace.owner_dialog(owner).is_none());
            let _ = workspace.update_logfile(manager, Message::Scanned(Ok(report.clone())));
            let _ = workspace.update_logfile(manager, Message::Select(path.clone()));
            let _ = workspace.update_logfile(manager, Message::View);
            let viewer = workspace
                .native_logfiles_for_owner(owner)
                .find_map(|(id, tool)| (tool.viewer_path() == Some(path.as_path())).then_some(id))
                .unwrap();
            (manager, viewer)
        });
        assert_ne!(first_manager, second_manager);
        assert_ne!(first_viewer, second_viewer);

        for (focus, expected, origin) in [
            (workspace.open_logfiles(first), first_manager, first),
            (
                workspace.update_logfile(first_manager, Message::View),
                first_viewer,
                first_manager,
            ),
        ] {
            let mut actions = task::into_stream(focus).unwrap();
            assert!(matches!(
                block_on(actions.next()),
                Some(RuntimeAction::Window(WindowAction::Minimize(id, false))) if id == expected
            ));
            assert!(matches!(
                block_on(actions.next()),
                Some(RuntimeAction::Window(WindowAction::GainFocusFrom { target, source }))
                    if target == expected && source == origin
            ));
        }
        assert_eq!(workspace.native_logfiles_for_owner(first).count(), 2);

        let close = workspace.update(Desktop::Window(first, window::Event::CloseRequested));
        let closed: Vec<_> = block_on(
            task::into_stream(close)
                .unwrap()
                .filter_map(|action| {
                    ready(match action {
                        RuntimeAction::Window(WindowAction::Close(id)) => Some(id),
                        _ => None,
                    })
                })
                .collect(),
        );
        assert_eq!(closed.len(), 3);
        assert!(closed[..2].contains(&first_manager) && closed[..2].contains(&first_viewer));
        assert_eq!(closed[2], first);
        assert!(!workspace.logfiles.contains(first_manager));
        assert!(!workspace.logfiles.contains(first_viewer));
        assert!(workspace.logfiles.contains(second_manager));
        assert!(workspace.logfiles.contains(second_viewer));

        let _ = workspace.finish_owned_dialog_open(second_viewer, second, None);
        let close = workspace.update_logfile(second_viewer, Message::Close);
        let mut actions = task::into_stream(close).unwrap();
        #[cfg(any(target_os = "windows", target_os = "macos"))]
        assert!(matches!(
            block_on(actions.next()),
            Some(RuntimeAction::Window(WindowAction::Run(id, _))) if id == second_viewer
        ));
        assert!(matches!(
            block_on(actions.next()),
            Some(RuntimeAction::Window(WindowAction::Close(id))) if id == second_viewer
        ));
        assert!(matches!(
            block_on(actions.next()),
            Some(RuntimeAction::Window(WindowAction::GainFocus(id))) if id == second
        ));
    }

    #[test]
    fn logfile_badges_draft_guards_tab_owner_native_window_and_quit_close() {
        use crate::logfile_window::BadgeMessage;

        let fixture = Fixture::new();
        let [path, _] = fixture.two_logs();
        let entry = crate::logfile_window::catalog::scan(&fixture.0, || false)
            .unwrap()
            .entries
            .into_iter()
            .find(|entry| entry.path == path)
            .unwrap();
        for scope in [
            "tab",
            "owner",
            "native",
            "native-owner",
            "quit-hosted",
            "quit-native",
        ] {
            let mut workspace = Workspace::default();
            let (owner, _) = workspace.open_window(false);
            let id = if scope == "native-owner" {
                workspace.window_settings.open_tool_windows_as_tabs = false;
                let _ = workspace.open_logfiles(owner);
                workspace.native_logfiles_for_owner(owner).next().unwrap().0
            } else {
                window::Id::unique()
            };
            let hosted = matches!(scope, "tab" | "owner" | "quit-hosted");
            if hosted {
                let _ = workspace.host_tool(owner, Kind::LogfileManager, id);
            }
            let mut manager = Window::manager();
            manager
                .open_badge_editor_for_test(&fixture.0, &entry)
                .unwrap();
            assert!(!manager.badge_dirty());
            workspace.logfiles.0.insert(id, manager);
            let _ =
                workspace.update_logfile(id, Message::Badge(BadgeMessage::Name("Draft".into())));
            assert!(workspace.logfile_badge_dirty(id));

            let _ = match scope {
                "tab" => workspace.request_hosted_tool_close(id),
                "owner" | "native-owner" => workspace.close_window(owner),
                "native" => workspace.close_window(id),
                _ => workspace.quit(),
            };
            let token = workspace.logfiles.0[&id].badge_close_token().expect(scope);
            if scope == "tab" {
                use iced::futures::{StreamExt, executor::block_on};
                use iced::keyboard::{Key, Location, key::Named};
                use iced_runtime::{Action, task};
                let focus = workspace.key(
                    owner,
                    Key::Named(Named::Tab),
                    Location::Standard,
                    Modifiers::empty(),
                    None,
                );
                let mut effects =
                    task::into_stream(focus).expect("hosted close review receives Tab");
                assert!(matches!(block_on(effects.next()), Some(Action::Widget(_))));
                assert_eq!(workspace.logfiles.0[&id].badge_close_token(), Some(token));
            }
            let _ = workspace.update_logfile(id, Message::BadgeClose(token.wrapping_add(1), true));
            assert_eq!(workspace.logfiles.0[&id].badge_close_token(), Some(token));
            let _ = if hosted {
                workspace.dismiss_hosted_logfile(id)
            } else {
                workspace.escape_logfile_window(id).unwrap()
            };
            assert_eq!(workspace.logfiles.0[&id].badge_close_token(), None);
            assert!(workspace.logfile_badge_dirty(id));
            assert!(workspace.windows.contains_key(&owner));

            let _ = workspace.update_logfile(id, Message::Dismiss);
            assert!(!workspace.logfile_badge_editor_open(id));
            assert!(workspace.logfiles.contains(id));

            if matches!(scope, "tab" | "native" | "native-owner") {
                workspace
                    .logfiles
                    .0
                    .get_mut(&id)
                    .unwrap()
                    .open_badge_editor_for_test(&fixture.0, &entry)
                    .unwrap();
                let _ = workspace.update_logfile(
                    id,
                    Message::Badge(BadgeMessage::Name("Discard this draft".into())),
                );
                let _ = match scope {
                    "tab" => workspace.request_hosted_tool_close(id),
                    "native-owner" => workspace.close_window(owner),
                    _ => workspace.close_window(id),
                };
                let token = workspace.logfiles.0[&id].badge_close_token().unwrap();
                let _ = workspace.update_logfile(id, Message::BadgeClose(token, true));
                assert!(!workspace.logfiles.contains(id));
                if scope == "native-owner" {
                    assert!(!workspace.windows.contains_key(&owner));
                }
            }
        }
    }
}
