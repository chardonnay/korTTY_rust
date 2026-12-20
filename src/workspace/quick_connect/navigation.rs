use super::{Desktop, Dialog};
use iced::{
    Task,
    advanced::widget::operation::{focusable, scope},
};

impl Dialog {
    pub(super) fn navigate(&self, backwards: bool) -> Task<Desktop> {
        let action = if backwards {
            iced_runtime::Action::widget(scope(
                self.focus_scope.clone(),
                focusable::focus_previous(),
            ))
        } else {
            iced_runtime::Action::widget(scope(self.focus_scope.clone(), focusable::focus_next()))
        };
        iced_runtime::task::effect(action).chain(self.reveal_focus())
    }

    pub(super) fn focus_widget(&self, field: iced::widget::Id) -> Task<Desktop> {
        iced::widget::operation::focus(field).chain(self.reveal_focus())
    }

    pub(super) fn reveal_saved_match(&self) -> Task<Desktop> {
        crate::settings_search::scroll_to_row(
            self.saved_results.clone(),
            self.saved_result_row.clone(),
        )
    }

    pub(super) fn reveal_group(&self) -> Task<Desktop> {
        crate::workspace::dialog_design::scroll::reveal_row(
            self.form_scroll.clone(),
            self.group_row.clone(),
        )
    }

    fn reveal_focus(&self) -> Task<Desktop> {
        if self.group_tab {
            return Task::none();
        }
        crate::workspace::dialog_design::scroll::reveal_focused(
            self.focus_scope.clone(),
            self.form_scroll.clone(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::super::view::Control;
    use super::super::{GroupMove, Message, Protocol, Workspace, local};
    use super::*;
    use crate::connection_store::{LocalProfile, Store};
    use crate::settings_search::test_input;
    use iced::{
        Font, Renderer, Size,
        keyboard::{Key, key::Named},
    };
    use iced_runtime::{UserInterface, user_interface::Cache};

    #[test]
    fn quick_connect_keeps_serial_input_and_validation_scoped_to_its_protocol() {
        use iced::advanced::widget::{Id, Operation, operation::TextInput};

        struct FindInput<'a> {
            id: &'a Id,
            found: bool,
        }

        impl Operation for FindInput<'_> {
            fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
                visit(self);
            }

            fn text_input(&mut self, id: Option<&Id>, _: iced::Rectangle, _: &mut dyn TextInput) {
                self.found |= id == Some(self.id);
            }
        }

        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.show_quick_connect(owner);
        let id = workspace.quick_connect_for_owner(owner).unwrap();
        let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());

        for protocol in [
            Protocol::Ssh,
            Protocol::Serial,
            Protocol::Local,
            Protocol::Telnet,
            Protocol::Serial,
        ] {
            let _ = workspace.update_quick_connect(id, Message::Protocol(protocol));
            let serial = &workspace.quick_connect.as_ref().unwrap().serial;
            let mut probe = FindInput {
                id: serial.device_field(),
                found: false,
            };
            let mut ui = UserInterface::build(
                workspace.quick_connect_view(id).unwrap(),
                Size::new(720.0, 420.0),
                Cache::default(),
                &mut renderer,
            );
            ui.operate(&renderer, &mut probe);
            assert_eq!(probe.found, protocol == Protocol::Serial, "{protocol:?}");
        }

