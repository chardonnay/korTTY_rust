use super::*;
use crate::workspace::Workspace;
use iced::advanced::{clipboard, widget::Operation, widget::operation};
use iced::futures::{StreamExt, executor::block_on};
use iced::keyboard::{Event, Key, Location, Modifiers, key, key::Named};
use iced::{Font, Rectangle, Renderer, Size, Task};
use iced_runtime::{Action, UserInterface, user_interface::Cache};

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

    fn apply(&mut self, workspace: &Workspace, owner: window::Id, task: Task<Message>) {
        let Some(mut stream) = iced_runtime::task::into_stream(task) else {
            return;
        };
        while let Some(effect) = block_on(stream.next()) {
            let Action::Widget(mut operation) = effect else {
                panic!("review traversal must only change widget focus");
            };
            let mut ui = UserInterface::build(
                workspace.view(owner),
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
    }

    fn press(
        &mut self,
        workspace: &Workspace,
        owner: window::Id,
        named: Named,
        modifiers: Modifiers,
        repeat: bool,
    ) -> Vec<Message> {
        self.press_status(workspace, owner, named, modifiers, repeat)
            .0
    }

    fn press_status(
        &mut self,
        workspace: &Workspace,
        owner: window::Id,
        named: Named,
        modifiers: Modifiers,
        repeat: bool,
    ) -> (Vec<Message>, Vec<iced::event::Status>) {
        let key = Key::Named(named);
        let mut ui = UserInterface::build(
            workspace.view(owner),
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let mut messages = Vec::new();
        let (_, statuses) = ui.update(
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
        (messages, statuses)
    }

    fn tab(&mut self, workspace: &mut Workspace, owner: window::Id, backwards: bool) {
        let modifiers = if backwards {
            Modifiers::SHIFT
        } else {
            Modifiers::empty()
        };
        assert!(
            self.press(workspace, owner, Named::Tab, modifiers, false)
                .is_empty()
        );
        let task = workspace.key(
            owner,
            Key::Named(Named::Tab),
            Location::Standard,
            modifiers,
            None,
        );
        self.apply(workspace, owner, task);
    }

    fn pointer(
        &mut self,
        workspace: &Workspace,
        owner: window::Id,
        request: u64,
        pressed: bool,
    ) -> Vec<Message> {
        struct Target {
            id: Id,
            bounds: Option<Rectangle>,
        }
        impl Operation for Target {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                operate(self);
            }
            fn focusable(
                &mut self,
                id: Option<&Id>,
                bounds: Rectangle,
                _: &mut dyn operation::Focusable,
            ) {
                if id == Some(&self.id) {
                    self.bounds = Some(bounds);
                }
            }
        }
        let mut target = Target {
            id: action_id(owner, request, true),
            bounds: None,
        };
        let mut ui = UserInterface::build(
            workspace.view(owner),
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        ui.operate(&self.renderer, &mut target);
        let cursor = iced::mouse::Cursor::Available(
            target.bounds.expect("visible approval action").center(),
        );
        let event = if pressed {
            iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left)
        } else {
            iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left)
        };
        let mut messages = Vec::new();
        let _ = ui.update(
            &[iced::Event::Mouse(event)],
            cursor,
            &mut self.renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        self.cache = ui.into_cache();
        messages
    }

    fn focused(&mut self, workspace: &Workspace, owner: window::Id) -> Option<Id> {
        struct Probe {
            focused: Vec<Id>,
            viewport: Rectangle,
        }
        impl Operation for Probe {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                operate(self);
            }
            fn focusable(
                &mut self,
                id: Option<&Id>,
                bounds: Rectangle,
                state: &mut dyn operation::Focusable,
            ) {
                if state.is_focused() {
                    assert!(bounds.x >= 0.0 && bounds.y >= 0.0);
                    assert!(bounds.x + bounds.width <= self.viewport.width);
                    assert!(bounds.y + bounds.height <= self.viewport.height);
                    self.focused
                        .push(id.cloned().expect("review action identity"));
                }
            }
        }
        let mut probe = Probe {
            focused: Vec::new(),
            viewport: Rectangle::with_size(self.size),
        };
        let mut ui = UserInterface::build(
            workspace.view(owner),
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        ui.operate(&self.renderer, &mut probe);
        self.cache = ui.into_cache();
        assert!(probe.focused.len() <= 1);
        probe.focused.pop()
    }
}

fn close_all_tab(workspace: &mut Workspace, owner: window::Id) -> u64 {
    use crate::session::{GridSize, IbmKind, Session};
    let session = workspace.store_session(
        Session::disconnected_ibm(IbmKind::Tn3270e),
        GridSize::default(),
        14,
    );
    workspace.add_tab(owner, session);
    workspace.windows[&owner].tab().unwrap().id
}

fn open_close_all(workspace: &mut Workspace, owner: window::Id) -> window::Id {
    let _ = workspace.request_close_all_tabs(owner);
    workspace.close_all_dialog_for_owner(owner).unwrap()
}

#[test]
fn close_all_summary_keyboard_cycle_keeps_cancel_and_approval_separate() {
    use crate::workspace::close_all_dialog::Message as Choice;
    for size in [Size::new(410.0, 205.0), Size::new(475.0, 220.0)] {
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        close_all_tab(&mut workspace, owner);
        close_all_tab(&mut workspace, owner);
        let dialog = open_close_all(&mut workspace, owner);
        let mut ui = Ui::new(size);
        ui.tab(&mut workspace, dialog, false);
        let cancel = ui.focused(&workspace, dialog).unwrap();
        for (backwards, expected) in [(false, true), (false, false), (true, true), (true, false)] {
            ui.tab(&mut workspace, dialog, backwards);
            assert_eq!(
                ui.focused(&workspace, dialog) == Some(cancel.clone()),
                !expected
            );
            for key in [Named::Enter, Named::Space] {
                let (messages, status) =
                    ui.press_status(&workspace, dialog, key, Modifiers::empty(), false);
                assert_eq!(status, [iced::event::Status::Captured]);
                assert!(
                    matches!(messages.as_slice(), [Message::CloseAllDialog(id, Choice::Decide(answer))] if *id == dialog && *answer == expected)
                );
                let (messages, status) =
                    ui.press_status(&workspace, dialog, key, Modifiers::empty(), true);
                assert!(messages.is_empty());
                assert_eq!(status, [iced::event::Status::Captured]);
                assert!(
                    ui.press(&workspace, dialog, key, Modifiers::CTRL, false)
                        .is_empty()
                );
            }
        }
        assert_eq!(workspace.windows[&owner].tabs.len(), 2);
        assert!(!workspace.has_recently_closed_entries());
        let messages = ui.press(&workspace, dialog, Named::Enter, Modifiers::empty(), false);
        let _ = workspace.update(messages.into_iter().next().unwrap());
        assert!(workspace.close_all_dialog_for_owner(owner).is_none());
        assert_eq!(workspace.windows[&owner].tabs.len(), 2);
        assert!(!workspace.has_recently_closed_entries());
    }
}

#[test]
fn close_all_summary_keeps_default_enter_fresh_and_ignores_obsolete_decisions() {
    let mut workspace = Workspace::default();
    let (owner, _) = workspace.open_window(false);
    let (other, _) = workspace.open_window(false);
    close_all_tab(&mut workspace, owner);
    close_all_tab(&mut workspace, owner);
    let untouched = close_all_tab(&mut workspace, other);
    let old = open_close_all(&mut workspace, owner);
    let mut ui = Ui::new(Size::new(410.0, 205.0));
    ui.tab(&mut workspace, old, true);
    let stale = ui
        .press(&workspace, old, Named::Enter, Modifiers::empty(), false)
        .pop()
        .unwrap();
    let _ = workspace.update(Message::Key(
        old,
        Key::Named(Named::Escape),
        Location::Standard,
        Modifiers::empty(),
        None,
    ));
    let current = open_close_all(&mut workspace, owner);
    assert!(
        ui.press(&workspace, current, Named::Space, Modifiers::empty(), false)
            .is_empty()
    );
    assert_eq!(ui.focused(&workspace, current), None);
    let _ = workspace.update(stale);
    for message in [
        Message::RepeatedKey(
            current,
            Key::Named(Named::Enter),
            Location::Standard,
            Modifiers::empty(),
            None,
        ),
        Message::Key(
            current,
            Key::Named(Named::Enter),
            Location::Standard,
            Modifiers::CTRL,
            None,
        ),
    ] {
        let _ = workspace.update(message);
    }
    assert_eq!(workspace.close_all_dialog_for_owner(owner), Some(current));
    assert_eq!(workspace.windows[&owner].tabs.len(), 2);
    assert!(!workspace.has_recently_closed_entries());
    let late = close_all_tab(&mut workspace, owner);
    let (messages, status) =
        ui.press_status(&workspace, current, Named::Enter, Modifiers::empty(), false);
    assert!(messages.is_empty());
    assert_eq!(status, [iced::event::Status::Ignored]);
    let _ = workspace.update(Message::Key(
        current,
        Key::Named(Named::Enter),
        Location::Standard,
        Modifiers::empty(),
        None,
    ));
    assert!(workspace.close_all_dialog_for_owner(owner).is_none());
    assert_eq!(workspace.windows[&owner].tabs.len(), 1);
    assert_eq!(workspace.windows[&owner].tab().unwrap().id, late);
    assert_eq!(workspace.windows[&other].tab().unwrap().id, untouched);
    assert!(workspace.has_recently_closed_entries());
}

fn decision(messages: &[Message], owner: window::Id, request: u64, confirmed: bool) {
    assert!(
        matches!(messages, [Message::ConfirmSerialClose(id, epoch, answer)]
        if *id == owner && *epoch == request && *answer == confirmed)
    );
}

#[test]
fn close_review_cycles_visible_actions_and_only_activates_the_focused_fresh_key() {
    for size in [Size::new(640.0, 400.0), Size::new(1000.0, 640.0)] {
        for action in [
            SerialClose::Quit,
            SerialClose::Window,
            SerialClose::Tab(1),
            SerialClose::TabBatch(2),
        ] {
            let mut workspace = Workspace::default();
            let (owner, _) = workspace.open_window(false);
            workspace
                .windows
                .get_mut(&owner)
                .unwrap()
                .pending_serial_close = Some((31, action));
            let mut ui = Ui::new(size);
            assert!(
                ui.press(&workspace, owner, Named::Enter, Modifiers::empty(), false)
                    .is_empty()
            );
            for backwards in [false, true] {
                // Forward finishes on Continue; reverse therefore starts on Cancel.
                for expected in [false, true, false, true] {
                    ui.tab(&mut workspace, owner, backwards);
                    assert_eq!(
                        ui.focused(&workspace, owner),
                        Some(action_id(owner, 31, expected))
                    );
                    for named in [Named::Enter, Named::Space] {
                        decision(
                            &ui.press(&workspace, owner, named, Modifiers::empty(), false),
                            owner,
                            31,
                            expected,
                        );
                        assert!(
                            ui.press(&workspace, owner, named, Modifiers::empty(), true)
                                .is_empty()
                        );
                        assert!(
                            ui.press(&workspace, owner, named, Modifiers::CTRL, false)
                                .is_empty()
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn a_pointer_press_cannot_be_released_as_approval_of_a_renewed_review() {
    let mut workspace = Workspace::default();
    let (owner, _) = workspace.open_window(false);
    workspace
        .windows
        .get_mut(&owner)
        .unwrap()
        .pending_serial_close = Some((51, SerialClose::Window));
    let mut ui = Ui::new(Size::new(640.0, 400.0));
    assert!(ui.pointer(&workspace, owner, 51, true).is_empty());
    workspace
        .windows
        .get_mut(&owner)
        .unwrap()
        .pending_serial_close = Some((52, SerialClose::Window));
    assert!(ui.pointer(&workspace, owner, 52, false).is_empty());
    assert!(
        ui.press(&workspace, owner, Named::Enter, Modifiers::empty(), false)
            .is_empty()
    );
    assert!(ui.pointer(&workspace, owner, 52, true).is_empty());
    decision(&ui.pointer(&workspace, owner, 52, false), owner, 52, true);
}

#[test]
fn renewed_and_other_owner_reviews_cannot_inherit_or_receive_old_approval_focus() {
    let mut workspace = Workspace::default();
    let (owner, _) = workspace.open_window(false);
    let (other, _) = workspace.open_window(false);
    for id in [owner, other] {
        workspace.windows.get_mut(&id).unwrap().pending_serial_close =
            Some((41, SerialClose::Window));
    }
    let mut ui = Ui::new(Size::new(640.0, 400.0));
    ui.tab(&mut workspace, owner, true);
    assert_eq!(
        ui.focused(&workspace, owner),
        Some(action_id(owner, 41, true))
    );
    workspace
        .windows
        .get_mut(&owner)
        .unwrap()
        .pending_serial_close = Some((42, SerialClose::Window));
    assert!(
        ui.press(&workspace, owner, Named::Enter, Modifiers::empty(), false)
            .is_empty()
    );
    assert_eq!(ui.focused(&workspace, owner), None);
    let stale_scope = dialog_design::focus::cycle(scope(owner, 41), true);
    ui.apply(&workspace, owner, stale_scope);
    assert_eq!(ui.focused(&workspace, owner), None);
    let _ = workspace.update(Message::ConfirmSerialClose(owner, 41, true));
    assert_eq!(
        workspace.windows[&owner].pending_serial_close.unwrap().0,
        42
    );
    ui.tab(&mut workspace, owner, false);
    decision(
        &ui.press(&workspace, owner, Named::Enter, Modifiers::empty(), false),
        owner,
        42,
        false,
    );
    ui.apply(
        &workspace,
        other,
        dialog_design::focus::cycle(scope(owner, 42), true),
    );
    assert_eq!(ui.focused(&workspace, other), None);
    assert!(
        ui.press(&workspace, other, Named::Enter, Modifiers::empty(), false)
            .is_empty()
    );
    ui.tab(&mut workspace, other, true);
    decision(
        &ui.press(&workspace, other, Named::Space, Modifiers::empty(), false),
        other,
        41,
        true,
    );
}
