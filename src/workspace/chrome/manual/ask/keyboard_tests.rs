use iced::advanced::{clipboard, widget::Operation, widget::operation};
use iced::futures::{StreamExt as _, executor::block_on};
use iced::keyboard::{Key, Modifiers, key, key::Named};
use iced::{Font, Rectangle, Renderer, Size, Vector, window};
use iced_runtime::{Action, UserInterface, task, user_interface::Cache};

use super::*;
use crate::workspace::{Message as Desktop, Workspace, chrome::Message as Chrome};

struct Ui {
    renderer: Renderer,
    cache: Cache,
    size: Size,
}

#[derive(Default)]
struct Focus {
    controls: Vec<(Option<Id>, Rectangle, bool)>,
    viewport_id: Option<Id>,
    viewport: Option<Rectangle>,
    translation: Vector,
}

impl Operation for Focus {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn focusable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        self.controls
            .push((id.cloned(), bounds, state.is_focused()));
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
            self.viewport = Some(bounds);
            self.translation = translation;
        }
    }
}

impl Ui {
    fn new(size: Size) -> Self {
        Self {
            renderer: Renderer::new(Font::DEFAULT, 16.0.into()),
            cache: Cache::default(),
            size,
        }
    }

    fn apply(&mut self, workspace: &mut Workspace, id: window::Id, task: Task<Desktop>) {
        let Some(mut stream) = task::into_stream(task) else {
            return;
        };
        while let Some(action) = block_on(stream.next()) {
            match action {
                Action::Widget(mut operation) => {
                    let mut ui = UserInterface::build(
                        workspace.manual_view(id).unwrap(),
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
                Action::Output(message) => {
                    let next = workspace.update(message);
                    self.apply(workspace, id, next);
                }
                _ => panic!("manual keyboard tasks only update their widgets or quota"),
            }
        }
    }

    fn probe(&mut self, workspace: &Workspace, id: window::Id) -> Focus {
        let reader = workspace.chrome.manual.window.as_ref().unwrap();
        let mut focus = Focus {
            viewport_id: Some(reader.ask_navigation.viewport.clone()),
            ..Focus::default()
        };
        let mut ui = UserInterface::build(
            workspace.manual_view(id).unwrap(),
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        ui.operate(&self.renderer, &mut focus);
        self.cache = ui.into_cache();
        focus
    }

    fn tab(&mut self, workspace: &mut Workspace, id: window::Id, backwards: bool) {
        let modifiers = if backwards {
            Modifiers::SHIFT
        } else {
            Modifiers::empty()
        };
        let task = workspace.key(
            id,
            Key::Named(Named::Tab),
            iced::keyboard::Location::Standard,
            modifiers,
            Some("\t"),
        );
        self.apply(workspace, id, task);
    }

    fn press(
        &mut self,
        workspace: &Workspace,
        id: window::Id,
        key: Key,
        text: Option<&str>,
        repeat: bool,
    ) -> Vec<Desktop> {
        let mut ui = UserInterface::build(
            workspace.manual_view(id).unwrap(),
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let mut messages = Vec::new();
        let _ = ui.update(
            &[iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key: key.clone(),
                modified_key: key,
                physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
                location: iced::keyboard::Location::Standard,
                modifiers: Modifiers::empty(),
                text: text.map(Into::into),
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
}

fn open() -> (Workspace, window::Id, Task<Desktop>) {
    let mut workspace = Workspace::default();
    workspace.set_test_ai_configuration(serde_json::from_value(serde_json::json!({
        "general":{"features_enabled":true},
        "profiles":{"profiles":[{"id":1,"name":"Manual keyboard fixture","endpoint":"127.0.0.1:9","model":"fixture"}],"default":1,"last_id":1}
    })).unwrap());
    let _ = workspace.show_manual();
    let reader = workspace.chrome.manual.window.as_mut().unwrap();
    reader.history_loaded = false;
    reader.question_history = crate::workspace::question_history::History::default();
    reader
        .question_history
        .record("How do SSH pins work? Second".into());
    reader
        .question_history
        .record("How does SFTP work? First".into());
    let id = reader.id;
    let task = workspace.update_manual(id, ManualEvent::OpenAsk);
    (workspace, id, task)
}

fn focused(focus: &Focus) -> &(Option<Id>, Rectangle, bool) {
    let mut focused = focus.controls.iter().filter(|(_, _, focused)| *focused);
    let first = focused.next().expect("one focused control");
    assert!(focused.next().is_none(), "focus stays exclusive");
    first
}

#[test]
fn history_is_keyboard_reachable_and_recall_focuses_input_without_review_or_send() {
    for size in [Size::new(600.0, 375.0), Size::new(1120.0, 820.0)] {
        let (mut workspace, id, task) = open();
        let mut ui = Ui::new(size);
        ui.apply(&mut workspace, id, task);
        let input = workspace
            .chrome
            .manual
            .window
            .as_ref()
            .unwrap()
            .ask_input
            .clone();
        let history = workspace
            .chrome
            .manual
            .window
            .as_ref()
            .unwrap()
            .ask_navigation
            .history
            .clone();
        assert_eq!(focused(&ui.probe(&workspace, id)).0.as_ref(), Some(&input));
        assert_eq!(
            ui.probe(&workspace, id).controls.len(),
            3,
            "only input, Back and history are enabled"
        );
        ui.tab(&mut workspace, id, true);
        assert_eq!(
            focused(&ui.probe(&workspace, id)).0.as_ref(),
            Some(&history)
        );
        assert!(
            ui.press(&workspace, id, Key::Named(Named::Space), Some(" "), false)
                .is_empty()
        );
        assert!(
            ui.press(&workspace, id, Key::Named(Named::ArrowDown), None, false)
                .is_empty()
        );
        let messages = ui.press(&workspace, id, Key::Named(Named::Enter), None, false);
        assert!(
            matches!(messages.as_slice(),[Desktop::Chrome(Chrome::Manual(_,ManualEvent::Ask(Event::Recall(question))))] if question.ends_with("Second"))
        );
        let task = workspace.update(messages.into_iter().next().unwrap());
        ui.apply(&mut workspace, id, task);
        assert_eq!(focused(&ui.probe(&workspace, id)).0.as_ref(), Some(&input));
        let messages = ui.press(&workspace, id, Key::Character("x".into()), Some("x"), false);
        assert!(
            matches!(messages.as_slice(),[Desktop::Chrome(Chrome::Manual(_,ManualEvent::Ask(Event::Question(question))))] if question.ends_with("Secondx"))
        );
        let reader = workspace.chrome.manual.window.as_ref().unwrap();
        assert!(reader.ask.review.is_none() && reader.ask.pending.is_none());
        assert_eq!(reader.question_history.entries().len(), 2);
    }
}

#[test]
fn reviewed_send_and_busy_cancel_are_separate_nonrepeating_reachable_actions() {
    let _exclusive = crate::local_ai::test_support::exclusive_run();
    for size in [Size::new(600.0, 375.0), Size::new(1120.0, 820.0)] {
        let (mut workspace, id, task) = open();
        let mut ui = Ui::new(size);
        ui.apply(&mut workspace, id, task);
        let _ = workspace.update_manual(
            id,
            ManualEvent::Ask(Event::Question("How does SFTP handle conflicts?".into())),
        );
        let task = workspace.update_manual(id, ManualEvent::Ask(Event::Review));
        ui.apply(&mut workspace, id, task);
        assert!(
            workspace
                .chrome
                .manual
                .window
                .as_ref()
                .unwrap()
                .ask
                .pending
                .is_none()
        );
        assert_eq!(ui.probe(&workspace, id).controls.len(), 6);
        ui.tab(&mut workspace, id, true);
        let focus = ui.probe(&workspace, id);
        let bounds = focused(&focus).1;
        let viewport = focus.viewport.unwrap();
        assert!(bounds.y - focus.translation.y >= viewport.y - 1.0);
        assert!(
            bounds.y + bounds.height - focus.translation.y <= viewport.y + viewport.height + 1.0
        );
        assert!(
            ui.press(&workspace, id, Key::Named(Named::Enter), None, true)
                .is_empty()
        );
        let messages = ui.press(&workspace, id, Key::Named(Named::Enter), None, false);
        assert!(matches!(
            messages.as_slice(),
            [Desktop::Chrome(Chrome::Manual(
                _,
                ManualEvent::Ask(Event::Send(_))
            ))]
        ));
        // A held model worker is a test double. The real mounted busy view must
        // replace approval with cancellation and drop the old approval focus.
        workspace.chrome.manual.window.as_mut().unwrap().ask.pending = Some(Cancel::test_handle());
        let focus = ui.probe(&workspace, id);
        assert_eq!(
            focus.controls.len(),
            2,
            "only Back and Cancel remain available"
        );
        assert!(focus.controls.iter().all(|(_, _, focused)| !focused));
        ui.tab(&mut workspace, id, true);
        assert!(
            ui.press(&workspace, id, Key::Named(Named::Enter), None, true)
                .is_empty()
        );
        let messages = ui.press(&workspace, id, Key::Named(Named::Enter), None, false);
        assert!(matches!(
            messages.as_slice(),
            [Desktop::Chrome(Chrome::Manual(
                _,
                ManualEvent::Ask(Event::Stop)
            ))]
        ));
    }
}

#[test]
fn answer_source_actions_reveal_and_navigate_only_the_current_reviewed_excerpt() {
    let _exclusive = crate::local_ai::test_support::exclusive_run();
    let (mut workspace, id, task) = open();
    let mut ui = Ui::new(Size::new(600.0, 375.0));
    ui.apply(&mut workspace, id, task);
    let _ = workspace.update_manual(
        id,
        ManualEvent::Ask(Event::Question("How does SFTP handle conflicts?".into())),
    );
    let task = workspace.update_manual(id, ManualEvent::Ask(Event::Review));
    ui.apply(&mut workspace, id, task);
    let reader = workspace.chrome.manual.window.as_mut().unwrap();
    let review = reader.ask.review.as_ref().unwrap();
    let index = review.evidence.sources.len() - 1;
    let expected = review.evidence.sources[index].location.clone();
    reader.ask.answer = Some("Reviewed answer [1]".into());
    reader.query = "previous manual search".into();
    ui.tab(&mut workspace, id, true);
    let messages = ui.press(&workspace, id, Key::Named(Named::Enter), None, false);
    assert!(
        matches!(messages.as_slice(),[Desktop::Chrome(Chrome::Manual(_,ManualEvent::Ask(Event::Source(_, source))))] if *source==index)
    );
    let _ = workspace.update(messages.into_iter().next().unwrap());
    let reader = workspace.chrome.manual.window.as_ref().unwrap();
    assert!(!reader.asking && reader.query.is_empty());
    assert_eq!(reader.target.as_ref(), Some(&expected));
}
