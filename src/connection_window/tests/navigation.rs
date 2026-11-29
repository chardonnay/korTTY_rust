use super::*;
use iced::advanced::{clipboard, widget::Operation, widget::operation};
use iced::futures::{StreamExt as _, executor::block_on};
use iced::keyboard::{Event, Key, Location, Modifiers, key::Named};
use iced::widget::Id;
use iced::{Element, Font, Rectangle, Renderer, Size};
use iced_runtime::{Action, UserInterface, task, user_interface::Cache};

mod prompts;

#[derive(Default)]
struct Probe(Vec<(Option<Id>, bool, Rectangle)>);

struct Geometry {
    row_id: Id,
    viewport_id: Id,
    row: Option<Rectangle>,
    viewport: Option<(Rectangle, iced::Vector)>,
}
impl Operation for Geometry {
    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
        visit(self);
    }
    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id == Some(&self.row_id) {
            self.row = Some(bounds);
        }
    }
    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        _: Rectangle,
        offset: iced::Vector,
        _: &mut dyn operation::Scrollable,
    ) {
        if id == Some(&self.viewport_id) {
            self.viewport = Some((bounds, offset));
        }
    }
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
        self.0.push((id.cloned(), state.is_focused(), bounds));
    }
}

pub(super) fn view(window: &ConnectionWindow) -> Element<'_, Message> {
    use super::super::view::{HighlightChoices, ViewChoices};
    static THEMES: std::sync::LazyLock<crate::terminal_theme::Themes> =
        std::sync::LazyLock::new(crate::terminal_theme::Themes::default);
    window.view(ViewChoices {
        passwords: &[],
        passphrases: &[],
        keys: &[],
        temporary_keys: false,
        vault_unlocked: false,
        temporary_key_vault: None,
        ai_profiles: &[],
        java_ai_profiles: &[],
        ai_skills: &[],
        ai_agent_designs: &[],
        highlighting: HighlightChoices::default(),
        themes: &THEMES,
        terminal_style: Default::default(),
        journal_policy: Default::default(),
        logging_policy: Default::default(),
        incognito_allowed: true,
        serial_allowed: true,
        terminal_effects: Some(&Effect::ALL),
        default_paste_warning: Default::default(),
        default_paste_line_delay_ms: 0,
        minimum_paste_warning: PasteWarningMode::Off,
        isolation: Default::default(),
        local_isolation_default: Default::default(),
    })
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
    fn operate(&mut self, window: &ConnectionWindow, operation: &mut dyn Operation) {
        let mut ui = UserInterface::build(
            view(window),
            Size::new(940.0, 520.0),
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        ui.operate(&self.renderer, operation);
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
            let Action::Widget(mut operation) = effect else {
                panic!("navigation started external work");
            };
            loop {
                self.operate(window, operation.as_mut());
                let operation::Outcome::Chain(next) = operation.finish() else {
                    break;
                };
                operation = next;
            }
        }
    }
    fn focus(&mut self, window: &ConnectionWindow, id: Id) {
        self.operate(window, &mut operation::focusable::focus(id));
    }
    fn focused(&mut self, window: &ConnectionWindow) -> Option<Id> {
        let mut probe = Probe::default();
        self.operate(window, &mut probe);
        let focused: Vec<_> = probe
            .0
            .into_iter()
            .filter(|(_, focused, _)| *focused)
            .collect();
        assert!(focused.len() <= 1);
        focused.into_iter().next().and_then(|(id, _, _)| id)
    }
    fn key(
        &mut self,
        window: &ConnectionWindow,
        key: Key,
        modifiers: Modifiers,
        repeat: bool,
        text: Option<&str>,
    ) -> Vec<Message> {
        let mut ui = UserInterface::build(
            view(window),
            Size::new(940.0, 520.0),
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let mut messages = Vec::new();
        ui.update(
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
                    text: text.map(Into::into),
                    repeat,
                }),
                iced::Event::Keyboard(Event::ModifiersChanged(Modifiers::empty())),
            ],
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
            let task = window.update(message);
            self.apply(window, task);
        }
    }
}

