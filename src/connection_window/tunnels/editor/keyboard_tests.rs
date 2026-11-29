use super::*;
use iced::advanced::{clipboard, widget::Operation, widget::operation};
use iced::futures::{StreamExt as _, executor::block_on};
use iced::keyboard::{Event as KeyEvent, Location};
use iced::{Font, Rectangle, Renderer, Size, Vector};
use iced_runtime::{Action, UserInterface, task, user_interface::Cache};

#[derive(Default)]
struct Probe {
    focused: Vec<(Id, Rectangle)>,
    viewport: Option<(Rectangle, Vector)>,
    viewport_id: Option<Id>,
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
}

struct Ui {
    renderer: Renderer,
    cache: Cache,
}

impl Ui {
    fn new() -> Self {
        Self {
            renderer: Renderer::new(Font::DEFAULT, 16.0.into()),
            cache: Cache::default(),
        }
    }
    fn operate(&mut self, editor: &Editor, operation: &mut dyn Operation) {
        let mut ui = UserInterface::build(
            editor.view(),
            Size::new(395.0, 410.0),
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
        let mut ui = UserInterface::build(
            editor.view(),
            Size::new(395.0, 410.0),
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let mut messages = Vec::new();
        let key = Key::Named(key);
        ui.update(
            &[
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
            ],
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
        assert!(matches!(messages.as_slice(), [Event::Traverse(value)] if *value == backwards));
        self.apply(editor, editor.traverse(backwards));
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
