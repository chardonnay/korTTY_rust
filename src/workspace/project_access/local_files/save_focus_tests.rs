use super::tests::load_cut_editor;
use std::sync::Arc;

use super::*;
use crate::workspace::appearance::Design;
use iced::advanced::{clipboard, widget::Operation, widget::operation};
use iced::futures::{StreamExt, executor::block_on};
use iced::keyboard::{self, Key, Location, Modifiers, key};
use iced::widget::text_editor::{Action as EditAction, Edit};
use iced::{Event, Font, Rectangle, Renderer, Size, mouse};
use iced_runtime::{Action, UserInterface, user_interface::Cache};

#[derive(Default)]
struct Probe {
    focus: Option<iced::widget::Id>,
    ai_button: bool,
    lua_item: bool,
    dismiss: Option<Rectangle>,
    controls: Option<(iced::widget::Id, Rectangle, iced::Vector)>,
}

impl Operation for Probe {
    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
        visit(self);
    }

    fn focusable(
        &mut self,
        id: Option<&iced::widget::Id>,
        _: Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        if state.is_focused() {
            self.focus = id.cloned();
        }
    }

    fn text(&mut self, _: Option<&iced::widget::Id>, bounds: Rectangle, value: &str) {
        self.ai_button |= value == "AI assistance…";
        self.lua_item |= value == "print";
        if value == "Dismiss" {
            self.dismiss = Some(bounds);
        }
    }

    fn scrollable(
        &mut self,
        id: Option<&iced::widget::Id>,
        viewport: Rectangle,
        _: Rectangle,
        translation: iced::Vector,
        _: &mut dyn operation::Scrollable,
    ) {
        if let Some(id) = id {
            self.controls = Some((id.clone(), viewport, translation));
        }
    }
}

struct Ui {
    owner: window::Id,
    size: Size,
    renderer: Renderer,
    cache: Cache,
}

#[test]
fn hiding_file_ai_access_keeps_current_editor_and_find_focus() {
    let scratch = crate::snippets::tests::Profile::new();
    let root = portable_editor_path(&scratch.0.canonicalize().unwrap()).unwrap();
    let source = root.join("access-focus.lua");
    std::fs::write(&source, "-- DRAFT\n").unwrap();
    for standalone in [false, true] {
        let sizes = if standalone {
            [Size::new(600.0, 320.0), Size::new(1050.0, 660.0)]
        } else {
            [Size::new(520.0, 280.0), Size::new(1000.0, 640.0)]
        };
        for size in sizes {
            for design in [Design::Normal, Design::AtlantaFxPrimerLight] {
                for find in [false, true] {
                    let mut workspace = Workspace::default();
                    workspace.window_settings.appearance.design = Some(design);
                    let (owner, _) = workspace.open_window(false);
                    let (id, loaded) = if standalone {
                        let id = window::Id::unique();
                        let (editor, loaded) = EditorWindow::with_file(source.clone());
                        workspace.editors.insert(id, editor);
                        (id, loaded.map(move |event| Desktop::Editor(id, event)))
                    } else {
                        (
                            load_cut_editor(&mut workspace, owner, source.clone()),
                            Task::none(),
                        )
                    };
                    let edit = |event| {
                        if standalone {
                            Desktop::Editor(id, event)
                        } else {
                            Desktop::ProjectFile(id, Message::Editor(event))
                        }
                    };
                    let mut ui = Ui {
                        owner: if standalone { id } else { owner },
                        size,
                        renderer: Renderer::new(Font::DEFAULT, 16.0.into()),
                        cache: Cache::default(),
                    };
                    ui.apply(&mut workspace, loaded);
                    let focus = workspace.update(edit(if find {
                        editor_window::Message::ShowFind
                    } else {
                        editor_window::Message::HideFind
                    }));
                    ui.apply(&mut workspace, focus);
                    let initial = ui.probe(&workspace);
                    assert!(initial.ai_button);
                    let focused = initial.focus.expect("initial Editor or Find focus");
                    for denied in [true, false] {
                        workspace.clipboard.policy.problem =
                            denied.then(|| "Fixture AI policy unavailable".into());
                        let current = ui.probe(&workspace);
                        assert_eq!(current.ai_button, !denied);
                        assert_eq!(
                            current.focus,
                            Some(focused.clone()),
                            "AI access visibility must preserve focus: standalone={standalone}, {size:?}, {design:?}, find={find}, denied={denied}"
                        );
                        let messages = ui.type_character(&workspace);
                        assert_eq!(messages.len(), 1, "typing stays in the current control");
                        let message = match &messages[0] {
                            Desktop::Editor(target, message) if standalone && *target == id => {
                                message
                            }
                            Desktop::ProjectFile(target, Message::Editor(message))
                                if !standalone && *target == id =>
                            {
                                message
                            }
                            _ => panic!("input must stay bound to its original Editor"),
                        };
                        assert!(if find {
                            matches!(message, editor_window::Message::SetFind(_))
                        } else {
                            matches!(message, editor_window::Message::Edit(_))
                        });
                    }
                }
            }
        }
    }
    assert_eq!(std::fs::read(&source).unwrap(), b"-- DRAFT\n");
}

