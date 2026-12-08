use super::*;
use crate::connection_window::navigation::PromptAction;
use iced::advanced::{clipboard, widget::Operation, widget::operation};
use iced::futures::{StreamExt as _, executor::block_on};
use iced::keyboard::{Event, Key, Location, Modifiers, key::Named};
use iced::widget::Id;
use iced::{Font, Rectangle, Renderer, Size, Vector};
use iced_runtime::accessibility::MENU_OPTION_ROLE;
use iced_runtime::{Action, UserInterface, task, user_interface::Cache};

#[derive(Default)]
struct Probe {
    controls: Vec<(Option<Id>, bool)>,
    scrolls: Vec<(Id, Vector)>,
    containers: Vec<Id>,
}
impl Operation for Probe {
    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
        visit(self);
    }
    fn container(&mut self, id: Option<&Id>, _: Rectangle) {
        if let Some(id) = id {
            self.containers.push(id.clone());
        }
    }
    fn focusable(&mut self, id: Option<&Id>, _: Rectangle, state: &mut dyn operation::Focusable) {
        self.controls.push((id.cloned(), state.is_focused()));
    }
    fn scrollable(
        &mut self,
        id: Option<&Id>,
        _: Rectangle,
        _: Rectangle,
        offset: Vector,
        _: &mut dyn operation::Scrollable,
    ) {
        if let Some(id) = id {
            self.scrolls.push((id.clone(), offset));
        }
    }
}

