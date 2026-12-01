use super::*;
use iced::advanced::{clipboard, widget::Operation, widget::operation};
use iced::futures::{StreamExt as _, executor::block_on};
use iced::keyboard::{Event as KeyEvent, Location, Modifiers};
use iced::{Font, Rectangle, Renderer, Size, Vector};
use iced_runtime::{Action, UserInterface, task, user_interface::Cache};

#[derive(Default)]
struct Probe {
    focused: Vec<(Id, Rectangle)>,
    viewport: Option<(Rectangle, Vector)>,
    viewport_id: Option<Id>,
    warning: Option<Rectangle>,
}

impl Operation for Probe {
    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
        visit(self);
    }
    fn focusable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        if state.is_focused() {
            self.focused
                .push((id.expect("identified control").clone(), bounds));
        }
    }
    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        _: Rectangle,
        translation: Vector,
        _: &mut dyn operation::Scrollable,
    ) {
        if id == self.viewport_id.as_ref() {
            self.viewport = Some((bounds, translation));
        }
    }
    fn text(&mut self, _: Option<&Id>, bounds: Rectangle, value: &str) {
        if value.starts_with("Other devices") {
            self.warning = Some(bounds);
        }
    }
}

struct Ui {
    renderer: Renderer,
    cache: Cache,
    size: Size,
}

