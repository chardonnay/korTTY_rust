use super::*;
use crate::connection_window::navigation::PromptAction;
use iced::advanced::{clipboard, widget::Operation, widget::operation};
use iced::futures::{StreamExt as _, executor::block_on};
use iced::keyboard::{Event, Key, Location, Modifiers, key::Named};
use iced::widget::Id;
use iced::{Font, Rectangle, Renderer, Size, Vector};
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
}
impl Ui {
    fn new() -> Self {
        Self {
            renderer: Renderer::new(Font::DEFAULT, 16.0.into()),
            cache: Cache::default(),
            themes: Default::default(),
            size: Size::new(640.0, 430.0),
        }
    }
    fn operate(&mut self, window: &ConnectionWindow, op: &mut dyn Operation) {
        let mut ui = UserInterface::build(
            keyboard_editor_view(window, &self.themes, &[]),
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
            keyboard_editor_view(window, &self.themes, &[]),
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
        assert_eq!(ui.focused(&window).1, None);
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