struct Ui {
    renderer: Renderer,
    cache: Cache,
    themes: crate::terminal_theme::Themes,
    size: Size,
    incognito_allowed: bool,
}
impl Ui {
    fn new() -> Self {
        Self {
            renderer: Renderer::new(Font::DEFAULT, 16.0.into()),
            cache: Cache::default(),
            themes: Default::default(),
            size: Size::new(640.0, 430.0),
            incognito_allowed: true,
        }
    }
    fn operate(&mut self, window: &ConnectionWindow, op: &mut dyn Operation) {
        let mut ui = UserInterface::build(
            keyboard_editor_view_with_incognito(window, &self.themes, &[], self.incognito_allowed),
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        ui.operate(&self.renderer, op);
        self.cache = ui.into_cache();
    }

    fn apply(&mut self, window: &ConnectionWindow, task: Task<Message>) {
        let Some(mut stream) = task::into_stream(task) else {
            return;
        };
        while let Some(effect) = block_on(stream.next()) {
            if let Action::Output(Message::FocusPrompt(token)) = effect {
                self.apply(window, window.prompt_focus(&token));
                continue;
            }
            let Action::Widget(mut op) = effect else {
                panic!("editor focus started external work");
            };
            loop {
                self.operate(window, op.as_mut());
                let operation::Outcome::Chain(next) = op.finish() else {
                    break;
                };
                op = next;
            }
        }
    }
    fn update(&mut self, window: &mut ConnectionWindow, message: Message) {
        let task = window.update(message);
        self.apply(window, task);
    }
    fn probe(&mut self, window: &ConnectionWindow) -> Probe {
        let mut probe = Probe::default();
        self.operate(window, &mut probe);
        probe
    }
    fn focused(&mut self, window: &ConnectionWindow) -> (usize, Option<Id>) {
        let probe = self.probe(window);
        let rows: Vec<_> = probe
            .controls
            .into_iter()
            .enumerate()
            .filter(|(_, (_, focused))| *focused)
            .collect();
        assert_eq!(rows.len(), 1);
        (rows[0].0, rows[0].1.0.clone())
    }
    fn key(
        &mut self,
        window: &ConnectionWindow,
        key: Key,
        modifiers: Modifiers,
        repeat: bool,
        text: Option<&str>,
    ) -> Vec<Message> {
        self.events(
            window,
            &[
                iced::Event::Keyboard(Event::ModifiersChanged(modifiers)),
                iced::Event::Keyboard(Event::KeyPressed {
                    key: key.clone(),
                    modified_key: key,
                    physical_key: iced::keyboard::key::Physical::Unidentified(
                        iced::keyboard::key::NativeCode::Unidentified,
                    ),
                    location: Location::Standard,
                    modifiers,
                    repeat,
                    text: text.map(Into::into),
                }),
                iced::Event::Keyboard(Event::ModifiersChanged(Modifiers::empty())),
            ],
        )
    }
    fn batch(&mut self, window: &ConnectionWindow, keys: &[(Named, Modifiers)]) -> Vec<Message> {
        let events: Vec<_> = keys
            .iter()
            .flat_map(|(key, modifiers)| {
                let key = Key::Named(*key);
                [
                    iced::Event::Keyboard(Event::ModifiersChanged(*modifiers)),
                    iced::Event::Keyboard(Event::KeyPressed {
                        key: key.clone(),
                        modified_key: key.clone(),
                        physical_key: iced::keyboard::key::Physical::Unidentified(
                            iced::keyboard::key::NativeCode::Unidentified,
                        ),
                        location: Location::Standard,
                        modifiers: *modifiers,
                        repeat: false,
                        text: None,
                    }),
                    iced::Event::Keyboard(Event::KeyReleased {
                        key: key.clone(),
                        modified_key: key,
                        physical_key: iced::keyboard::key::Physical::Unidentified(
                            iced::keyboard::key::NativeCode::Unidentified,
                        ),
                        location: Location::Standard,
                        modifiers: *modifiers,
                    }),
                    iced::Event::Keyboard(Event::ModifiersChanged(Modifiers::empty())),
                ]
            })
            .collect();
        self.events(window, &events)
    }
    fn events(&mut self, window: &ConnectionWindow, events: &[iced::Event]) -> Vec<Message> {
        let mut ui = UserInterface::build(
            keyboard_editor_view_with_incognito(window, &self.themes, &[], self.incognito_allowed),
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let mut messages = Vec::new();
        ui.update(
            events,
            iced::mouse::Cursor::Unavailable,
            &mut self.renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        self.cache = ui.into_cache();
        messages
    }
    fn press(&mut self, window: &mut ConnectionWindow, key: Named, modifiers: Modifiers) {
        for message in self.key(window, Key::Named(key), modifiers, false, None) {
            self.update(window, message);
        }
    }
    fn review(&mut self, window: &mut ConnectionWindow) {
        assert!(!window.request_close());
        self.apply(window, window.queue_prompt_focus());
        assert_eq!(
            self.focused(window).1,
            Some(window.navigation.field_id("Keep editing"))
        );
    }
}

#[test]
fn geometry_reverse_tab_and_space_in_one_batch_reenable_only_the_switch() {
    use crate::connection_store::protocol::Profile as SavedProfile;
    for size in [
        Size::new(860.0, 690.0),
        Size::new(694.0, 430.0),
        Size::new(640.0, 430.0),
    ] {
        let directory = Profile::new();
        Store::open(directory.path())
            .unwrap()
            .save(connection("Stored target", ""))
            .unwrap();
        let original = fs::read(directory.path()).unwrap();
        let mut window = ConnectionWindow::open(directory.path()).unwrap();
        let _ = window.update(Message::EditSelected);
        let _ = window.update(Message::Edit(Edit::Name("Keep this draft".into())));
        let mut ui = Ui::new();
        ui.size = size;
        ui.update(
            &mut window,
            Message::Edit(Edit::Page(form::Page::WindowGeometry)),
        );
        let cancel = window.draft.as_ref().unwrap().action_id("Cancel");
        ui.operate(&window, &mut operation::focusable::focus(cancel));
        let mut messages = ui.batch(
            &window,
            &[
                (Named::Tab, Modifiers::SHIFT),
                (Named::Space, Modifiers::empty()),
            ],
        );
        assert!(
            matches!(
                messages.as_slice(),
                [Message::Edit(Edit::WindowGeometry(_))]
            ),
            "{size:?}: {messages:?}"
        );
        ui.update(&mut window, messages.remove(0));
        let SavedProfile::Ssh(draft) = window.draft.as_ref().unwrap().prepared().unwrap().selected
        else {
            panic!("expected SSH draft")
        };
        assert_eq!(draft.name, "Keep this draft");
        assert_eq!(
            draft.window_geometry,
            Some(crate::connection_store::WindowGeometry::default())
        );
        let _ = ui.focused(&window);
        assert_eq!(fs::read(directory.path()).unwrap(), original);
    }
}

#[test]
fn geometry_tab_and_enter_in_one_batch_discard_instead_of_saving() {
    for size in [
        Size::new(860.0, 690.0),
        Size::new(694.0, 430.0),
        Size::new(640.0, 430.0),
    ] {
        let directory = Profile::new();
        Store::open(directory.path())
            .unwrap()
            .save(connection("Stored target", ""))
            .unwrap();
        let original = fs::read(directory.path()).unwrap();
        let mut window = ConnectionWindow::open(directory.path()).unwrap();
        let _ = window.update(Message::EditSelected);
        let _ = window.update(Message::Edit(Edit::Name("Must be discarded".into())));
        let mut ui = Ui::new();
        ui.size = size;
        ui.update(
            &mut window,
            Message::Edit(Edit::Page(form::Page::WindowGeometry)),
        );
        let cancel = window.draft.as_ref().unwrap().action_id("Cancel");
        ui.operate(&window, &mut operation::focusable::focus(cancel));
        ui.press(&mut window, Named::Tab, Modifiers::SHIFT);
        let mut probe = iced_runtime::accessibility::Snapshot::default();
        ui.operate(&window, &mut probe);
        let tree = probe.finish("Edit connection", 1.0);
        assert!(tree.nodes.iter().any(|(id, node)| *id == tree.focus
            && node.label() == Some("Use specific window geometry for this connection")));
        let mut messages = ui.batch(
            &window,
            &[
                (Named::Tab, Modifiers::empty()),
                (Named::Enter, Modifiers::empty()),
            ],
        );
        assert!(
            matches!(messages.as_slice(), [Message::CancelEdit]),
            "{size:?}: {messages:?}"
        );
        ui.update(&mut window, messages.remove(0));
        assert!(window.draft.is_none());
        assert_eq!(fs::read(directory.path()).unwrap(), original);
    }
}

#[test]
fn connection_editor_exposes_save_rejections_as_live_text() {
    use iced_runtime::accessibility::{Action, Live, Role, Snapshot};

    let directory = Profile::new();
    let mut store = Store::open(directory.path()).unwrap();
    store.save(connection("Stored target", "")).unwrap();
    let mut window = ConnectionWindow::open(directory.path()).unwrap();
    let _ = window.update(Message::EditSelected);
    let mut ui = Ui::new();
    let rejection = "Connection store operation failed (Paste a valid unencrypted SSH private key supported by kortty.)";
    let mut probe = Snapshot::default();
    ui.operate(&window, &mut probe);
    assert!(
        probe
            .finish("Edit connection", 1.0)
            .nodes
            .iter()
            .all(|(_, node)| node.label() != Some(rejection))
    );
    window.set_notice(rejection.into());
    let mut probe = Snapshot::default();
    ui.operate(&window, &mut probe);
    let tree = probe.finish("Edit connection", 1.0);
    let (_, node) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some(rejection))
        .unwrap();
    assert_eq!(node.role(), Role::Label);
    assert_eq!(node.value(), Some(rejection));
    assert_eq!(node.live(), Some(Live::Polite));
    assert!(!node.supports_action(Action::Focus));
}

#[test]
fn native_ssh_controls_stage_edits_and_keep_login_secrets_out_of_the_tree() {
    use iced_runtime::accessibility::{
        Action, ActionData, ActionRequest, Dispatch, NativeFocus, Node, Role, Snapshot, Toggled,
        TreeId,
    };

    let directory = Profile::new();
    let mut store = Store::open(directory.path()).unwrap();
    store.save(connection("Stored target", "")).unwrap();
    let folder = store.create_group(None, "Verification folder").unwrap();
    let original = fs::read(directory.path()).unwrap();
    let mut window = ConnectionWindow::open(directory.path()).unwrap();
    let _ = window.update(Message::EditSelected);
    let mut ui = Ui::new();
    let find = |ui: &mut Ui, window: &ConnectionWindow, label: &str, role: Role| {
        let mut probe = Snapshot::default();
        ui.operate(window, &mut probe);
        let tree = probe.finish("Edit connection", 1.0);
        let (id, node) = tree
            .nodes
            .into_iter()
            .find(|(_, node)| node.label() == Some(label) && node.role() == role)
            .expect(label);
        (id, node, tree.focus)
    };
    let dispatch = |ui: &mut Ui, window: &mut ConnectionWindow, label: &str, role, action, data| {
        let (id, _, _) = find(ui, window, label, role);
        let mut dispatch = Dispatch::new(ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node: id,
            data,
        });
        ui.operate(window, &mut dispatch);
        let (matched, widget) = dispatch.finish();
        if let Some(widget) = widget {
            let mut focus: Box<dyn Operation> = Box::new(NativeFocus::new(widget));
            loop {
                ui.operate(window, focus.as_mut());
                let operation::Outcome::Chain(next) = focus.finish() else {
                    break;
                };
                focus = next;
            }
        }
        let messages = ui.events(
            window,
            &[iced::Event::Window(iced::window::Event::RedrawRequested(
                std::time::Instant::now(),
            ))],
        );
        (matched, messages)
    };
    let update = |ui: &mut Ui, window: &mut ConnectionWindow, label, role, action, data| {
        let (matched, messages) = dispatch(ui, window, label, role, action, data);
        assert!(matched, "{label}");
        assert_eq!(messages.len(), 1, "{label}");
        for message in messages {
            ui.update(window, message);
        }
    };

    let host = find(&mut ui, &window, "Host", Role::TextInput).0;
    assert!(
        dispatch(
            &mut ui,
            &mut window,
            "Host",
            Role::TextInput,
            Action::Focus,
            None
        )
        .0
    );
    assert_eq!(find(&mut ui, &window, "Host", Role::TextInput).2, host);
    update(
        &mut ui,
        &mut window,
        "Host",
        Role::TextInput,
        Action::SetValue,
        Some(ActionData::Value("staged.example\n".into())),
    );
    assert_eq!(
        find(&mut ui, &window, "Host", Role::TextInput).1.value(),
        Some("staged.example")
    );

    ui.update(
        &mut window,
        Message::Edit(Edit::Login(
            false,
            form::LoginEdit::InlinePassword(crate::ssh_dialog::Password::new(
                "temporary fixture".into(),
            )),
        )),
    );
    let password: Node = find(&mut ui, &window, "SSH password", Role::PasswordInput).1;
    assert!(
        password.value().is_none()
            && password.supports_action(Action::Focus)
            && !password.supports_action(Action::SetValue)
    );
    assert!(
        password.bounds().is_some_and(|bounds| bounds.is_empty()),
        "the password starts below the viewport"
    );
    let top = ui.probe(&window).scrolls;
    assert!(
        dispatch(
            &mut ui,
            &mut window,
            "SSH password",
            Role::PasswordInput,
            Action::Focus,
            None
        )
        .0
    );
    let (id, password, focus) = find(&mut ui, &window, "SSH password", Role::PasswordInput);
    assert_eq!(focus, id);
    assert!(
        password
            .bounds()
            .is_some_and(|bounds| bounds.height() >= 20.0)
    );
    let revealed = ui.probe(&window).scrolls;
    assert_ne!(revealed, top);
    assert!(
        dispatch(
            &mut ui,
            &mut window,
            "Discard draft",
            Role::Button,
            Action::Focus,
            None
        )
        .0
    );
    assert_eq!(ui.probe(&window).scrolls, revealed);
    assert!(
        dispatch(
            &mut ui,
            &mut window,
            "Host",
            Role::TextInput,
            Action::Focus,
            None
        )
        .0
    );
    assert!(ui.probe(&window).scrolls[0].1.y < revealed[0].1.y);
    assert!(
        find(&mut ui, &window, "Host", Role::TextInput)
            .1
            .bounds()
            .is_some_and(|bounds| bounds.height() >= 20.0)
    );
    update(
        &mut ui,
        &mut window,
        "SSH key",
        Role::RadioButton,
        Action::Click,
        None,
    );
    assert_eq!(
        find(&mut ui, &window, "SSH key", Role::RadioButton)
            .1
            .toggled(),
        Some(Toggled::True)
    );
    ui.update(
        &mut window,
        Message::Edit(Edit::Login(
            false,
            form::LoginEdit::InlinePassphrase(crate::ssh_dialog::Password::new(
                "fixture passphrase".into(),
            )),
        )),
    );
    let passphrase = find(&mut ui, &window, "SSH key passphrase", Role::PasswordInput).1;
    assert!(passphrase.value().is_none() && passphrase.supports_action(Action::Focus));
    assert!(
        find(&mut ui, &window, "SSH password", Role::PasswordInput)
            .1
            .is_disabled()
    );
    let before_disabled_focus = ui.probe(&window).scrolls;
    assert!(
        !dispatch(
            &mut ui,
            &mut window,
            "SSH password",
            Role::PasswordInput,
            Action::Focus,
            None
        )
        .0
    );
    assert_eq!(ui.probe(&window).scrolls, before_disabled_focus);

    ui.update(&mut window, Message::Edit(Edit::Page(form::Page::JumpHost)));
    let label = "Jump server port";
    assert!(
        find(&mut ui, &window, label, Role::SpinButton)
            .1
            .is_disabled()
    );
    assert!(
        !dispatch(
            &mut ui,
            &mut window,
            label,
            Role::SpinButton,
            Action::Increment,
            None
        )
        .0
    );
    update(
        &mut ui,
        &mut window,
        "Enable Jump Server / Auto-Hop",
        Role::CheckBox,
        Action::Click,
        None,
    );
    update(
        &mut ui,
        &mut window,
        label,
        Role::SpinButton,
        Action::Increment,
        None,
    );
    assert_eq!(
        find(&mut ui, &window, label, Role::SpinButton)
            .1
            .numeric_value(),
        Some(23.0)
    );
    assert!(
        dispatch(
            &mut ui,
            &mut window,
            label,
            Role::SpinButton,
            Action::SetValue,
            Some(ActionData::NumericValue(65536.0))
        )
        .1
        .is_empty()
    );
    update(
        &mut ui,
        &mut window,
        "Jump server authentication",
        Role::ComboBox,
        Action::SetValue,
        Some(ActionData::Value("Registered SSH key".into())),
    );
    let (_, empty_key, _) = find(
        &mut ui,
        &window,
        "Jump server registered SSH key",
        Role::ComboBox,
    );
    assert!(empty_key.is_disabled());
    assert_eq!(empty_key.value(), Some("Select a registered SSH key"));
    assert!(
        !dispatch(
            &mut ui,
            &mut window,
            "Jump server registered SSH key",
            Role::ComboBox,
            Action::Click,
            None
        )
        .0
    );
    ui.update(&mut window, Message::Edit(Edit::UseJump(false)));
    assert!(
        find(
            &mut ui,
            &window,
            "Jump server authentication",
            Role::ComboBox
        )
        .1
        .is_disabled()
    );

    ui.update(
        &mut window,
        Message::Edit(Edit::Page(form::Page::Connection)),
    );
    let (opened, messages) = dispatch(
        &mut ui,
        &mut window,
        "Protocol",
        Role::ComboBox,
        Action::Click,
        None,
    );
    assert!(opened && messages.is_empty());
    update(
        &mut ui,
        &mut window,
        "Local shell",
        MENU_OPTION_ROLE,
        Action::Click,
        None,
    );
    for label in ["Timeout in seconds", "Connection attempts"] {
        assert!(
            find(&mut ui, &window, label, Role::SpinButton)
                .1
                .is_disabled()
        );
        assert!(
            !dispatch(
                &mut ui,
                &mut window,
                label,
                Role::SpinButton,
                Action::Increment,
                None
            )
            .0
        );
    }
    for label in ["Stored credentials", "Stored SSH keys", "Stored passphrase"] {
        assert!(
            find(&mut ui, &window, label, Role::ComboBox)
                .1
                .is_disabled()
        );
        assert!(
            !dispatch(
                &mut ui,
                &mut window,
                label,
                Role::ComboBox,
                Action::Expand,
                None
            )
            .0
        );
    }
    update(
        &mut ui,
        &mut window,
        "Protocol",
        Role::ComboBox,
        Action::SetValue,
        Some(ActionData::Value("SSH over TCP/IP".into())),
    );
    assert!(
        !find(&mut ui, &window, "Stored SSH keys", Role::ComboBox)
            .1
            .is_disabled()
    );
    assert!(
        find(&mut ui, &window, "Stored credentials", Role::ComboBox)
            .1
            .is_disabled()
    );
    assert_eq!(
        find(&mut ui, &window, "Host", Role::TextInput).1.value(),
        Some("staged.example")
    );

    assert!(
        dispatch(
            &mut ui,
            &mut window,
            "Folder",
            Role::ComboBox,
            Action::Click,
            None
        )
        .0
    );
    update(
        &mut ui,
        &mut window,
        &folder,
        MENU_OPTION_ROLE,
        Action::Click,
        None,
    );
    assert_eq!(window.draft_group.as_deref(), Some(folder.as_str()));
    update(
        &mut ui,
        &mut window,
        "Tag",
        Role::TextInput,
        Action::SetValue,
        Some(ActionData::Value("Reviewed tag".into())),
    );
    assert_eq!(
        find(&mut ui, &window, "Tag", Role::TextInput).1.value(),
        Some("Reviewed tag")
    );

    assert!(
        dispatch(
            &mut ui,
            &mut window,
            "Timeout in seconds",
            Role::SpinButton,
            Action::SetValue,
            Some(ActionData::NumericValue(301.0))
        )
        .1
        .is_empty()
    );
    update(
        &mut ui,
        &mut window,
        "Timeout in seconds",
        Role::SpinButton,
        Action::SetValue,
        Some(ActionData::NumericValue(32.0)),
    );
    update(
        &mut ui,
        &mut window,
        "Connection attempts",
        Role::SpinButton,
        Action::Increment,
        None,
    );
    assert_eq!(
        find(&mut ui, &window, "Timeout in seconds", Role::SpinButton)
            .1
            .numeric_value(),
        Some(32.0)
    );
    assert_eq!(
        find(&mut ui, &window, "Connection attempts", Role::SpinButton)
            .1
            .numeric_value(),
        Some(1.0)
    );

    assert!(
        dispatch(
            &mut ui,
            &mut window,
            "SSH keepalive",
            Role::ComboBox,
            Action::Click,
            None
        )
        .0
    );
    update(
        &mut ui,
        &mut window,
        "Enabled",
        MENU_OPTION_ROLE,
        Action::Click,
        None,
    );
    update(
        &mut ui,
        &mut window,
        "Keepalive interval in seconds",
        Role::TextInput,
        Action::SetValue,
        Some(ActionData::Value("75".into())),
    );
    assert_eq!(
        find(
            &mut ui,
            &window,
            "Keepalive interval in seconds",
            Role::TextInput
        )
        .1
        .value(),
        Some("75")
    );
    assert_eq!(fs::read(directory.path()).unwrap(), original);
}

#[test]
fn native_local_and_serial_fields_stage_values_only_for_the_selected_protocol() {
    use crate::connection_store::protocol::{Kind, Profile as ProtocolProfile};
    use iced_runtime::accessibility::{
        Action as NativeAction, ActionData, ActionRequest, Dispatch, Snapshot, TreeId,
    };

    let directory = Profile::new();
    let mut window = ConnectionWindow::open(directory.path()).unwrap();
    let mut ui = Ui::new();
    let _ = window.update(Message::New);
    let node = |ui: &mut Ui, window: &ConnectionWindow, label: &str| {
        let mut probe = Snapshot::default();
        ui.operate(window, &mut probe);
        probe
            .finish("New connection", 1.0)
            .nodes
            .into_iter()
            .find(|(_, node)| node.label() == Some(label))
            .expect(label)
    };
    let request = |ui: &mut Ui, window: &mut ConnectionWindow, label, action, data| {
        let target_node = node(ui, window, label).0;
        let mut dispatch = Dispatch::new(ActionRequest {
            target_node,
            action,
            data,
            target_tree: TreeId::ROOT,
        });
        ui.operate(window, &mut dispatch);
        let matched = dispatch.finish().0;
        for message in ui.events(
            window,
            &[iced::Event::Window(iced::window::Event::RedrawRequested(
                std::time::Instant::now(),
            ))],
        ) {
            ui.update(window, message);
        }
        matched
    };
    let set = |ui: &mut Ui, window: &mut ConnectionWindow, label, value: &str| {
        request(
            ui,
            window,
            label,
            NativeAction::SetValue,
            Some(ActionData::Value(value.into())),
        )
    };
    let click = |ui: &mut Ui, window: &mut ConnectionWindow, label| {
        request(ui, window, label, NativeAction::Click, None)
    };

    ui.update(&mut window, Message::Edit(Edit::Name("Fixture".into())));
    assert!(!set(&mut ui, &mut window, "Custom command", "inactive"));
    ui.update(&mut window, Message::Protocol(Kind::Local));
    assert!(set(&mut ui, &mut window, "Shell", "Custom command"));
    assert!(set(
        &mut ui,
        &mut window,
        "Custom command",
        "fixture-program"
    ));
    assert!(
        node(&mut ui, &window, "Add shell integration automatically")
            .1
            .is_disabled()
    );
    assert!(click(&mut ui, &mut window, "Add argument"));
    assert!(set(&mut ui, &mut window, "Argument 1", "remove me"));
    assert!(click(&mut ui, &mut window, "Add argument"));
    assert!(set(&mut ui, &mut window, "Argument 2", "preserve me"));
    let removed = node(&mut ui, &window, "Argument 1").0;
    let retained = node(&mut ui, &window, "Argument 2").0;
    assert!(click(&mut ui, &mut window, "Remove argument 1"));
    assert_eq!(node(&mut ui, &window, "Argument 1").0, retained);
    assert_ne!(node(&mut ui, &window, "Argument 1").0, removed);
    assert!(!set(&mut ui, &mut window, "Serial port", "inactive"));

    // Leave device enumeration to the native desktop check.
    let _ = window.update(Message::Protocol(Kind::Serial));
    assert!(!set(&mut ui, &mut window, "Argument 1", "inactive"));
    assert!(set(&mut ui, &mut window, "Serial port", "fixture-port"));
    assert!(set(&mut ui, &mut window, "Common baud rates", "115200"));
    assert!(set(&mut ui, &mut window, "Data bits", "7"));
    assert!(set(&mut ui, &mut window, "Parity", "Even"));
    assert!(set(
        &mut ui,
        &mut window,
        "Flow control",
        "RTS/CTS (hardware)"
    ));
    assert!(!click(&mut ui, &mut window, "Raise RTS on connect"));
    assert!(click(&mut ui, &mut window, "Local echo"));
    let prepared = window.draft.as_ref().unwrap().prepared().unwrap();
    let ProtocolProfile::Serial(serial) = prepared.selected else {
        panic!("expected Serial")
    };
    assert_eq!(serial.connection.settings.baud_rate, 115200);
    assert_eq!(serial.connection.settings.data_bits, 7);
    assert!(serial.connection.local_echo);

    ui.update(&mut window, Message::Protocol(Kind::Local));
    assert_eq!(
        node(&mut ui, &window, "Argument 1").1.value(),
        Some("preserve me")
    );
    assert_eq!(
        node(&mut ui, &window, "Serial port").1.value(),
        Some("fixture-port")
    );
    assert!(node(&mut ui, &window, "Serial port").1.is_disabled());
    assert!(
        Store::open(directory.path())
            .unwrap()
            .local_profiles()
            .is_empty()
    );
}

#[test]
fn tunnel_editor_restore_focus_follows_the_opener_and_its_availability() {
    use crate::connection_window::tunnels::{Request, TunnelEdit};
    use iced_runtime::accessibility::{Role, Snapshot};

    let profile = Profile::new();
    let path = profile.path();
    Store::open(path.clone())
        .unwrap()
        .save(connection("Tunnel target", ""))
        .unwrap();
    let mut window = ConnectionWindow::open(path).unwrap();
    let _ = window.update(Message::EditSelected);
    let _ = window.update(Message::Edit(Edit::Page(Page::Tunnels)));

    let restored = |window: &ConnectionWindow, child: &tunnels::Editor, request| {
        let mut ui = Ui::new();
        ui.apply(window, window.focus_tunnel_opener(child, request));
        let mut probe = Snapshot::default();
        ui.operate(window, &mut probe);
        let tree = probe.finish("Edit connection", 1.0);
        tree.nodes
            .into_iter()
            .find_map(|(id, node)| (id == tree.focus).then_some(node))
            .unwrap()
    };

    let mut add = window.begin_tunnel_editor(Request::Add).unwrap();
    assert_eq!(
        restored(&window, &add, Request::Add).label(),
        Some("Add SSH tunnel")
    );
    window.commit_tunnel_editor(&add);
    let edit = window.begin_tunnel_editor(Request::Edit).unwrap();
    assert_eq!(
        restored(&window, &edit, Request::Edit).label(),
        Some("Edit selected SSH tunnel")
    );
    let edit_row = window.begin_tunnel_editor(Request::EditFromList).unwrap();
    let focused_row = restored(&window, &edit_row, Request::EditFromList);
    assert_eq!(focused_row.role(), Role::ListBoxOption);
    assert_eq!(focused_row.is_selected(), Some(true));

    for port in 1..crate::connection_store::MAX_TUNNELS {
        add = window.begin_tunnel_editor(Request::Add).unwrap();
        add.update(TunnelEdit::LocalPort((18080 + port).to_string()));
        window.commit_tunnel_editor(&add);
    }
    assert!(window.begin_tunnel_editor(Request::Add).is_none());
    let fallback = restored(&window, &add, Request::Add);
    assert_eq!(fallback.role(), Role::ListBoxOption);
    assert_eq!(fallback.is_selected(), Some(true));
    let _ = window.update(Message::Edit(Edit::Page(Page::Journal)));
    assert!(task::into_stream(window.focus_tunnel_opener(&add, Request::Add)).is_none());
}

#[test]
fn native_os_symbol_menu_shares_keyboard_focus_and_invalidates_replaced_rows() {
    use iced_runtime::accessibility::{
        Action as NativeAction, ActionRequest, Dispatch, NativeFocus, Snapshot, TreeId,
    };

    let directory = Profile::new();
    let root = fs::canonicalize(&directory.0).unwrap();
    let source = root.join("reference.png");
    image::RgbaImage::from_pixel(32, 32, image::Rgba([12, 34, 56, 255]))
        .save(&source)
        .unwrap();
    let mut catalog = Catalog::load(&root).unwrap();
    let reference = catalog
        .add("Fixture symbol", "Local icons", &source)
        .unwrap();
    let store = root.join("connections.json");
    Store::open(store.clone())
        .unwrap()
        .save(connection("Target", ""))
        .unwrap();
    let original = fs::read(&store).unwrap();
    let mut window = ConnectionWindow::open(store.clone()).unwrap();
    let mut ui = Ui::new();
    ui.update(&mut window, Message::EditSelected);
    let snapshot = |ui: &mut Ui, window: &ConnectionWindow| {
        let mut probe = Snapshot::default();
        ui.operate(window, &mut probe);
        probe.finish("Edit connection", 1.0)
    };
    let node = |ui: &mut Ui, window: &ConnectionWindow, label: &str| {
        snapshot(ui, window)
            .nodes
            .into_iter()
            .find(|(_, node)| node.label() == Some(label))
            .expect(label)
    };
    let action = |ui: &mut Ui, window: &mut ConnectionWindow, target_node, action| {
        let mut dispatch = Dispatch::new(ActionRequest {
            action,
            target_node,
            data: None,
            target_tree: TreeId::ROOT,
        });
        ui.operate(window, &mut dispatch);
        let (matched, focus) = dispatch.finish();
        if let Some(focus) = focus {
            ui.apply(
                window,
                task::effect(Action::widget(NativeFocus::new(focus))),
            );
        }
        for message in ui.events(
            window,
            &[iced::Event::Window(iced::window::Event::RedrawRequested(
                std::time::Instant::now(),
            ))],
        ) {
            ui.update(window, message);
        }
        matched
    };

    let (trigger, closed) = node(&mut ui, &window, "OS symbol");
    assert_eq!(closed.is_expanded(), Some(false));
    assert!(action(&mut ui, &mut window, trigger, NativeAction::Expand));
    let opened = node(&mut ui, &window, "OS symbol").1;
    assert_eq!(opened.is_expanded(), Some(true));
    assert_eq!(opened.children().len(), 1);
    let old_option = node(&mut ui, &window, "Fixture symbol").0;
    assert_eq!(snapshot(&mut ui, &window).focus, trigger);
    ui.press(&mut window, Named::ArrowDown, Modifiers::empty());
    let first = node(&mut ui, &window, "Windows XP");
    assert_eq!(first.1.is_selected(), Some(false));
    assert_eq!(
        node(&mut ui, &window, "OS symbol").1.active_descendant(),
        Some(first.0)
    );
    ui.press(&mut window, Named::Enter, Modifiers::empty());
    assert_eq!(
        window.draft.as_ref().unwrap().os_badge_id(),
        Some("windows-xp")
    );
    assert!(!action(
        &mut ui,
        &mut window,
        old_option,
        NativeAction::Click
    ));

    assert!(action(&mut ui, &mut window, trigger, NativeAction::Expand));
    let (custom, custom_node) = node(&mut ui, &window, "Fixture symbol");
    assert_ne!(custom, old_option);
    assert_eq!(custom_node.description(), Some("Local icons"));
    assert!(action(&mut ui, &mut window, custom, NativeAction::Focus));
    assert_eq!(
        node(&mut ui, &window, "OS symbol").1.active_descendant(),
        Some(custom)
    );
    assert_eq!(
        window.draft.as_ref().unwrap().os_badge_id(),
        Some("windows-xp")
    );
    ui.press(&mut window, Named::Escape, Modifiers::empty());
    assert_eq!(
        node(&mut ui, &window, "OS symbol").1.is_expanded(),
        Some(false)
    );
    assert_eq!(snapshot(&mut ui, &window).focus, trigger);

    assert!(action(&mut ui, &mut window, trigger, NativeAction::Expand));
    let removed = node(&mut ui, &window, "Fixture symbol").0;
    catalog.remove(&reference).unwrap();
    window.replace_custom_badges(Arc::new(catalog));
    assert!(!action(&mut ui, &mut window, removed, NativeAction::Click));
    assert_eq!(
        node(&mut ui, &window, "OS symbol").1.value(),
        Some("Windows XP")
    );
    assert_eq!(fs::read(store).unwrap(), original);
}

#[test]
fn accessible_credential_options_invalidate_a_menu_when_an_identity_changes() {
    use iced_runtime::accessibility::{
        Action, ActionData, ActionRequest, Dispatch, NodeId, Snapshot, TreeId,
    };

    let label = "Shared label";
    let options = |ids: [&str; 2]| {
        ids.map(|id| CredentialChoice {
            id: id.into(),
            label: label.into(),
            username: String::new(),
        })
    };
    let picker = |choices: [CredentialChoice; 2]| -> iced::Element<'static, String> {
        iced::widget::pick_list(choices, None::<CredentialChoice>, |choice| choice.id)
            .keyboard_navigation(Id::from("fixture-credentials"))
            .accessibility(NodeId(1), "Fixture credentials", NodeId(2), NodeId(3))
            .accessibility_key(|choice| choice.id.clone())
            .into()
    };
    type Interface<'a> = UserInterface<'a, String, iced::Theme, Renderer>;
    let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
    let size = Size::new(350.0, 290.0);
    let request = |ui: &mut Interface<'_>, renderer: &mut Renderer, target_node, action, data| {
        let mut dispatch = Dispatch::new(ActionRequest {
            target_node,
            action,
            data,
            target_tree: TreeId::ROOT,
        });
        ui.operate(renderer, &mut dispatch);
        let matched = dispatch.finish().0;
        let mut messages = Vec::new();
        ui.update(
            &[iced::Event::Window(iced::window::Event::RedrawRequested(
                std::time::Instant::now(),
            ))],
            iced::mouse::Cursor::Unavailable,
            renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        (matched, messages)
    };
    let nodes = |ui: &mut Interface<'_>, renderer: &Renderer| {
        let mut probe = Snapshot::default();
        ui.operate(renderer, &mut probe);
        probe.finish("Credential picker", 1.0).nodes
    };
    let trigger = NodeId(1);
    let mut ui = UserInterface::build(
        picker(options(["a", "b"])),
        size,
        Cache::default(),
        &mut renderer,
    );
    assert!(
        request(
            &mut ui,
            &mut renderer,
            trigger,
            Action::SetValue,
            Some(ActionData::Value(label.into()))
        )
        .1
        .is_empty()
    );
    assert!(request(&mut ui, &mut renderer, trigger, Action::Click, None).0);
    assert!(
        nodes(&mut ui, &renderer)
            .iter()
            .any(|(id, _)| *id == NodeId(3))
    );
    let cache = ui.into_cache();
    let mut ui = UserInterface::build(
        picker(options(["replacement", "b"])),
        size,
        cache,
        &mut renderer,
    );
    assert!(
        nodes(&mut ui, &renderer)
            .iter()
            .all(|(id, _)| *id != NodeId(2))
    );
    assert!(!request(&mut ui, &mut renderer, NodeId(3), Action::Click, None).0);
    assert!(request(&mut ui, &mut renderer, trigger, Action::Click, None).0);
    assert!(!request(&mut ui, &mut renderer, NodeId(3), Action::Click, None).0);
    assert_eq!(
        request(&mut ui, &mut renderer, NodeId(5), Action::Click, None).1,
        ["replacement"]
    );
}