#[test]
fn tree_keys_follow_visible_folders_and_keep_connect_explicit() {
    let profile = Profile::new();
    let mut store = Store::open(profile.path()).unwrap();
    let folder = store.create_group(None, "Folder").unwrap();
    let child = store.create_group(Some(&folder), "Nested").unwrap();
    let nested = store
        .save_in_group(connection("Nested target", ""), Some(&child))
        .unwrap();
    let loose = store.save(connection("Loose target", "")).unwrap();
    let mut window = ConnectionWindow::open(profile.path()).unwrap();
    let _ = window.update(Message::SelectGroup(folder.clone()));
    let mut ui = Ui::new();
    ui.apply(&window, window.navigation.focus_tree());
    ui.press(&mut window, Named::ArrowLeft, Modifiers::empty());
    assert!(window.collapsed.contains(&folder));
    assert!(
        !window
            .visible_row_keys()
            .contains(&RowKey::Connection(nested))
    );
    ui.press(&mut window, Named::ArrowRight, Modifiers::empty());
    assert!(!window.collapsed.contains(&folder));
    ui.press(&mut window, Named::ArrowRight, Modifiers::empty());
    assert_eq!(window.selection.single_group(), Some(child.as_str()));
    ui.press(&mut window, Named::ArrowRight, Modifiers::empty());
    assert_eq!(window.selection.single_connection(), Some(nested));
    ui.press(&mut window, Named::ArrowLeft, Modifiers::empty());
    assert_eq!(window.selection.single_group(), Some(child.as_str()));
    let _ = window.update(Message::Search("Loose*".into()));
    assert_eq!(window.visible_row_keys(), [RowKey::Connection(loose)]);
    ui.press(&mut window, Named::End, Modifiers::empty());
    assert_eq!(window.selection.single_connection(), Some(loose));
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
    assert!(window.draft.is_none());
    assert_eq!(Store::open(profile.path()).unwrap().connections().len(), 2);
}

#[test]
fn tree_range_focus_only_and_space_preserve_selection_and_ignore_repeats() {
    let profile = Profile::new();
    let mut store = Store::open(profile.path()).unwrap();
    let ids: Vec<_> = (0..40)
        .map(|index| {
            store
                .save(connection(&format!("Host {index:02}"), ""))
                .unwrap()
        })
        .collect();
    let mut window = ConnectionWindow::open(profile.path()).unwrap();
    let mut ui = Ui::new();
    ui.apply(&window, window.navigation.focus_tree());
    ui.press(&mut window, Named::Home, Modifiers::empty());
    ui.press(&mut window, Named::ArrowDown, Modifiers::SHIFT);
    assert_eq!(
        window.selection.connections().collect::<Vec<_>>(),
        vec![ids[0], ids[1]]
    );
    ui.press(&mut window, Named::End, Modifiers::COMMAND);
    let mut geometry = Geometry {
        row_id: window.navigation.row.clone(),
        viewport_id: window.navigation.viewport.clone(),
        row: None,
        viewport: None,
    };
    ui.operate(&window, &mut geometry);
    let row = geometry.row.unwrap();
    let (viewport, offset) = geometry.viewport.unwrap();
    assert!(offset.y > 0.0);
    assert!(row.y - offset.y >= viewport.y - 0.5);
    assert!(
        row.y + row.height - offset.y <= viewport.y + viewport.height + 0.5,
        "last row {row:?}, viewport {viewport:?}, offset {offset:?}"
    );
    assert_eq!(
        window.selection.connections().collect::<Vec<_>>(),
        vec![ids[0], ids[1]]
    );
    assert_eq!(window.navigation.lead, Some(RowKey::Connection(ids[39])));
    ui.press(&mut window, Named::Space, Modifiers::empty());
    assert_eq!(
        window.selection.connections().collect::<Vec<_>>(),
        vec![ids[0], ids[1], ids[39]]
    );
    assert!(
        ui.key(
            &window,
            Key::Named(Named::Space),
            Modifiers::empty(),
            true,
            None
        )
        .is_empty()
    );
    ui.press(&mut window, Named::Space, Modifiers::empty());
    assert_eq!(
        window.selection.connections().collect::<Vec<_>>(),
        vec![ids[0], ids[1]]
    );
    assert!(window.draft.is_none());
}

#[test]
fn parent_tab_actions_wrap_without_connecting_and_find_consumes_text_in_prompts() {
    let profile = Profile::new();
    let mut store = Store::open(profile.path()).unwrap();
    store.save(connection("Saved target", "test")).unwrap();
    let mut window = ConnectionWindow::open(profile.path()).unwrap();
    let mut ui = Ui::new();
    ui.press(&mut window, Named::Tab, Modifiers::SHIFT);
    let close = ui.focused(&window).unwrap();
    assert!(matches!(
        ui.key(
            &window,
            Key::Named(Named::Enter),
            Modifiers::empty(),
            false,
            None
        )
        .as_slice(),
        [Message::Close]
    ));
    ui.press(&mut window, Named::Tab, Modifiers::empty());
    let first = ui.focused(&window).unwrap();
    assert_ne!(first, close);
    ui.press(&mut window, Named::Tab, Modifiers::SHIFT);
    assert_eq!(ui.focused(&window), Some(close));
    ui.focus(&window, window.navigation.search.clone());
    ui.press(&mut window, Named::Enter, Modifiers::empty());
    assert_ne!(ui.focused(&window), Some(window.navigation.search.clone()));
    let messages = ui.key(
        &window,
        Key::Character("f".into()),
        Modifiers::COMMAND,
        false,
        Some("f"),
    );
    assert!(matches!(messages.as_slice(), [Message::FocusSearch]));
    for message in messages {
        let task = window.update(message);
        ui.apply(&window, task);
    }
    assert_eq!(ui.focused(&window), Some(window.navigation.search.clone()));
    let _ = window.update(Message::NewGroup);
    ui.apply(
        &window,
        iced_runtime::task::effect(Action::widget(operation::focusable::focus_next())),
    );
    let mut prompt_focus = Probe::default();
    ui.operate(&window, &mut prompt_focus);
    assert!(prompt_focus.0.iter().any(|(id, focused, _)| id.as_ref()
        == Some(&window.navigation.field_id("folder-name"))
        && *focused));
    let before = match &window.folder {
        Some(FolderDialog::Create { name, .. }) => name.clone(),
        _ => panic!("expected folder draft"),
    };
    let messages = ui.key(
        &window,
        Key::Character("f".into()),
        Modifiers::COMMAND,
        false,
        Some("f"),
    );
    assert!(matches!(messages.as_slice(), [Message::FocusSearch]));
    for message in messages {
        assert!(task::into_stream(window.update(message)).is_none());
    }
    assert!(matches!(&window.folder, Some(FolderDialog::Create { name, .. }) if name == &before));
    assert!(window.query.is_empty());
}

