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

    fn reveal_focus(&self) -> Task<Desktop> {
        crate::workspace::dialog_design::scroll::reveal_focused(
            self.focus_scope.clone(),
            self.form_scroll.clone(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Message, Protocol, Workspace, local};
    use super::*;
    use crate::settings_search::test_input;
    use iced::{
        Font, Renderer, Size,
        keyboard::{Key, key::Named},
    };
    use iced_runtime::{UserInterface, user_interface::Cache};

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