#[test]
fn compact_editor_native_controls_open_tabs_and_stage_terminal_behavior() {
    use iced_runtime::accessibility::{
        Action as NativeAction, ActionData, ActionRequest, Dispatch, NativeFocus, Role, Snapshot,
        Toggled, TreeId,
    };

    let directory = Profile::new();
    Store::open(directory.path())
        .unwrap()
        .save(connection("Stored target", ""))
        .unwrap();
    let original = fs::read(directory.path()).unwrap();
    let mut window = ConnectionWindow::open(directory.path()).unwrap();
    let mut ui = Ui::new();
    ui.update(&mut window, Message::EditSelected);

    let find = |ui: &mut Ui, window: &ConnectionWindow, name, role| {
        let mut snapshot = Snapshot::default();
        ui.operate(window, &mut snapshot);
        snapshot
            .finish("Edit connection", 1.0)
            .nodes
            .into_iter()
            .find(|(_, node)| node.label() == Some(name) && node.role() == role)
            .unwrap_or_else(|| panic!("Missing {name} ({role:?})"))
    };
    let dispatch_with_data =
        |ui: &mut Ui, window: &mut ConnectionWindow, target_node, action, data| {
            let mut dispatch = Dispatch::new(ActionRequest {
                target_node,
                action,
                data,
                target_tree: TreeId::ROOT,
            });
            ui.operate(window, &mut dispatch);
            let (matched, focus) = dispatch.finish();
            if let Some(focus) = focus {
                ui.apply(
                    window,
                    task::effect(Action::widget(NativeFocus::new(focus))),
                );
            }
            for message in ui.events(
                window,
                &[iced::Event::Window(iced::window::Event::RedrawRequested(
                    std::time::Instant::now(),
                ))],
            ) {
                ui.update(window, message);
            }
            matched
        };
    let dispatch = |ui: &mut Ui, window: &mut ConnectionWindow, target_node, action| {
        dispatch_with_data(ui, window, target_node, action, None)
    };
    let select = |ui: &mut Ui, window: &mut ConnectionWindow, picker, selection| {
        let (trigger, closed) = find(ui, window, picker, Role::ComboBox);
        assert_eq!(closed.is_expanded(), Some(false));
        assert!(dispatch(ui, window, trigger, NativeAction::Expand));
        assert_eq!(
            find(ui, window, picker, Role::ComboBox).1.is_expanded(),
            Some(true)
        );
        let option = find(ui, window, selection, MENU_OPTION_ROLE).0;
        assert!(dispatch(ui, window, option, NativeAction::Click));
        assert!(!dispatch(ui, window, option, NativeAction::Click));
    };

    select(&mut ui, &mut window, "Editor tabs", "Terminal Settings");
    assert_eq!(
        find(&mut ui, &window, "Terminal Settings", Role::Tab)
            .1
            .is_selected(),
        Some(true)
    );
    let always_warn = PasteWarningMode::Always.to_string();
    for (picker, selection) in [
        ("Keyword highlighting", "None"),
        ("Warn about multi-line pastes", always_warn.as_str()),
        ("Session isolation", "Own process"),
        ("Strict terminal mode", "On"),
    ] {
        select(&mut ui, &mut window, picker, selection);
        let (_, closed) = find(&mut ui, &window, picker, Role::ComboBox);
        assert_eq!(closed.is_expanded(), Some(false));
        assert_eq!(closed.value(), Some(selection));
    }
    let delay_label = "Pause after each pasted line (ms)";
    let (delay, initial) = find(&mut ui, &window, delay_label, Role::SpinButton);
    assert!(initial.is_disabled());
    assert!(!dispatch(
        &mut ui,
        &mut window,
        delay,
        NativeAction::Increment
    ));

    for label in [
        "Mark this connection's tabs with a color",
        "Own pause instead of the default (0 ms)",
        "Incognito session",
    ] {
        let (id, before) = find(&mut ui, &window, label, Role::CheckBox);
        assert_eq!(before.toggled(), Some(Toggled::False));
        assert!(dispatch(&mut ui, &mut window, id, NativeAction::Click));
        assert_eq!(
            find(&mut ui, &window, label, Role::CheckBox).1.toggled(),
            Some(Toggled::True)
        );
    }
    let set_delay = |ui: &mut Ui, window: &mut ConnectionWindow, value| {
        assert!(dispatch_with_data(
            ui,
            window,
            delay,
            NativeAction::SetValue,
            Some(ActionData::NumericValue(value)),
        ));
    };
    set_delay(&mut ui, &mut window, 995.0);
    set_delay(&mut ui, &mut window, 1001.0);
    let value = |ui: &mut Ui, window: &ConnectionWindow| {
        find(ui, window, delay_label, Role::SpinButton)
            .1
            .numeric_value()
    };
    assert_eq!(value(&mut ui, &window), Some(995.0));
    assert!(dispatch(
        &mut ui,
        &mut window,
        delay,
        NativeAction::Increment
    ));
    assert_eq!(value(&mut ui, &window), Some(1000.0));
    assert!(!dispatch(
        &mut ui,
        &mut window,
        delay,
        NativeAction::Increment
    ));
    assert!(dispatch(&mut ui, &mut window, delay, NativeAction::Focus));
    ui.press(&mut window, Named::ArrowDown, Modifiers::empty());
    assert_eq!(value(&mut ui, &window), Some(990.0));

    ui.incognito_allowed = false;
    let (incognito, locked) = find(&mut ui, &window, "Incognito session", Role::CheckBox);
    assert!(locked.is_disabled());
    assert_eq!(locked.description(), Some("Disabled by managed policy"));
    assert!(!dispatch(
        &mut ui,
        &mut window,
        incognito,
        NativeAction::Click
    ));
    assert!(!dispatch(
        &mut ui,
        &mut window,
        incognito,
        NativeAction::Focus
    ));
    ui.incognito_allowed = true;

    let (additional, collapsed) = find(
        &mut ui,
        &window,
        "Show additional terminal settings",
        Role::Button,
    );
    assert_eq!(collapsed.is_expanded(), Some(false));
    assert!(dispatch(
        &mut ui,
        &mut window,
        additional,
        NativeAction::Expand
    ));
    let (expanded_id, expanded) = find(
        &mut ui,
        &window,
        "Hide additional terminal settings",
        Role::Button,
    );
    assert_eq!(expanded_id, additional);
    assert_eq!(expanded.is_expanded(), Some(true));
    assert!(dispatch(
        &mut ui,
        &mut window,
        additional,
        NativeAction::Collapse
    ));

    let staged = window.draft.as_ref().unwrap().editor_settings().unwrap();
    assert_eq!(staged.terminal.highlight_set.as_deref(), Some("none"));
    assert_eq!(staged.paste_warning, Some(PasteWarningMode::Always));
    assert_eq!(staged.terminal.strict_terminal_mode, Some(true));
    assert_eq!(staged.terminal.paste_line_delay_ms, Some(990));
    assert!(staged.incognito);
    assert!(staged.tab_color.is_some());
    assert_eq!(
        staged.isolation,
        crate::session_security::IsolationLevel::Process
    );

    select(&mut ui, &mut window, "Editor tabs", "Connection");
    select(&mut ui, &mut window, "Protocol", "Local shell");
    select(&mut ui, &mut window, "Editor tabs", "Terminal Settings");
    select(&mut ui, &mut window, "Session isolation", "Global Settings");
    assert_eq!(
        find(&mut ui, &window, "Session isolation", Role::ComboBox)
            .1
            .value(),
        Some("Global Settings")
    );
    assert_eq!(fs::read(directory.path()).unwrap(), original);
}