impl Ui {
    fn operate(&mut self, workspace: &Workspace, operation: &mut dyn Operation) {
        let mut ui = UserInterface::build(
            workspace.view(self.owner),
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        ui.operate(&self.renderer, operation);
        self.cache = ui.into_cache();
    }

    fn apply(&mut self, workspace: &mut Workspace, task: Task<Desktop>) {
        let mut pending = vec![task];
        while let Some(task) = pending.pop() {
            let Some(mut stream) = iced_runtime::task::into_stream(task) else {
                continue;
            };
            while let Some(action) = block_on(stream.next()) {
                match action {
                    Action::Widget(mut operation) => loop {
                        self.operate(workspace, operation.as_mut());
                        let operation::Outcome::Chain(next) = operation.finish() else {
                            break;
                        };
                        operation = next;
                    },
                    Action::Output(message) => pending.push(workspace.update(message)),
                    _ => panic!("file completion only updates state or widgets"),
                }
            }
        }
    }

    fn probe(&mut self, workspace: &Workspace) -> Probe {
        let mut probe = Probe::default();
        self.operate(workspace, &mut probe);
        probe
    }

    fn type_character(&mut self, workspace: &Workspace) -> Vec<Desktop> {
        self.events(
            workspace,
            &[Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Character("!".into()),
                modified_key: Key::Character("!".into()),
                physical_key: key::Physical::Code(key::Code::Digit1),
                location: Location::Standard,
                modifiers: Modifiers::empty(),
                text: Some("!".into()),
                repeat: false,
            })],
            mouse::Cursor::Unavailable,
        )
    }

    fn events(
        &mut self,
        workspace: &Workspace,
        events: &[Event],
        cursor: mouse::Cursor,
    ) -> Vec<Desktop> {
        let mut ui = UserInterface::build(
            workspace.view(self.owner),
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let mut messages = Vec::new();
        let _ = ui.update(
            events,
            cursor,
            &mut self.renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        self.cache = ui.into_cache();
        messages
    }
}

#[test]
fn dismissing_lua_completion_returns_to_the_document_without_stealing_later_find_focus() {
    let scratch = crate::snippets::tests::Profile::new();
    let root = portable_editor_path(&scratch.0.canonicalize().unwrap()).unwrap();
    let source = root.join("dismiss.lua");
    std::fs::write(&source, "pri\n").unwrap();
    for standalone in [false, true] {
        let sizes = if standalone {
            [Size::new(600.0, 320.0), Size::new(1050.0, 660.0)]
        } else {
            [Size::new(520.0, 280.0), Size::new(1000.0, 640.0)]
        };
        for size in sizes {
            for design in [Design::Normal, Design::AtlantaFxPrimerLight] {
                let mut workspace = Workspace::default();
                workspace.window_settings.appearance.design = Some(design);
                let (owner, _) = workspace.open_window(false);
                let (id, loaded) = if standalone {
                    let id = window::Id::unique();
                    let (editor, loaded) = EditorWindow::with_file(source.clone());
                    workspace.editors.insert(id, editor);
                    (id, loaded.map(move |m| Desktop::Editor(id, m)))
                } else {
                    (
                        load_cut_editor(&mut workspace, owner, source.clone()),
                        Task::none(),
                    )
                };
                let edit = |message| {
                    if standalone {
                        Desktop::Editor(id, message)
                    } else {
                        Desktop::ProjectFile(id, Message::Editor(message))
                    }
                };
                let mut ui = Ui {
                    owner: if standalone { id } else { owner },
                    size,
                    renderer: Renderer::new(Font::DEFAULT, 16.0.into()),
                    cache: Cache::default(),
                };
                ui.apply(&mut workspace, loaded);
                for motion in [
                    iced::widget::text_editor::Motion::DocumentStart,
                    iced::widget::text_editor::Motion::End,
                ] {
                    let _ = workspace
                        .update(edit(editor_window::Message::Edit(EditAction::Move(motion))));
                }
                let focus = workspace.update(edit(editor_window::Message::HideFind));
                ui.apply(&mut workspace, focus);
                let document = ui.probe(&workspace).focus.expect("document focus");
                let _ = workspace.update(edit(editor_window::Message::CompleteLua));
                let probe = ui.probe(&workspace);
                assert!(probe.lua_item);
                // Scroll to the list in compact controls before clicking the real button.
                if let Some((controls, viewport, _)) = probe.controls {
                    let target = probe.dismiss.unwrap().center().y - viewport.center().y;
                    ui.apply(
                        &mut workspace,
                        iced::widget::operation::scroll_to(
                            controls,
                            iced::widget::operation::AbsoluteOffset {
                                x: None,
                                y: Some(target.max(0.0)),
                            },
                        ),
                    );
                }
                let probe = ui.probe(&workspace);
                let bounds = probe.dismiss.expect("Dismiss button");
                let position = bounds.center()
                    - probe
                        .controls
                        .map_or(iced::Vector::ZERO, |(_, viewport, translation)| {
                            assert!(viewport.contains(bounds.center() - translation));
                            translation
                        });
                let cursor = mouse::Cursor::Available(position);
                let messages = ui.events(
                    &workspace,
                    &[
                        Event::Mouse(mouse::Event::CursorMoved { position }),
                        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
                    ],
                    cursor,
                );
                assert!(messages.iter().any(|m| matches!(
                    m,
                    Desktop::Editor(_, editor_window::Message::DismissLua)
                        | Desktop::ProjectFile(
                            _,
                            Message::Editor(editor_window::Message::DismissLua)
                        )
                )));
                for message in messages {
                    let task = workspace.update(message);
                    ui.apply(&mut workspace, task);
                }
                assert_eq!(
                    ui.probe(&workspace).focus,
                    Some(document.clone()),
                    "Dismiss at {size:?}, {design:?}, standalone={standalone}"
                );
                assert_eq!(ui.type_character(&workspace).len(), 1);
                let find = workspace.update(edit(editor_window::Message::ShowFind));
                ui.apply(&mut workspace, find);
                let newer = ui.probe(&workspace).focus.expect("Find focus");
                assert_ne!(newer, document);
                let stale = workspace.update(edit(editor_window::Message::DismissLua));
                ui.apply(&mut workspace, stale);
                assert_eq!(ui.probe(&workspace).focus, Some(newer));
                assert_eq!(std::fs::read_to_string(&source).unwrap(), "pri\n");
            }
        }
    }
}

#[test]
fn save_completion_retains_document_focus_and_respects_a_later_tab_choice() {
    let scratch = crate::snippets::tests::Profile::new();
    let root = portable_editor_path(&scratch.0.canonicalize().unwrap()).unwrap();
    let source = root.join("focus-a.txt");
    let peer = root.join("focus-b.txt");
    for size in [Size::new(520.0, 280.0), Size::new(1000.0, 640.0)] {
        for design in [Design::Normal, Design::AtlantaFxPrimerLight] {
            for completion in [false, true] {
                let source = if completion {
                    source.with_extension("lua")
                } else {
                    source.clone()
                };
                let draft = if completion { "pri" } else { "DRAFT_A" };
                for conflict in [false, true] {
                    for switch_to_peer in [false, true] {
                        std::fs::write(&source, "AA\n").unwrap();
                        std::fs::write(&peer, "BB\n").unwrap();
                        let mut workspace = Workspace::default();
                        workspace.window_settings.appearance.design = Some(design);
                        let (owner, _) = workspace.open_window(false);
                        let a = load_cut_editor(&mut workspace, owner, source.clone());
                        let a_tab = workspace.windows[&owner].active_tab_id().unwrap();
                        let b = load_cut_editor(&mut workspace, owner, peer.clone());
                        let b_tab = workspace.windows[&owner].active_tab_id().unwrap();
                        let _ = workspace.update(Desktop::SelectTab(owner, a_tab));
                        let edit = |id, message| Desktop::ProjectFile(id, Message::Editor(message));
                        let _ = workspace.update(edit(
                            a,
                            editor_window::Message::Edit(EditAction::Edit(Edit::Paste(Arc::new(
                                draft.into(),
                            )))),
                        ));
                        if completion {
                            let _ = workspace.update(edit(a, editor_window::Message::CompleteLua));
                        }
                        let mut ui = Ui {
                            owner,
                            size,
                            renderer: Renderer::new(Font::DEFAULT, 16.0.into()),
                            cache: Cache::default(),
                        };
                        let focus = workspace.update(edit(a, editor_window::Message::HideFind));
                        ui.apply(&mut workspace, focus);
                        let initial = ui.probe(&workspace);
                        assert_eq!(initial.lua_item, completion);
                        let document = initial.focus.expect("initial document focus");
                        if conflict {
                            std::fs::write(&source, "OTHER_WRITER\n").unwrap();
                        }
                        let save = workspace.update(edit(a, editor_window::Message::Save));
                        let busy = ui.probe(&workspace);
                        assert_eq!(
                            busy.focus,
                            Some(document.clone()),
                            "focus during Save at {size:?}, {design:?}"
                        );
                        assert!(
                            busy.ai_button,
                            "keep the disabled AI row in place during Save"
                        );
                        assert!(
                            ui.type_character(&workspace).is_empty(),
                            "busy document does not accept edits"
                        );
                        let expected = if switch_to_peer {
                            let _ = workspace.update(Desktop::SelectTab(owner, b_tab));
                            let focus = workspace.update(edit(b, editor_window::Message::HideFind));
                            ui.apply(&mut workspace, focus);
                            ui.probe(&workspace).focus.expect("peer document focus")
                        } else {
                            document
                        };
                        ui.apply(&mut workspace, save);
                        assert_eq!(
                            ui.probe(&workspace).focus,
                            Some(expected),
                            "completion respects current focus at {size:?}, {design:?}, conflict={conflict}, peer={switch_to_peer}"
                        );
                        assert_eq!(workspace.project_file_needs_close(a), conflict);
                        let messages = ui.type_character(&workspace);
                        let target = if switch_to_peer { b } else { a };
                        assert!(
                            matches!(messages.as_slice(), [Desktop::ProjectFile(id, Message::Editor(editor_window::Message::Edit(_)))] if *id == target)
                        );
                        assert_eq!(
                            std::fs::read_to_string(&source).unwrap(),
                            if conflict {
                                "OTHER_WRITER\n".to_owned()
                            } else {
                                format!("{draft}\n")
                            }
                        );
                        assert_eq!(std::fs::read_to_string(&peer).unwrap(), "BB\n");
                    }
                }
            }
        }
    }
}