impl Ui {
    fn new() -> Self {
        Self {
            renderer: Renderer::new(Font::DEFAULT, 16.0.into()),
            cache: Cache::default(),
            size: Size::new(395.0, 410.0),
        }
    }
    fn operate(&mut self, editor: &Editor, operation: &mut dyn Operation) {
        let mut ui = UserInterface::build(
            editor.view(),
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        ui.operate(&self.renderer, operation);
        self.cache = ui.into_cache();
    }
    fn apply(&mut self, editor: &Editor, task: Task<Event>) {
        let Some(mut stream) = task::into_stream(task) else {
            return;
        };
        while let Some(effect) = block_on(stream.next()) {
            let Action::Widget(mut operation) = effect else {
                panic!("focus started external work");
            };
            loop {
                self.operate(editor, operation.as_mut());
                let operation::Outcome::Chain(next) = operation.finish() else {
                    break;
                };
                operation = next;
            }
        }
    }
    fn key(
        &mut self,
        editor: &Editor,
        key: Named,
        modifiers: Modifiers,
        repeat: bool,
    ) -> Vec<Event> {
        self.keys(editor, &[(key, modifiers, repeat)])
    }
    fn keys(&mut self, editor: &Editor, keys: &[(Named, Modifiers, bool)]) -> Vec<Event> {
        let events: Vec<_> = keys
            .iter()
            .flat_map(|&(key, modifiers, repeat)| {
                let key = Key::Named(key);
                [
                    iced::Event::Keyboard(KeyEvent::ModifiersChanged(modifiers)),
                    iced::Event::Keyboard(KeyEvent::KeyPressed {
                        key: key.clone(),
                        modified_key: key,
                        physical_key: iced::keyboard::key::Physical::Unidentified(
                            iced::keyboard::key::NativeCode::Unidentified,
                        ),
                        location: Location::Standard,
                        modifiers,
                        text: None,
                        repeat,
                    }),
                    iced::Event::Keyboard(KeyEvent::ModifiersChanged(Modifiers::empty())),
                ]
            })
            .collect();
        self.events(editor, &events)
    }
    fn events(&mut self, editor: &Editor, events: &[iced::Event]) -> Vec<Event> {
        let mut ui = UserInterface::build(
            editor.view(),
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
    fn tab(&mut self, editor: &Editor, backwards: bool) {
        let messages = self.key(
            editor,
            Named::Tab,
            if backwards {
                Modifiers::SHIFT
            } else {
                Modifiers::empty()
            },
            false,
        );
        assert!(messages.is_empty());
    }
    fn probe(&mut self, editor: &Editor) -> Probe {
        let mut probe = Probe {
            viewport_id: Some(editor.viewport.clone()),
            ..Default::default()
        };
        self.operate(editor, &mut probe);
        assert_eq!(probe.focused.len(), 1);
        probe
    }
    fn focused(&mut self, editor: &Editor) -> Id {
        self.probe(editor).focused[0].0.clone()
    }
    fn assert_visible(&mut self, editor: &Editor) {
        let probe = self.probe(editor);
        let (bounds, offset) = probe.viewport.unwrap();
        let (id, control) = &probe.focused[0];
        if *id == editor.control_id("save") || *id == editor.control_id("cancel") {
            assert!(control.y >= bounds.y + bounds.height);
        } else {
            assert!(
                control.y - offset.y >= bounds.y - 0.5,
                "{control:?}, {bounds:?}, {offset:?}"
            );
            assert!(
                control.y + control.height - offset.y <= bounds.y + bounds.height + 0.5,
                "{control:?}, {bounds:?}, {offset:?}"
            );
        }
    }
}

#[test]
fn accessible_mode_menu_tracks_open_options_and_rejects_a_closed_option_action() {
    use iced_runtime::accessibility::{
        Action, ActionRequest, Dispatch, NativeFocus, NodeId, Role, Snapshot, TreeId,
    };

    let mut editor = Editor::new(Id::unique(), None);
    let mut ui = Ui::new();
    let snapshot = |ui: &mut Ui, editor: &Editor| {
        let mut snapshot = Snapshot::default();
        ui.operate(editor, &mut snapshot);
        snapshot.finish(editor.title(), 1.0)
    };
    let popup = |tree: &iced_runtime::accessibility::TreeUpdate| {
        tree.nodes
            .iter()
            .find(|(id, _)| *id == NodeId(2))
            .unwrap()
            .1
            .clone()
    };
    let request = |ui: &mut Ui, editor: &Editor, action, node| {
        let mut dispatch = Dispatch::new(ActionRequest {
            action,
            target_node: NodeId(node),
            target_tree: TreeId::ROOT,
            data: None,
        });
        ui.operate(editor, &mut dispatch);
        let (matched, focus) = dispatch.finish();
        if let Some(focus) = focus {
            let mut operation = NativeFocus::new(focus);
            ui.operate(editor, &mut operation);
        }
        let events = ui.events(
            editor,
            &[iced::Event::Window(iced::window::Event::RedrawRequested(
                std::time::Instant::now(),
            ))],
        );
        (matched, events)
    };

    let closed = snapshot(&mut ui, &editor);
    assert_eq!(popup(&closed).is_expanded(), Some(false));
    assert!(popup(&closed).children().is_empty());
    assert!(!request(&mut ui, &editor, Action::Click, 21).0);
    assert!(request(&mut ui, &editor, Action::Click, 2).0);
    let open = snapshot(&mut ui, &editor);
    assert_eq!(popup(&open).is_expanded(), Some(true));
    assert_eq!(popup(&open).children(), [NodeId(19)]);
    let options = open.nodes.iter().find(|(id, _)| *id == NodeId(19)).unwrap();
    assert_eq!(options.1.children(), [NodeId(20), NodeId(21), NodeId(22)]);
    let expected_role = if cfg!(target_os = "macos") {
        Role::MenuItem
    } else {
        Role::MenuListOption
    };
    for (index, label) in ["Local (-L)", "Remote (-R)", "Dynamic (-D)"]
        .into_iter()
        .enumerate()
    {
        let (_, node) = open
            .nodes
            .iter()
            .find(|(id, _)| *id == options.1.children()[index])
            .unwrap();
        assert_eq!(node.role(), expected_role);
        assert_eq!(node.label(), Some(label));
        assert_eq!(node.is_selected(), Some(index == 0));
    }
    assert_eq!(popup(&open).active_descendant(), Some(NodeId(20)));
    assert_eq!(open.focus, NodeId(2));
    assert!(request(&mut ui, &editor, Action::Focus, 21).0);
    assert_eq!(
        popup(&snapshot(&mut ui, &editor)).active_descendant(),
        Some(NodeId(21))
    );
    let (matched, events) = request(&mut ui, &editor, Action::Click, 21);
    assert!(matched);
    assert!(matches!(
        events.as_slice(),
        [Event::Change(Edit::Mode(Mode::Remote))]
    ));
    editor.update(Edit::Mode(Mode::Remote));
    let closed = snapshot(&mut ui, &editor);
    assert_eq!(popup(&closed).value(), Some("Remote (-R)"));
    assert!(popup(&closed).children().is_empty());
    assert!(!request(&mut ui, &editor, Action::Click, 22).0);
    assert!(request(&mut ui, &editor, Action::Expand, 2).0);
    assert!(
        ui.key(&editor, Named::Escape, Modifiers::empty(), false)
            .is_empty()
    );
    assert!(popup(&snapshot(&mut ui, &editor)).children().is_empty());
}

#[test]
fn native_tunnel_actions_use_the_current_mode_and_validation() {
    use iced_runtime::accessibility::{
        Action, ActionData, ActionRequest, Dispatch, Snapshot, TreeId,
    };

    let mut editor = Editor::new(Id::unique(), None);
    let mut ui = Ui::new();
    let snapshot = |ui: &mut Ui, editor: &Editor| {
        let mut probe = Snapshot::default();
        ui.operate(editor, &mut probe);
        probe.finish(editor.title(), 1.0).nodes
    };
    let find = |ui: &mut Ui, editor: &Editor, label: &str| {
        snapshot(ui, editor)
            .into_iter()
            .find(|(_, node)| node.label() == Some(label))
            .expect(label)
    };
    let request = |ui: &mut Ui, editor: &Editor, label: &str, action, data| {
        let (target_node, _) = find(ui, editor, label);
        let mut dispatch = Dispatch::new(ActionRequest {
            action,
            target_node,
            data,
            target_tree: TreeId::ROOT,
        });
        ui.operate(editor, &mut dispatch);
        let matched = dispatch.finish().0;
        let messages = ui.events(
            editor,
            &[iced::Event::Window(iced::window::Event::RedrawRequested(
                std::time::Instant::now(),
            ))],
        );
        (matched, messages)
    };
    let set = |ui: &mut Ui, editor: &mut Editor, label, value: &str| {
        let (matched, messages) = request(
            ui,
            editor,
            label,
            Action::SetValue,
            Some(ActionData::Value(value.into())),
        );
        assert!(matched, "{label}");
        let [Event::Change(edit)] = messages.as_slice() else {
            panic!("expected a single draft edit, got {messages:?}");
        };
        editor.update(edit.clone());
    };

    assert_eq!(
        find(&mut ui, &editor, "Tunnel type").1.value(),
        Some("Local (-L)")
    );
    set(&mut ui, &mut editor, "Tunnel type", "Remote (-R)");
    set(&mut ui, &mut editor, "Remote bind address", "0.0.0.0");
    assert!(snapshot(&mut ui, &editor).iter().any(|(_, node)| {
        node.role() == Role::Label
            && node
                .value()
                .is_some_and(|value| value.contains("GatewayPorts"))
    }));
    set(&mut ui, &mut editor, "Remote bind address", "[::1]");
    assert!(editor.config().unwrap().rule.bind.ip().is_loopback());
    assert!(
        request(
            &mut ui,
            &editor,
            "Remote port",
            Action::SetValue,
            Some(ActionData::NumericValue(65536.0))
        )
        .1
        .is_empty()
    );
    let saved_remote = editor.remote.port.clone();

    set(&mut ui, &mut editor, "Tunnel type", "Dynamic (-D)");
    assert!(find(&mut ui, &editor, "Remote host").1.is_disabled());
    assert!(!request(&mut ui, &editor, "Remote port", Action::Increment, None).0);
    set(
        &mut ui,
        &mut editor,
        "Local bind address",
        "not a bind address",
    );
    assert!(find(&mut ui, &editor, "Save").1.is_disabled());
    assert!(!request(&mut ui, &editor, "Save", Action::Click, None).0);
    set(&mut ui, &mut editor, "Local bind address", "::1");
    assert!(matches!(
        request(&mut ui, &editor, "Save", Action::Click, None)
            .1
            .as_slice(),
        [Event::Save]
    ));
    set(&mut ui, &mut editor, "Tunnel type", "Remote (-R)");
    assert_eq!(editor.remote.host, "[::1]");
    assert_eq!(editor.remote.port, saved_remote);
    assert!(matches!(
        request(&mut ui, &editor, "Cancel", Action::Click, None)
            .1
            .as_slice(),
        [Event::Cancel]
    ));
}

#[test]
fn batched_tunnel_keys_activate_the_new_focus() {
    let mut editor = Editor::new(Id::unique(), None);
    let mut ui = Ui::new();
    for (start, backwards, key, target) in [
        ("save", false, Named::Enter, "cancel"),
        ("cancel", true, Named::Enter, "save"),
        ("cancel", false, Named::Space, "enabled"),
    ] {
        ui.apply(
            &editor,
            iced::widget::operation::focus(editor.control_id(start)),
        );
        let modifiers = if backwards {
            Modifiers::SHIFT
        } else {
            Modifiers::empty()
        };
        let events = ui.keys(
            &editor,
            &[
                (Named::Tab, modifiers, false),
                (key, Modifiers::empty(), false),
            ],
        );
        assert!(
            matches!(
                (target, events.as_slice()),
                ("cancel", [Event::Cancel])
                    | ("save", [Event::Save])
                    | ("enabled", [Event::Change(Edit::Enabled(false))])
            ),
            "{start} should move to {target} and activate it, got {events:?}"
        );
        assert_eq!(ui.focused(&editor), editor.control_id(target));
    }

    editor.update(Edit::LocalPort("0".into()));
    ui.apply(
        &editor,
        iced::widget::operation::focus(editor.control_id("cancel")),
    );
    assert!(
        ui.keys(
            &editor,
            &[
                (Named::Tab, Modifiers::SHIFT, false),
                (Named::Enter, Modifiers::empty(), false)
            ]
        )
        .is_empty()
    );
    assert_eq!(ui.focused(&editor), editor.control_id("description"));
}

#[test]
fn exposure_warning_fits_both_dialog_sizes_in_every_mode() {
    for size in [Size::new(405.0, 530.0), Size::new(395.0, 410.0)] {
        let mut ui = Ui { size, ..Ui::new() };
        for (mode, listener) in [
            (Mode::Local, Edit::LocalHost as fn(String) -> Edit),
            (Mode::Remote, Edit::RemoteHost),
            (Mode::Dynamic, Edit::LocalHost),
        ] {
            let mut editor = Editor::new(Id::unique(), None);
            editor.update(Edit::Mode(mode));
            editor.update(listener("[::1]".into()));
            let mut probe = Probe::default();
            ui.operate(&editor, &mut probe);
            assert!(probe.warning.is_none());
            editor.update(listener("0.0.0.0".into()));
            ui.operate(&editor, &mut probe);
            let bounds = probe.warning.unwrap();
            assert!(bounds.width > 0.0 && bounds.width <= 320.0, "{bounds:?}");
            if mode == Mode::Remote {
                assert!(
                    bounds.height > 20.0,
                    "the remote warning must wrap: {bounds:?}"
                );
            }
        }
    }
}

#[test]
fn minimum_tunnel_cycle_wraps_reveals_fields_and_keeps_footer_focus_outside_scroll() {
    let mut editor = Editor::new(Id::unique(), None);
    editor.update(Edit::Mode(Mode::Remote));
    editor.update(Edit::RemoteHost("0.0.0.0".into()));
    let mut ui = Ui::new();
    ui.apply(&editor, editor.focus_first());
    assert_eq!(ui.focused(&editor), editor.control_id("enabled"));
    ui.tab(&editor, true);
    assert_eq!(ui.focused(&editor), editor.control_id("cancel"));
    ui.tab(&editor, true);
    assert_eq!(ui.focused(&editor), editor.control_id("save"));
    ui.tab(&editor, false);
    ui.tab(&editor, false);
    assert_eq!(ui.focused(&editor), editor.control_id("enabled"));
    for _ in 0..6 {
        ui.tab(&editor, false);
        ui.assert_visible(&editor);
    }
    assert_eq!(ui.focused(&editor), editor.control_id("description"));
    let offset = ui.probe(&editor).viewport.unwrap().1;
    assert!(offset.y > 0.0);
    ui.tab(&editor, false);
    assert_eq!(ui.focused(&editor), editor.control_id("save"));
    assert_eq!(ui.probe(&editor).viewport.unwrap().1, offset);
    ui.tab(&editor, false);
    assert_eq!(ui.focused(&editor), editor.control_id("cancel"));
    assert_eq!(ui.probe(&editor).viewport.unwrap().1, offset);
    ui.tab(&editor, false);
    ui.assert_visible(&editor);
    assert_eq!(ui.focused(&editor), editor.control_id("enabled"));
}

#[test]
fn remote_listener_comes_first_and_dynamic_skips_disabled_remote_inputs() {
    let mut editor = Editor::new(Id::unique(), None);
    let mut ui = Ui::new();
    for (mode, fields) in [
        (
            Mode::Remote,
            vec![
                "remote-host",
                "remote-port",
                "local-host",
                "local-port",
                "description",
            ],
        ),
        (
            Mode::Dynamic,
            vec!["local-host", "local-port", "description"],
        ),
        (
            Mode::Local,
            vec![
                "local-host",
                "local-port",
                "remote-host",
                "remote-port",
                "description",
            ],
        ),
    ] {
        editor.update(Edit::Mode(mode));
        ui.apply(&editor, editor.focus_first());
        ui.tab(&editor, false);
        assert_eq!(ui.focused(&editor), editor.mode_picker);
        for name in fields {
            ui.tab(&editor, false);
            assert_eq!(ui.focused(&editor), editor.control_id(name));
            ui.assert_visible(&editor);
        }
        ui.tab(&editor, false);
        assert_eq!(ui.focused(&editor), editor.control_id("save"));
    }
}

#[test]
fn tunnel_keyboard_preserves_picker_escape_and_requires_valid_explicit_save() {
    let mut editor = Editor::new(Id::unique(), None);
    let mut ui = Ui::new();
    ui.apply(&editor, editor.focus_first());
    ui.tab(&editor, false);
    assert!(
        ui.key(&editor, Named::Space, Modifiers::empty(), false)
            .is_empty()
    );
    assert!(
        ui.key(&editor, Named::Escape, Modifiers::empty(), false)
            .is_empty()
    );
    assert_eq!(ui.focused(&editor), editor.mode_picker);
    assert!(matches!(
        ui.key(&editor, Named::Escape, Modifiers::empty(), false)
            .as_slice(),
        [Event::Cancel]
    ));
    ui.tab(&editor, false);
    ui.tab(&editor, false);
    assert_eq!(ui.focused(&editor), editor.control_id("local-port"));
    let events = ui.key(&editor, Named::ArrowUp, Modifiers::empty(), false);
    assert!(
        matches!(events.as_slice(), [Event::Change(Edit::LocalPort(value))] if value == "8081")
    );
    for event in events {
        if let Event::Change(edit) = event {
            editor.update(edit);
        }
    }
    assert_eq!(editor.config().unwrap().rule.bind.port(), 8081);
    editor.update(Edit::LocalPort("0".into()));
    ui.apply(&editor, editor.focus_first());
    ui.tab(&editor, true);
    assert_eq!(ui.focused(&editor), editor.control_id("cancel"));
    ui.tab(&editor, true);
    assert_eq!(ui.focused(&editor), editor.control_id("description"));
    assert!(
        ui.key(&editor, Named::Enter, Modifiers::empty(), false)
            .is_empty()
    );
    editor.update(Edit::LocalPort("8081".into()));
    ui.tab(&editor, false);
    assert_eq!(ui.focused(&editor), editor.control_id("save"));
    assert!(
        ui.key(&editor, Named::Enter, Modifiers::empty(), true)
            .is_empty()
    );
    assert!(matches!(
        ui.key(&editor, Named::Enter, Modifiers::empty(), false)
            .as_slice(),
        [Event::Save]
    ));
}