#[test]
fn minimum_editor_cycle_wraps_all_pages_and_footer_focus_preserves_the_viewport() {
    let directory = Profile::new();
    Store::open(directory.path())
        .unwrap()
        .save(connection("Stored target", ""))
        .unwrap();
    let mut window = ConnectionWindow::open(directory.path()).unwrap();
    let _ = window.update(Message::EditSelected);
    let mut ui = Ui::new();
    for page in [
        form::Page::Connection,
        form::Page::Settings,
        form::Page::Tunnels,
        form::Page::JumpHost,
        form::Page::Logging,
        form::Page::Journal,
        form::Page::WindowGeometry,
        form::Page::Ai,
    ] {
        ui.update(&mut window, Message::Edit(Edit::Page(page)));
        let save = window.draft.as_ref().unwrap().action_id("Save");
        ui.operate(&window, &mut operation::focusable::focus(save.clone()));
        let before = ui.probe(&window);
        let viewport = before.scrolls.first().unwrap().0.clone();
        ui.operate(
            &window,
            &mut operation::scrollable::scroll_to(
                viewport,
                operation::scrollable::AbsoluteOffset {
                    x: None,
                    y: Some(100_000.0),
                },
            ),
        );
        let scrolls = ui.probe(&window).scrolls;
        ui.press(&mut window, Named::Tab, Modifiers::empty());
        assert_eq!(ui.focused(&window).0, 0, "{page:?}");
        assert_eq!(
            ui.probe(&window).scrolls,
            scrolls,
            "overflow menu is outside the page viewport"
        );
        ui.press(&mut window, Named::Tab, Modifiers::SHIFT);
        assert_eq!(ui.focused(&window).1, Some(save));
        assert_eq!(ui.probe(&window).scrolls, scrolls);
    }
}