        let device = if cfg!(windows) {
            "COM7"
        } else {
            "/dev/test-serial"
        };
        for message in [
            Message::Serial(crate::serial_dialog::Message::Device(device.into())),
            Message::Serial(crate::serial_dialog::Message::Baud("0".into())),
            Message::Protocol(Protocol::Local),
        ] {
            let _ = workspace.update_quick_connect(id, message);
        }
        assert!(workspace.quick_connect.as_ref().unwrap().can_connect());
        let _ = workspace.update_quick_connect(id, Message::Protocol(Protocol::Serial));
        let _ = workspace.update_quick_connect(id, Message::Connect);
        let dialog = workspace.quick_connect.as_ref().unwrap();
        assert!(!dialog.can_connect());
        let _ = workspace.update_quick_connect(
            id,
            Message::Serial(crate::serial_dialog::Message::Baud("19200".into())),
        );
        let (settings, _) = workspace
            .quick_connect
            .as_ref()
            .unwrap()
            .serial
            .validated()
            .unwrap();
        assert_eq!(settings.device, std::path::Path::new(device));
        assert_eq!(settings.settings.baud_rate, 19200);
    }

    #[test]
    fn quick_telnet_keyboard_reaches_the_port_and_validates_before_connecting() {
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.show_quick_connect(owner);
        let id = workspace.quick_connect_for_owner(owner).unwrap();
        let _ = workspace.update_quick_connect(id, Message::Protocol(Protocol::Telnet));

        let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
        for port in ["0", "2323"] {
            let _ = workspace.update_quick_connect(id, Message::TelnetHost("127.0.0.1".into()));
            let _ = workspace.update_quick_connect(id, Message::TelnetPort(port.into()));
            let dialog = workspace.quick_connect.as_ref().unwrap();
            let mut interface = UserInterface::build(
                workspace.quick_connect_view(id).unwrap(),
                Size::new(620.0, 360.0),
                Cache::default(),
                &mut renderer,
            );
            test_input::apply(
                &mut interface,
                &renderer,
                dialog.focus_widget(Control::TelnetHost.widget()),
            );
            let tab =
                test_input::press(&mut interface, &mut renderer, Key::Named(Named::Tab), None);
            assert!(matches!(
                tab.as_slice(),
                [Desktop::QuickConnect(_, Message::Navigate(false))]
            ));
            test_input::apply(&mut interface, &renderer, dialog.navigate(false));
            let step = test_input::press(
                &mut interface,
                &mut renderer,
                Key::Named(Named::ArrowUp),
                None,
            );
            if port == "2323" {
                assert!(matches!(
                    step.as_slice(),
                    [Desktop::QuickConnect(_, Message::TelnetPort(value))] if value == "2324"
                ));
            } else {
                assert!(step.is_empty());
            }
            let typed = test_input::press(
                &mut interface,
                &mut renderer,
                Key::Character("1".into()),
                Some("1"),
            );
            assert!(matches!(
                typed.as_slice(),
                [Desktop::QuickConnect(_, Message::TelnetPort(_))]
            ));
            let (statuses, submit) = test_input::press_with_status(
                &mut interface,
                &mut renderer,
                Key::Named(Named::Enter),
                None,
            );
            if port == "2323" {
                assert_eq!(statuses, [iced::event::Status::Captured]);
                assert!(matches!(
                    submit.as_slice(),
                    [Desktop::QuickConnect(_, Message::Connect)]
                ));
            } else {
                assert_eq!(statuses, [iced::event::Status::Ignored]);
                assert!(submit.is_empty());
            }
        }
    }

    fn save_group_member(store: &mut Store, group: &str) -> u64 {
        store.create_group(None, group).unwrap();
        store
            .save_local_in_group(
                LocalProfile {
                    id: 0,
                    name: format!("{group} shell"),
                    shell: Default::default(),
                    command: None,
                    working_directory: None,
                    isolation: Default::default(),
                    shell_integration: false,
                    emulation: "xterm-256color".into(),
                    terminal_effect: None,
                    terminal: Default::default(),
                },
                Some(group),
            )
            .unwrap()
    }

    #[test]
    fn saved_search_appears_only_when_profiles_exist_and_remains_for_unmatched_queries() {
        use iced::advanced::widget::{Id, Operation, operation::TextInput};

        struct FindSearch(bool);
        impl Operation for FindSearch {
            fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
                visit(self);
            }

            fn text_input(&mut self, id: Option<&Id>, _: iced::Rectangle, _: &mut dyn TextInput) {
                self.0 |= id == Some(&Control::SavedSearch.widget());
            }
        }

        let fixture = crate::snippets::tests::Profile::new();
        let mut store = Store::open(fixture.0.join("connections.json")).unwrap();
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.show_quick_connect(owner);
        let id = workspace.quick_connect_for_owner(owner).unwrap();
        let _ = workspace.update_quick_connect(id, Message::Loaded(Ok(store.clone())));
        let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
        let search_visible = |workspace: &Workspace, renderer: &mut Renderer| {
            let mut probe = FindSearch(false);
            UserInterface::build(
                workspace.quick_connect_view(id).unwrap(),
                Size::new(700.0, 400.0),
                Cache::default(),
                renderer,
            )
            .operate(renderer, &mut probe);
            probe.0
        };
        assert!(!search_visible(&workspace, &mut renderer));

        let saved = save_group_member(&mut store, "Atlas");
        workspace.refresh_quick_connect(&store);
        assert!(search_visible(&workspace, &mut renderer));
        let _ = workspace.update_quick_connect(id, Message::Query("unmatched".into()));
        assert!(
            workspace
                .quick_connect
                .as_ref()
                .unwrap()
                .saved_choices()
                .is_empty()
        );
        assert!(search_visible(&workspace, &mut renderer));

        store.delete(saved).unwrap();
        workspace.refresh_quick_connect(&store);
        assert!(!search_visible(&workspace, &mut renderer));
    }

    #[test]
    fn group_keyboard_has_one_tab_stop_and_leaves_startup_to_the_footer() {
        use iced::advanced::widget::{Operation, operation::Scrollable};
        use iced::{Rectangle, Vector};

        struct GroupScroll<'a>(&'a iced::widget::Id, f32);
        impl Operation for GroupScroll<'_> {
            fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
                visit(self);
            }

            fn scrollable(
                &mut self,
                id: Option<&iced::widget::Id>,
                _: Rectangle,
                _: Rectangle,
                translation: Vector,
                _: &mut dyn Scrollable,
            ) {
                if id == Some(self.0) {
                    self.1 = translation.y;
                }
            }
        }

        let fixture = crate::snippets::tests::Profile::new();
        let mut store = Store::open(fixture.0.join("connections.json")).unwrap();
        save_group_member(&mut store, "Atlas");
        store.create_group(None, "Empty").unwrap();
        save_group_member(&mut store, "West");
        for number in 1..16 {
            save_group_member(&mut store, &format!("X-ray {number:02}"));
        }
        let last = save_group_member(&mut store, "Zenith");

        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.show_quick_connect(owner);
        let id = workspace.quick_connect_for_owner(owner).unwrap();
        let _ = workspace.update_quick_connect(id, Message::Loaded(Ok(store.clone())));
        let focus = workspace.update_quick_connect(id, Message::GroupTab(true));
        let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
        let mut ui = UserInterface::build(
            workspace.quick_connect_view(id).unwrap(),
            Size::new(700.0, 400.0),
            Cache::default(),
            &mut renderer,
        );
        test_input::apply(&mut ui, &renderer, focus);
        for key in [Named::Enter, Named::Space] {
            assert!(test_input::press(&mut ui, &mut renderer, Key::Named(key), None).is_empty());
        }
        drop(ui);
        assert!(!workspace.quick_connect.as_ref().unwrap().can_connect());

        for (key, selected) in [
            (Named::ArrowDown, "Atlas"),
            (Named::ArrowDown, "West"),
            (Named::End, "Zenith"),
            (Named::ArrowDown, "Zenith"),
            (Named::Home, "Atlas"),
            (Named::ArrowUp, "Atlas"),
            (Named::End, "Zenith"),
        ] {
            let dialog = workspace.quick_connect.as_ref().unwrap();
            let mut ui = UserInterface::build(
                workspace.quick_connect_view(id).unwrap(),
                Size::new(700.0, 400.0),
                Cache::default(),
                &mut renderer,
            );
            test_input::apply(
                &mut ui,
                &renderer,
                dialog.focus_widget(dialog.group_list.clone()),
            );
            let messages = test_input::press(&mut ui, &mut renderer, Key::Named(key), None);
            let [Desktop::QuickConnect(target, Message::MoveGroup(movement))] = messages.as_slice()
            else {
                panic!("expected one group movement")
            };
            assert_eq!(*target, id);
            drop(ui);
            let _ = workspace.update_quick_connect(id, Message::MoveGroup(*movement));
            assert_eq!(
                workspace.quick_connect.as_ref().unwrap().group.as_deref(),
                Some(selected)
            );
        }

        let dialog = workspace.quick_connect.as_ref().unwrap();
        {
            let mut ui = UserInterface::build(
                workspace.quick_connect_view(id).unwrap(),
                Size::new(700.0, 400.0),
                Cache::default(),
                &mut renderer,
            );
            test_input::apply(
                &mut ui,
                &renderer,
                dialog.focus_widget(dialog.group_list.clone()),
            );
            test_input::apply(&mut ui, &renderer, dialog.reveal_group());
            let mut before = GroupScroll(&dialog.form_scroll, 0.0);
            ui.operate(&renderer, &mut before);
            assert!(before.1 > 0.0);
            assert!(
                test_input::press(&mut ui, &mut renderer, Key::Named(Named::Enter), None)
                    .is_empty()
            );
            test_input::apply(&mut ui, &renderer, dialog.navigate(false));
            let mut after = GroupScroll(&dialog.form_scroll, 0.0);
            ui.operate(&renderer, &mut after);
            assert_eq!(before.1, after.1);
            assert!(matches!(
                test_input::press(&mut ui, &mut renderer, Key::Named(Named::Enter), None)
                    .as_slice(),
                [Desktop::QuickConnect(_, Message::LoadProject)]
            ));
            test_input::apply(
                &mut ui,
                &renderer,
                dialog.focus_widget(super::super::view::Control::Connect.widget()),
            );
            assert!(matches!(
                test_input::press(&mut ui, &mut renderer, Key::Named(Named::Enter), None)
                    .as_slice(),
                [Desktop::QuickConnect(_, Message::Connect)]
            ));
        }

        store.delete(last).unwrap();
        assert!(store.has_group("Zenith"));
        workspace.refresh_quick_connect(&store);
        assert!(!workspace.quick_connect.as_ref().unwrap().can_connect());
        let _ = workspace.update_quick_connect(id, Message::Group("Zenith".into()));
        assert!(workspace.quick_connect.as_ref().unwrap().group.is_none());
    }

    #[test]
    fn groups_keep_delayed_search_results_and_stale_group_actions_out_of_other_tabs() {
        let fixture = crate::snippets::tests::Profile::new();
        let mut store = Store::open(fixture.0.join("connections.json")).unwrap();
        save_group_member(&mut store, "Atlas");

        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.show_quick_connect(owner);
        let id = workspace.quick_connect_for_owner(owner).unwrap();
        for message in [
            Message::Query("Atlas".into()),
            Message::GroupTab(true),
            Message::Loaded(Ok(store)),
        ] {
            let _ = workspace.update_quick_connect(id, message);
        }
        let dialog = workspace.quick_connect.as_ref().unwrap();
        assert_eq!(dialog.query, "Atlas");
        assert_eq!(dialog.saved_choices().len(), 1);
        assert!(dialog.saved_search_selection.is_none());
        let _ = workspace.update_quick_connect(id, Message::GroupTab(false));
        let _ = workspace.update_quick_connect(id, Message::Group("Atlas".into()));
        let _ = workspace.update_quick_connect(id, Message::MoveGroup(GroupMove::First));
        let dialog = workspace.quick_connect.as_ref().unwrap();
        assert!(dialog.group.is_none());
        assert_eq!(dialog.query, "Atlas");
    }

    #[test]
    fn saved_connection_search_keeps_focus_and_only_applies_an_explicit_choice() {
        use crate::connection_store::Store;
        use crate::session_security::IsolationLevel;
        use crate::ssh_dialog::{self, LoginMessage, Password};
        use iced::advanced::widget::operation::focusable;
        use iced_runtime::{Action, task};

        let fixture = crate::snippets::tests::Profile::new();
        let mut store = Store::open(fixture.0.join("connections.json")).unwrap();
        let mut save = |name, host: &str| {
            let mut ssh = super::super::blank_ssh(
                kortty_terminal::TerminalProfile::Xterm,
                IsolationLevel::None,
            );
            ssh.update(ssh_dialog::Message::Target(LoginMessage::Host(host.into())));
            ssh.update(ssh_dialog::Message::Target(LoginMessage::Username(
                "operator".into(),
            )));
            ssh.update(ssh_dialog::Message::Target(LoginMessage::Password(
                Password::new("fixture password".into()),
            )));
            store.save(ssh.saved_draft(name).unwrap()).unwrap()
        };
        let first = save("First SSH", "first.example");
        let second = save("Second SSH", "second.example");

        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.show_quick_connect(owner);
        let id = workspace.quick_connect_for_owner(owner).unwrap();
        let _ = workspace.update_quick_connect(id, Message::Loaded(Ok(store)));
        let _ = workspace.update_quick_connect(id, Message::Query("operator@*.example".into()));
        assert_eq!(
            workspace
                .quick_connect
                .as_ref()
                .unwrap()
                .selected_profile_id(),
            None
        );

        let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
        let key = |workspace: &Workspace, renderer: &mut Renderer, key| {
            let mut interface = UserInterface::build(
                workspace.quick_connect_view(id).unwrap(),
                Size::new(700.0, 400.0),
                Cache::default(),
                renderer,
            );
            test_input::apply(
                &mut interface,
                renderer,
                task::effect(Action::widget(focusable::focus(
                    super::super::view::Control::SavedSearch.widget(),
                ))),
            );
            test_input::press(&mut interface, renderer, Key::Named(key), None)
        };
        let arrow = key(&workspace, &mut renderer, Named::ArrowDown);
        assert!(matches!(
            arrow.as_slice(),
            [Desktop::QuickConnect(_, Message::SavedSearchStep(1))]
        ));
        let _ = workspace.update_quick_connect(id, Message::SavedSearchStep(1));
        let enter = key(&workspace, &mut renderer, Named::Enter);
        assert!(matches!(
            enter.as_slice(),
            [Desktop::QuickConnect(_, Message::ChooseSavedSearchResult)]
        ));
        let _ = workspace.update_quick_connect(id, Message::ChooseSavedSearchResult);
        assert_eq!(
            workspace
                .quick_connect
                .as_ref()
                .unwrap()
                .selected_profile_id(),
            Some(second)
        );

        let _ = workspace.update_quick_connect(id, Message::Query("first*".into()));
        let _ = workspace.update_quick_connect(id, Message::Select(second));
        let escape = key(&workspace, &mut renderer, Named::Escape);
        assert!(matches!(
            escape.as_slice(),
            [Desktop::QuickConnect(_, Message::DismissSavedSearch)]
        ));
        let _ = workspace.update_quick_connect(id, Message::DismissSavedSearch);
        let dialog = workspace.quick_connect.as_ref().unwrap();
        assert_eq!(dialog.saved_search_selection, None);
        assert_eq!(dialog.selected_profile_id(), Some(second));
        assert_eq!(dialog.saved_choices()[0].id, first);
    }

    #[test]
    fn quick_connect_native_controls_follow_the_active_protocol_and_protect_the_password() {
        use iced_runtime::accessibility::{Action, Role, Snapshot};

        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.show_quick_connect(owner);
        let id = workspace.quick_connect_for_owner(owner).unwrap();
        let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
        let mut snapshot = |workspace: &Workspace| {
            let mut ui = UserInterface::build(
                workspace.quick_connect_view(id).unwrap(),
                Size::new(720.0, 420.0),
                Cache::default(),
                &mut renderer,
            );
            let mut probe = Snapshot::default();
            ui.operate(&renderer, &mut probe);
            probe.finish("Quick Connect", 1.0)
        };
        let node = |tree: &iced_runtime::accessibility::TreeUpdate, label, role| {
            tree.nodes
                .iter()
                .find(|(_, node)| node.label() == Some(label) && node.role() == role)
                .unwrap()
                .1
                .clone()
        };
        let ssh = snapshot(&workspace);
        assert!(node(&ssh, "Protocol", Role::ComboBox).supports_action(Action::Click));
        assert!(node(&ssh, "Host", Role::TextInput).supports_action(Action::SetValue));
        assert_eq!(
            node(&ssh, "Port", Role::SpinButton).numeric_value(),
            Some(22.0)
        );
        assert!(node(&ssh, "Connect", Role::Button).is_disabled());
        let password = node(&ssh, "SSH password", Role::PasswordInput);
        assert!(password.value().is_none());
        assert!(password.supports_action(Action::Focus));
        assert!(!password.supports_action(Action::SetValue));

        let _ = workspace.update_quick_connect(id, Message::Protocol(Protocol::Local));
        let local = snapshot(&workspace);
        let host = node(&local, "Host", Role::TextInput);
        assert!(host.is_disabled() && !host.supports_action(Action::SetValue));
        assert!(node(&local, "SSH password", Role::PasswordInput).is_disabled());
        assert!(node(&local, "Connect", Role::Button).supports_action(Action::Click));
    }

    #[test]
    fn quick_connect_group_options_report_selection_under_the_connection_list() {
        use crate::connection_store::{SerialProfile, Store};
        use crate::session::SerialConnection;
        use crate::snippets::tests::Profile;
        use iced_runtime::accessibility::{Action, Role, Snapshot};
        use kortty_terminal::TerminalProfile;

        let fixture = Profile::new();
        let mut store = Store::open(fixture.0.join("connections.json")).unwrap();
        let group = store.create_group(None, "Example group").unwrap();
        let connection = SerialConnection {
            device: if cfg!(windows) {
                "COM7"
            } else {
                "/dev/example"
            }
            .into(),
            ..SerialConnection::default()
        };
        store
            .save_serial_in_group(
                SerialProfile::new("Example route", connection, TerminalProfile::Vt220),
                Some(&group),
            )
            .unwrap();

        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.show_quick_connect(owner);
        let id = workspace.quick_connect_for_owner(owner).unwrap();
        let _ = workspace.update_quick_connect(id, Message::Loaded(Ok(store)));
        let _ = workspace.update_quick_connect(id, Message::GroupTab(true));

        let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
        let mut group_control = |workspace: &Workspace, selected: bool| {
            let mut ui = UserInterface::build(
                workspace.quick_connect_view(id).unwrap(),
                Size::new(720.0, 420.0),
                Cache::default(),
                &mut renderer,
            );
            let mut probe = Snapshot::default();
            ui.operate(&renderer, &mut probe);
            let tree = probe.finish("Quick Connect", 1.0);
            let (group_id, row) = tree
                .nodes
                .iter()
                .find(|(_, node)| node.label() == Some("Example group (1 connection)"))
                .unwrap();
            let (_, list) = tree
                .nodes
                .iter()
                .find(|(_, node)| node.role() == Role::ListBox)
                .unwrap();
            let (_, submit) = tree
                .nodes
                .iter()
                .find(|(_, node)| node.label() == Some("Open Group") && node.role() == Role::Button)
                .unwrap();

            assert_eq!(row.role(), Role::ListBoxOption);
            assert_eq!(row.is_selected(), Some(selected));
            assert!(row.supports_action(Action::Click));
            assert!(list.children().contains(group_id));
            assert_eq!(submit.is_disabled(), !selected);
            *group_id
        };
        let row = group_control(&workspace, false);
        let _ = workspace.update_quick_connect(id, Message::Group(group));
        assert_eq!(group_control(&workspace, true), row);
    }

    #[test]
    fn quick_local_keyboard_focuses_the_custom_command_and_reaches_add_argument() {
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.show_quick_connect(owner);
        let id = workspace.quick_connect_for_owner(owner).unwrap();
        for message in [
            Message::Protocol(Protocol::Local),
            Message::Local(local::Edit::SelectShell(None)),
        ] {
            let _ = workspace.update_quick_connect(id, message);
        }
        let dialog = workspace.quick_connect.as_ref().unwrap();
        let field = dialog
            .local
            .edited_focus(&local::Edit::SelectShell(None))
            .unwrap();
        let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
        let mut interface = UserInterface::build(
            workspace.quick_connect_view(id).unwrap(),
            Size::new(720.0, 420.0),
            Cache::default(),
            &mut renderer,
        );
        test_input::apply(&mut interface, &renderer, dialog.focus_widget(field));
        let typed = test_input::press(
            &mut interface,
            &mut renderer,
            Key::Character("x".into()),
            Some("x"),
        );
        assert!(
            matches!(typed.as_slice(), [Desktop::QuickConnect(_,Message::Local(local::Edit::Program(value)))] if value == "x")
        );
        let tab = test_input::press(&mut interface, &mut renderer, Key::Named(Named::Tab), None);
        assert!(matches!(
            tab.as_slice(),
            [Desktop::QuickConnect(_, Message::Navigate(false))]
        ));
        test_input::apply(&mut interface, &renderer, dialog.navigate(false));
        let enter = test_input::press(
            &mut interface,
            &mut renderer,
            Key::Named(Named::Enter),
            None,
        );
        assert!(matches!(
            enter.as_slice(),
            [Desktop::QuickConnect(
                _,
                Message::Local(local::Edit::AddArgument)
            )]
        ));
    }
}
