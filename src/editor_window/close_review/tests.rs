use super::*;
use crate::editor_window::{Appearance, caret};
use crate::terminal_theme::Rgb;
use iced::advanced::{clipboard, widget::Operation, widget::operation};
use iced::futures::{StreamExt, executor::block_on};
use iced::keyboard::{Event, Location, key};
use iced::{Font, Rectangle, Renderer, Size, Theme};
use iced_runtime::{Action, UserInterface, user_interface::Cache};

fn view(editor: &EditorWindow) -> Element<'_, Message> {
    editor.view(
        Theme::Dark,
        Appearance {
            font: Font::MONOSPACE,
            size: 14,
            foreground: Rgb::from_hex(0xffffff),
            background: Rgb::from_hex(0x000000),
        },
        caret::Preferences::default(),
    )
}

struct Ui {
    renderer: Renderer,
    cache: Cache,
    size: Size,
}

impl Ui {
    fn new(size: Size) -> Self {
        Self {
            renderer: Renderer::new(Font::DEFAULT, 16.0.into()),
            cache: Cache::default(),
            size,
        }
    }

    fn operate(&mut self, editor: &EditorWindow, mut operation: Box<dyn Operation>) {
        let mut ui = UserInterface::build(
            view(editor),
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        loop {
            ui.operate(&self.renderer, operation.as_mut());
            let operation::Outcome::Chain(next) = operation.finish() else {
                break;
            };
            operation = next;
        }
        self.cache = ui.into_cache();
    }

    fn tab(&mut self, editor: &EditorWindow, backwards: bool) {
        let modifiers = if backwards {
            Modifiers::SHIFT
        } else {
            Modifiers::empty()
        };
        assert!(self.press(editor, Named::Tab, modifiers, false).is_empty());
        let task = editor
            .close_review_key(&Key::Named(Named::Tab), modifiers)
            .unwrap();
        let mut stream = iced_runtime::task::into_stream(task).unwrap();
        while let Some(action) = block_on(stream.next()) {
            let Action::Widget(operation) = action else {
                panic!("review Tab must only focus widgets")
            };
            self.operate(editor, operation);
        }
    }

    fn press(
        &mut self,
        editor: &EditorWindow,
        named: Named,
        modifiers: Modifiers,
        repeat: bool,
    ) -> Vec<Message> {
        let key = Key::Named(named);
        let mut ui = UserInterface::build(
            view(editor),
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let mut messages = Vec::new();
        let _ = ui.update(
            &[iced::Event::Keyboard(Event::KeyPressed {
                key: key.clone(),
                modified_key: key,
                physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
                location: Location::Standard,
                modifiers,
                text: None,
                repeat,
            })],
            iced::mouse::Cursor::Unavailable,
            &mut self.renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        self.cache = ui.into_cache();
        messages
    }

    fn focused(&mut self, editor: &EditorWindow) -> Option<Id> {
        struct Probe {
            focused: Vec<Id>,
            viewport: Rectangle,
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
                    assert!(bounds.width > 0.0 && bounds.height > 0.0);
                    assert!(bounds.x >= 0.0 && bounds.y >= 0.0);
                    assert!(bounds.x + bounds.width <= self.viewport.width);
                    assert!(bounds.y + bounds.height <= self.viewport.height);
                    self.focused
                        .push(id.cloned().expect("review controls have identities"));
                }
            }
        }
        let mut probe = Probe {
            focused: Vec::new(),
            viewport: Rectangle::with_size(self.size),
        };
        let mut ui = UserInterface::build(
            view(editor),
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        ui.operate(&self.renderer, &mut probe);
        self.cache = ui.into_cache();
        assert!(probe.focused.len() <= 1, "one focused review control");
        probe.focused.pop()
    }
}

fn draft() -> EditorWindow {
    let mut editor = EditorWindow::new();
    let _ = editor.update(Message::Edit(iced::widget::text_editor::Action::Edit(
        iced::widget::text_editor::Edit::Insert('x'),
    )));
    assert!(!editor.request_close());
    editor
}

#[test]
fn editor_review_keeps_outline_hint_and_draft_visible_and_restores_find_state() {
    #[derive(Default)]
    struct Probe {
        scrollables: Vec<(Rectangle, Rectangle)>,
        editor: Option<Rectangle>,
        find_present: bool,
        editor_id: Option<Id>,
        find_id: Option<Id>,
    }
    impl Operation for Probe {
        fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
            visit(self);
        }
        fn scrollable(
            &mut self,
            _: Option<&Id>,
            viewport: Rectangle,
            content: Rectangle,
            _: iced::Vector,
            _: &mut dyn operation::Scrollable,
        ) {
            self.scrollables.push((viewport, content));
        }
        fn focusable(
            &mut self,
            id: Option<&Id>,
            bounds: Rectangle,
            _: &mut dyn operation::Focusable,
        ) {
            if id == self.editor_id.as_ref() {
                self.editor = Some(bounds);
            }
            self.find_present |= id == self.find_id.as_ref();
        }
    }
    for size in [
        Size::new(600.0, 320.0),
        Size::new(640.0, 400.0),
        Size::new(1050.0, 660.0),
    ] {
        for current_outline in [false, true] {
            let mut editor = draft();
            editor.find_visible = true;
            editor.search.set_query("retained query".into()).unwrap();
            editor
                .search
                .set_replacement("retained replacement".into())
                .unwrap();
            editor.status = Some(
                "Could not save file: checking the original file failed (the file changed on disk or it was opened without a version)".into(),
            );
            if current_outline {
                editor.outline_revision = Some(editor.revision);
            }
            let mut ui = Ui::new(size);
            let mut probe = Probe {
                editor_id: Some(editor.editor_id.clone()),
                find_id: Some(editor.find_id.clone()),
                ..Probe::default()
            };
            let mut interface = UserInterface::build(
                view(&editor),
                size,
                std::mem::take(&mut ui.cache),
                &mut ui.renderer,
            );
            interface.operate(&ui.renderer, &mut probe);
            ui.cache = interface.into_cache();
            assert_eq!(
                probe.scrollables.len(),
                1,
                "only the structure list during review"
            );
            let (viewport, hint) = probe.scrollables[0];
            assert!(
                viewport.height >= hint.height,
                "the complete short structure hint must fit: {viewport:?} / {hint:?}"
            );
            assert!(
                probe.editor.unwrap().height >= 80.0,
                "the document remains readable"
            );
            assert!(
                !probe.find_present,
                "the retained Find form is temporarily hidden"
            );
            ui.tab(&editor, true);
            assert!(ui.focused(&editor).is_some());
            let task = editor.update(Message::ReviewChoice(
                editor.discard_request,
                ReviewChoice::KeepEditing,
            ));
            let mut stream = iced_runtime::task::into_stream(task).unwrap();
            let Action::Widget(operation) = block_on(stream.next()).unwrap() else {
                panic!("canceling the review focuses the draft")
            };
            ui.operate(&editor, operation);
            assert_eq!(ui.focused(&editor), Some(editor.editor_id.clone()));
            assert_eq!(editor.content.text(), "x");
            assert!(editor.find_visible && editor.dirty);
            assert_eq!(editor.search.query, "retained query");
            assert_eq!(editor.search.replacement, "retained replacement");
            let mut restored = Probe {
                editor_id: Some(editor.editor_id.clone()),
                find_id: Some(editor.find_id.clone()),
                ..Probe::default()
            };
            let mut interface = UserInterface::build(
                view(&editor),
                size,
                std::mem::take(&mut ui.cache),
                &mut ui.renderer,
            );
            interface.operate(&ui.renderer, &mut restored);
            assert!(restored.find_present, "Keep editing restores Find controls");
        }
    }
}

#[test]
fn editor_review_cycles_visible_path_and_actions_at_minimum_and_normal_sizes() {
    for size in [
        Size::new(600.0, 320.0),
        Size::new(640.0, 400.0),
        Size::new(1050.0, 660.0),
    ] {
        let mut editor = draft();
        let mut ui = Ui::new(size);
        assert!(
            ui.press(&editor, Named::Enter, Modifiers::empty(), false)
                .is_empty()
        );
        ui.tab(&editor, false);
        assert_eq!(ui.focused(&editor), Some(editor.path_id.clone()));
        assert!(
            ui.press(&editor, Named::Enter, Modifiers::empty(), false)
                .is_empty()
        );
        ui.tab(&editor, false);
        assert_eq!(
            ui.focused(&editor),
            Some(editor.review_action_id(ReviewChoice::KeepEditing))
        );
        ui.tab(&editor, false);
        assert_eq!(
            ui.focused(&editor),
            Some(editor.review_action_id(ReviewChoice::Discard))
        );
        ui.tab(&editor, false);
        assert_eq!(
            ui.focused(&editor),
            Some(editor.path_id.clone()),
            "disabled Save is skipped"
        );
        let _ = editor.update(Message::SetPath("draft.txt".into()));
        ui.tab(&editor, true);
        assert_eq!(
            ui.focused(&editor),
            Some(editor.review_action_id(ReviewChoice::Save))
        );
        let messages = ui.press(&editor, Named::Enter, Modifiers::empty(), false);
        assert!(matches!(
            &messages[..],
            [Message::ReviewChoice(_, ReviewChoice::Save)]
        ));
        assert!(matches!(
            editor.resolve_review_choice(messages[0].clone()),
            Some(Message::SaveAndClose)
        ));
        ui.tab(&editor, true);
        let messages = ui.press(&editor, Named::Space, Modifiers::empty(), false);
        assert!(matches!(
            &messages[..],
            [Message::ReviewChoice(_, ReviewChoice::Discard)]
        ));
        ui.tab(&editor, true);
        let messages = ui.press(&editor, Named::Enter, Modifiers::empty(), false);
        assert!(matches!(
            &messages[..],
            [Message::ReviewChoice(_, ReviewChoice::KeepEditing)]
        ));
        let _ = editor.update(messages[0].clone());
        assert!(editor.discard.is_none() && !editor.may_close() && editor.dirty);
        assert_eq!(editor.content.text(), "x");
    }
}

#[test]
fn editor_review_ignores_repeat_modifiers_and_obsolete_choices_and_resets_focus() {
    let mut editor = draft();
    let mut ui = Ui::new(Size::new(600.0, 320.0));
    ui.tab(&editor, true);
    assert_eq!(
        ui.focused(&editor),
        Some(editor.review_action_id(ReviewChoice::Discard))
    );
    let old = ui
        .press(&editor, Named::Enter, Modifiers::empty(), false)
        .remove(0);
    assert!(
        ui.press(&editor, Named::Enter, Modifiers::empty(), true)
            .is_empty()
    );
    assert!(
        ui.press(&editor, Named::Space, Modifiers::CTRL, false)
            .is_empty()
    );
    let request = editor.discard_request;
    assert!(!editor.request_close());
    assert_eq!(
        editor.discard_request, request,
        "repeated close keeps the current decision"
    );
    let task = editor
        .close_review_key(&Key::Named(Named::Escape), Modifiers::empty())
        .unwrap();
    let mut stream = iced_runtime::task::into_stream(task).unwrap();
    let Action::Output(cancel) = block_on(stream.next()).unwrap() else {
        panic!("Escape cancels the current review")
    };
    let _ = editor.update(cancel);
    assert!(!editor.request_close());
    assert_ne!(editor.discard_request, request);
    assert_eq!(ui.focused(&editor), None);
    assert!(
        ui.press(&editor, Named::Enter, Modifiers::empty(), false)
            .is_empty()
    );
    let _ = editor.update(old);
    assert!(editor.discard.is_some() && !editor.may_close());
    ui.tab(&editor, true);
    let fresh = ui
        .press(&editor, Named::Space, Modifiers::empty(), false)
        .remove(0);
    let _ = editor.update(fresh);
    assert!(editor.may_close());
}

#[test]
fn editor_review_binds_open_and_close_intents_and_requires_fresh_choice_after_save_failure() {
    let mut editor = draft();
    let old = Message::ReviewChoice(editor.discard_request, ReviewChoice::Discard);
    let _ = editor.update(Message::DecideDiscard(false));
    let _ = editor.update(Message::SetPath("another.txt".into()));
    let _ = editor.update(Message::Open);
    assert!(
        matches!(&editor.discard, Some(Discard::Open(path)) if path == &std::path::PathBuf::from("another.txt"))
    );
    let _ = editor.update(old);
    assert!(editor.discard.is_some() && !editor.busy && !editor.may_close());
    assert!(
        editor
            .resolve_review_choice(Message::ReviewChoice(
                editor.discard_request,
                ReviewChoice::Save
            ))
            .is_none()
    );
    let _ = editor.update(Message::DecideDiscard(false));
    assert!(!editor.request_close());
    let before = editor.discard_request;
    let obsolete = Message::ReviewChoice(before, ReviewChoice::Discard);
    editor.busy = true;
    assert!(editor.resolve_review_choice(obsolete.clone()).is_none());
    let _ = editor.update(Message::Saved(Err("Concurrent file change".into())));
    assert_ne!(editor.discard_request, before);
    let _ = editor.update(obsolete);
    assert!(editor.close_decision_available() && editor.dirty && !editor.may_close());
    assert_eq!(editor.content.text(), "x");
}