#[test]
fn editor_quit_reviews_keep_all_protocol_drafts_and_reject_previous_decisions() {
    use crate::connection_store::protocol::Kind;
    for kind in [Kind::Ssh, Kind::Local, Kind::Serial] {
        let directory = Profile::new();
        Store::open(directory.path())
            .unwrap()
            .save(connection("Stored target", ""))
            .unwrap();
        let bytes = fs::read(directory.path()).unwrap();
        let mut window = ConnectionWindow::open(directory.path()).unwrap();
        let _ = window.update(Message::EditSelected);
        let _ = window.update(Message::Protocol(kind));
        if kind == Kind::Serial {
            let _ = window.update(Message::Serial(crate::serial_dialog::Message::Device(
                "not-opened-serial".into(),
            )));
        }
        let mut ui = Ui::new();
        ui.update(&mut window, Message::FocusEditorInitial);
        let original_focus = ui.focused(&window).1;
        assert!(original_focus.is_some());
        let find = ui.key(
            &window,
            Key::Character("f".into()),
            Modifiers::COMMAND,
            false,
            Some("f"),
        );
        assert!(matches!(find.as_slice(), [Message::FocusSearch]));
        for message in find {
            ui.update(&mut window, message);
        }
        assert_eq!(ui.focused(&window).1, original_focus);
        for message in ui.key(
            &window,
            Key::Character("a".into()),
            Modifiers::COMMAND,
            false,
            None,
        ) {
            ui.update(&mut window, message);
        }
        for character in "Retained draft".chars() {
            let character = character.to_string();
            for message in ui.key(
                &window,
                Key::Character(character.clone().into()),
                Modifiers::empty(),
                false,
                Some(&character),
            ) {
                ui.update(&mut window, message);
            }
        }
        let selected = window.draft.as_ref().unwrap().prepared().unwrap().selected;
        let name = match &selected {
            crate::connection_store::protocol::Profile::Ssh(profile) => &profile.name,
            crate::connection_store::protocol::Profile::Local(profile) => &profile.name,
            crate::connection_store::protocol::Profile::Serial(profile) => &profile.name,
            crate::connection_store::protocol::Profile::Telnet(profile) => &profile.name,
        };
        assert_eq!(name, "Retained draft");
        ui.review(&mut window);
        let find = ui.key(
            &window,
            Key::Character("f".into()),
            Modifiers::COMMAND,
            false,
            Some("f"),
        );
        assert!(matches!(find.as_slice(), [Message::FocusSearch]));
        for message in find {
            ui.update(&mut window, message);
        }
        assert_eq!(
            ui.focused(&window).1,
            Some(window.navigation.field_id("Keep editing"))
        );
        let editor_scope = ui.probe(&window).containers;
        let mut manager_probe = Probe::default();
        let mut manager_ui = UserInterface::build(
            super::navigation::view(&window),
            Size::new(940.0, 520.0),
            Cache::default(),
            &mut ui.renderer,
        );
        manager_ui.operate(&ui.renderer, &mut manager_probe);
        assert!(
            editor_scope
                .iter()
                .all(|id| !manager_probe.containers.contains(id)),
            "the background manager must not share the editor review scope"
        );
        drop(manager_ui);
        let old_discard = window
            .navigation
            .prompt_message(PromptAction::DiscardAndClose)
            .unwrap();
        assert!(
            ui.key(
                &window,
                Key::Named(Named::Enter),
                Modifiers::empty(),
                true,
                None
            )
            .is_empty()
        );
        ui.press(&mut window, Named::Tab, Modifiers::SHIFT);
        assert_eq!(
            ui.focused(&window).1,
            Some(window.navigation.field_id("Discard and close"))
        );
        ui.press(&mut window, Named::Tab, Modifiers::empty());
        assert_eq!(
            ui.focused(&window).1,
            Some(window.navigation.field_id("Keep editing"))
        );
        ui.press(&mut window, Named::Enter, Modifiers::empty());
        assert!(!window.confirming_close);
        assert_eq!(ui.focused(&window).1, original_focus);
        assert_eq!(
            window.draft.as_ref().unwrap().prepared().unwrap().selected,
            selected
        );
        ui.review(&mut window);
        assert!(task::into_stream(window.update(old_discard)).is_none());
        assert!(window.confirming_close);
        ui.press(&mut window, Named::Escape, Modifiers::empty());
        assert!(!window.confirming_close);
        assert_eq!(
            window.draft.as_ref().unwrap().prepared().unwrap().selected,
            selected
        );
        assert_eq!(fs::read(directory.path()).unwrap(), bytes);
    }
}