#[test]
fn stale_tree_events_are_ignored_during_prompts_and_after_filter_changes() {
    let profile = Profile::new();
    let mut store = Store::open(profile.path()).unwrap();
    let id = store.save(connection("Saved target", "")).unwrap();
    let mut window = ConnectionWindow::open(profile.path()).unwrap();
    let _ = window.update(Message::Search("missing".into()));
    assert!(
        task::into_stream(window.update(Message::NavigateSelection(
            RowKey::Connection(id),
            Modifiers::empty(),
            false
        )))
        .is_none()
    );
    assert_eq!(window.navigation.lead, None);
    let _ = window.update(Message::Search(String::new()));
    let _ = window.update(Message::NewGroup);
    assert!(
        task::into_stream(window.update(Message::NavigateSelection(
            RowKey::Connection(id),
            Modifiers::empty(),
            false
        )))
        .is_none()
    );
    assert_eq!(window.navigation.lead, None);
}

#[test]
fn keyboard_tree_preserves_local_exclusivity_and_shared_folder_navigation() {
    let profile = Profile::new();
    let mut store = Store::open(profile.path()).unwrap();
    let ssh = store.save(connection("SSH target", "")).unwrap();
    let local = store
        .save_local(
            serde_json::from_value(serde_json::json!({
                "id": 0, "name": "Local target", "emulation": "xterm-256color"
            }))
            .unwrap(),
        )
        .unwrap();
    let mut window = ConnectionWindow::open(profile.path()).unwrap();
    let mut ui = Ui::new();
    let _ = window.update(Message::Select(ssh));
    ui.apply(&window, window.navigation.focus_tree());
    let task = window.update(Message::NavigateSelection(
        RowKey::Local(local),
        Modifiers::SHIFT,
        false,
    ));
    ui.apply(&window, task);
    assert_eq!(window.selection.single_local(), Some(local));
    assert_eq!(window.selection.connections().count(), 0);
    ui.press(&mut window, Named::Space, Modifiers::empty());
    assert!(!window.selection.contains(&RowKey::Local(local)));
    ui.press(&mut window, Named::Space, Modifiers::empty());
    assert_eq!(window.selection.single_local(), Some(local));

    let shared_file = profile.0.join("shared.xml");
    fs::write(&shared_file, r#"<connections><connection id="one"><name>Shared target</name><host>shared.invalid</host><username>operator</username><group>Team</group></connection></connections>"#).unwrap();
    let settings = teamwork::Settings {
        sources: vec![teamwork::Source {
            location: shared_file.to_str().unwrap().into(),
            enabled: true,
            kind: teamwork::SourceKind::File,
            check_interval_minutes: teamwork::DEFAULT_CHECK_INTERVAL_MINUTES,
        }],
        ..Default::default()
    };
    let catalog =
        teamwork::Catalog::default().refreshed(&settings.active_sources(true, &[]).unwrap());
    window.set_teamwork(catalog, None);
    let _ = window.update(Message::Scope(Scope::Teamwork));
    ui.apply(&window, window.navigation.focus_tree());
    ui.press(&mut window, Named::End, Modifiers::empty());
    assert!(window.selection.single_shared().is_some());
    ui.press(&mut window, Named::ArrowLeft, Modifiers::empty());
    assert!(matches!(&window.navigation.lead, Some(RowKey::SharedGroup(path)) if path == "team"));
    ui.press(&mut window, Named::ArrowLeft, Modifiers::empty());
    assert!(window.shared_collapsed.contains("team"));
    ui.press(&mut window, Named::ArrowRight, Modifiers::empty());
    ui.press(&mut window, Named::ArrowRight, Modifiers::empty());
    assert!(window.selection.single_shared().is_some());
}