#[test]
fn plain_enter_saves_each_valid_protocol_draft_without_a_footer_focus_step() {
    use crate::connection_store::protocol::{Kind, Profile as SavedProfile};
    for kind in [Kind::Ssh, Kind::Local, Kind::Serial] {
        let directory = Profile::new();
        let id = Store::open(directory.path())
            .unwrap()
            .save(connection("Stored target", ""))
            .unwrap();
        let original = fs::read(directory.path()).unwrap();
        let mut window = ConnectionWindow::open(directory.path()).unwrap();
        let _ = window.update(Message::EditSelected);
        let _ = window.update(Message::Protocol(kind));
        if kind == Kind::Serial {
            let _ = window.update(Message::Serial(crate::serial_dialog::Message::Device(
                "not-opened-serial".into(),
            )));
        }
        let _ = window.update(Message::Edit(Edit::Name("Saved with Enter".into())));
        let expected = window.draft.as_ref().unwrap().prepared().unwrap().selected;
        let mut ui = Ui::new();
        ui.update(&mut window, Message::FocusEditorInitial);
        assert!(
            ui.key(
                &window,
                Key::Named(Named::Enter),
                Modifiers::empty(),
                true,
                None
            )
            .is_empty()
        );
        assert!(
            ui.key(
                &window,
                Key::Named(Named::Enter),
                Modifiers::SHIFT,
                false,
                None
            )
            .is_empty()
        );
        assert_eq!(fs::read(directory.path()).unwrap(), original);
        let mut submit = ui.key(
            &window,
            Key::Named(Named::Enter),
            Modifiers::empty(),
            false,
            None,
        );
        assert!(matches!(submit.as_slice(), [Message::Save]));
        complete_persisted(&mut window, submit.remove(0));
        assert!(window.draft.is_none());
        let store = Store::open(directory.path()).unwrap();
        match expected {
            SavedProfile::Ssh(expected) => assert_eq!(store.get(id), Some(expected.as_ref())),
            SavedProfile::Local(expected) => assert_eq!(store.local(id), Some(expected.as_ref())),
            SavedProfile::Serial(expected) => assert_eq!(store.serial(id), Some(expected.as_ref())),
            SavedProfile::Telnet(expected) => assert_eq!(store.telnet(id), Some(expected.as_ref())),
        }
    }
}

#[test]
fn enter_default_is_disabled_for_invalid_conflicting_busy_and_close_review_states() {
    let directory = Profile::new();
    Store::open(directory.path())
        .unwrap()
        .save(connection("Stored target", ""))
        .unwrap();
    let original = fs::read(directory.path()).unwrap();
    let mut window = ConnectionWindow::open(directory.path()).unwrap();
    let _ = window.update(Message::EditSelected);
    let mut ui = Ui::new();
    ui.update(&mut window, Message::FocusEditorInitial);
    let _ = window.update(Message::Edit(Edit::Name(String::new())));
    assert!(
        ui.key(
            &window,
            Key::Named(Named::Enter),
            Modifiers::empty(),
            false,
            None
        )
        .is_empty()
    );
    let _ = window.update(Message::Edit(Edit::Name("Retained draft".into())));
    window.draft_conflict = true;
    assert!(
        ui.key(
            &window,
            Key::Named(Named::Enter),
            Modifiers::empty(),
            false,
            None
        )
        .is_empty()
    );
    window.draft_conflict = false;
    window.busy = true;
    assert!(
        ui.key(
            &window,
            Key::Named(Named::Enter),
            Modifiers::empty(),
            false,
            None
        )
        .is_empty()
    );
    window.busy = false;
    assert!(!window.request_close());
    assert!(
        ui.key(
            &window,
            Key::Named(Named::Enter),
            Modifiers::empty(),
            false,
            None
        )
        .is_empty()
    );
    assert!(window.confirming_close);
    assert_eq!(fs::read(directory.path()).unwrap(), original);
}

#[test]
fn enter_default_yields_to_footer_actions_selector_overlays_and_color_popovers() {
    let directory = Profile::new();
    Store::open(directory.path())
        .unwrap()
        .save(connection("Stored target", ""))
        .unwrap();
    let original = fs::read(directory.path()).unwrap();
    let mut window = ConnectionWindow::open(directory.path()).unwrap();
    let _ = window.update(Message::EditSelected);
    let mut ui = Ui::new();
    let cancel = window.draft.as_ref().unwrap().action_id("Cancel");
    ui.apply(&window, crate::settings_search::focus_if_present(cancel));
    assert!(matches!(
        ui.key(
            &window,
            Key::Named(Named::Enter),
            Modifiers::empty(),
            false,
            None
        )
        .as_slice(),
        [Message::CancelEdit]
    ));
    let save = window.draft.as_ref().unwrap().action_id("Save");
    ui.apply(&window, crate::settings_search::focus_if_present(save));
    assert!(matches!(
        ui.key(
            &window,
            Key::Named(Named::Enter),
            Modifiers::empty(),
            false,
            None
        )
        .as_slice(),
        [Message::Save]
    ));
    ui.update(&mut window, Message::FocusEditorInitial);
    ui.press(&mut window, Named::Tab, Modifiers::SHIFT);
    assert!(
        ui.key(
            &window,
            Key::Named(Named::Enter),
            Modifiers::empty(),
            false,
            None
        )
        .is_empty()
    );
    assert!(
        ui.key(
            &window,
            Key::Named(Named::ArrowDown),
            Modifiers::empty(),
            false,
            None
        )
        .is_empty()
    );
    let selected = ui.key(
        &window,
        Key::Named(Named::Enter),
        Modifiers::empty(),
        false,
        None,
    );
    assert!(matches!(
        selected.as_slice(),
        [Message::Edit(Edit::Page(_))]
    ));
    for message in selected {
        ui.update(&mut window, message);
    }
    ui.update(&mut window, Message::Edit(Edit::Page(form::Page::Settings)));
    ui.update(
        &mut window,
        Message::Edit(Edit::UseOwnTerminalSettings(Some(Box::default()))),
    );
    ui.update(
        &mut window,
        Message::Edit(Edit::ColorPicker(color_picker::Edit::Open(
            color_picker::Target::Foreground,
            Some(crate::terminal_theme::Rgb::from_hex(0xffffff)),
        ))),
    );
    assert!(matches!(
        ui.key(
            &window,
            Key::Named(Named::Enter),
            Modifiers::empty(),
            false,
            None
        )
        .as_slice(),
        [Message::Edit(Edit::ColorPicker(color_picker::Edit::Custom))]
    ));
    assert_eq!(fs::read(directory.path()).unwrap(), original);
}
