use super::*;
use crate::connection_window::navigation::PromptAction;

fn open(ui: &mut Ui, window: &mut ConnectionWindow, message: Message) {
    let task = window.update(message);
    ui.apply(window, task);
}

fn focus_control(ui: &mut Ui, window: &mut ConnectionWindow, name: &str) {
    let target = window.navigation.field_id(name);
    let mut probe = Probe::default();
    ui.operate(window, &mut probe);
    for _ in 0..=probe.0.len() {
        if ui.focused(window) == Some(target.clone()) {
            return;
        }
        ui.press(window, Named::Tab, Modifiers::empty());
    }
    panic!("prompt control was not reachable: {name}");
}

fn pending(ui: &mut Ui, window: &ConnectionWindow) -> Message {
    let mut messages = ui.key(
        window,
        Key::Named(Named::Enter),
        Modifiers::empty(),
        false,
        None,
    );
    assert_eq!(messages.len(), 1);
    messages.pop().unwrap()
}

fn assert_prompt_visible(ui: &mut Ui, window: &ConnectionWindow) {
    struct Visible {
        list: Id,
        bounds: Option<(Rectangle, iced::Vector)>,
        focused: Option<Rectangle>,
    }
    impl Operation for Visible {
        fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
            visit(self);
        }
        fn focusable(
            &mut self,
            _: Option<&Id>,
            bounds: Rectangle,
            state: &mut dyn operation::Focusable,
        ) {
            if state.is_focused() {
                self.focused = Some(bounds);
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
            if id == Some(&self.list) {
                self.bounds = Some((bounds, offset));
            }
        }
    }
    let mut probe = Visible {
        list: window.navigation.inspector.clone(),
        bounds: None,
        focused: None,
    };
    ui.operate(window, &mut probe);
    let (viewport, offset) = probe.bounds.unwrap();
    let control = probe.focused.unwrap();
    assert!(
        control.y - offset.y >= viewport.y - 0.5,
        "{control:?}, {viewport:?}, {offset:?}"
    );
    assert!(
        control.y + control.height - offset.y <= viewport.y + viewport.height + 0.5,
        "{control:?}, {viewport:?}, {offset:?}"
    );
}

#[test]
fn folder_name_cycle_persists_explicitly_and_rejects_a_previous_dialog_ticket() {
    let profile = Profile::new();
    let mut window = ConnectionWindow::open(profile.path()).unwrap();
    let mut ui = Ui::new();
    open(&mut ui, &mut window, Message::NewGroup);
    assert_eq!(
        ui.focused(&window),
        Some(window.navigation.field_id("folder-name"))
    );
    ui.press(&mut window, Named::Tab, Modifiers::empty());
    assert_eq!(
        ui.focused(&window),
        Some(window.navigation.field_id("Cancel"))
    );
    ui.press(&mut window, Named::Tab, Modifiers::empty());
    assert_eq!(
        ui.focused(&window),
        Some(window.navigation.field_id("folder-name"))
    );
    open(
        &mut ui,
        &mut window,
        Message::GroupName("Created with keyboard".into()),
    );
    focus_control(&mut ui, &mut window, "Create");
    let stale = pending(&mut ui, &window);
    complete_persisted(&mut window, stale.clone());
    assert!(
        Store::open(profile.path())
            .unwrap()
            .has_group("Created with keyboard")
    );
    open(&mut ui, &mut window, Message::NewGroup);
    open(
        &mut ui,
        &mut window,
        Message::GroupName("Second draft".into()),
    );
    assert!(task::into_stream(window.update(stale)).is_none());
    assert!(
        !Store::open(profile.path())
            .unwrap()
            .has_group("Second draft")
    );
    focus_control(&mut ui, &mut window, "Cancel");
    let cancel = pending(&mut ui, &window);
    open(&mut ui, &mut window, cancel);
    assert!(window.folder.is_none());
}

#[test]
fn delete_review_defaults_to_cancel_and_requires_its_current_confirmation() {
    let profile = Profile::new();
    let mut store = Store::open(profile.path()).unwrap();
    let first = store.save(connection("First target", "")).unwrap();
    let second = store.save(connection("Second target", "")).unwrap();
    let mut window = ConnectionWindow::open(profile.path()).unwrap();
    let mut ui = Ui::new();
    open(&mut ui, &mut window, Message::Select(first));
    open(&mut ui, &mut window, Message::Delete);
    assert_eq!(
        ui.focused(&window),
        Some(window.navigation.field_id("Cancel"))
    );
    let stale = window
        .navigation
        .prompt_message(PromptAction::Delete(true))
        .unwrap();
    let cancel = pending(&mut ui, &window);
    open(&mut ui, &mut window, cancel);
    open(&mut ui, &mut window, Message::Select(second));
    open(&mut ui, &mut window, Message::Delete);
    assert!(task::into_stream(window.update(stale)).is_none());
    assert!(Store::open(profile.path()).unwrap().get(first).is_some());
    assert!(Store::open(profile.path()).unwrap().get(second).is_some());
    focus_control(&mut ui, &mut window, "Delete profile");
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
    let delete = pending(&mut ui, &window);
    complete_persisted(&mut window, delete);
    let stored = Store::open(profile.path()).unwrap();
    assert!(stored.get(first).is_some());
    assert!(stored.get(second).is_none());
}

#[test]
fn folder_color_controls_are_scoped_and_only_ok_persists_the_color() {
    let profile = Profile::new();
    let mut store = Store::open(profile.path()).unwrap();
    let folder = store.create_group(None, "Color folder").unwrap();
    let mut window = ConnectionWindow::open(profile.path()).unwrap();
    let mut ui = Ui::new();
    open(&mut ui, &mut window, Message::SelectGroup(folder.clone()));
    open(&mut ui, &mut window, Message::EditGroupColor);
    assert_eq!(
        ui.focused(&window),
        Some(window.navigation.field_id("color-enabled"))
    );
    ui.press(&mut window, Named::Space, Modifiers::empty());
    ui.press(&mut window, Named::Tab, Modifiers::empty());
    assert_eq!(
        ui.focused(&window),
        Some(window.navigation.field_id("color-input"))
    );
    ui.press(&mut window, Named::Tab, Modifiers::empty());
    let preset = pending(&mut ui, &window);
    assert!(matches!(preset, Message::GroupColorInput(_)));
    open(&mut ui, &mut window, preset);
    let Some(FolderDialog::Color { draft, .. }) = &window.folder else {
        panic!("color draft missing");
    };
    let expected = draft.value().unwrap();
    assert!(expected.is_some());
    assert_eq!(
        Store::open(profile.path()).unwrap().group_color(&folder),
        None
    );
    focus_control(&mut ui, &mut window, "OK");
    assert_prompt_visible(&mut ui, &window);
    let save = pending(&mut ui, &window);
    complete_persisted(&mut window, save);
    assert_eq!(
        Store::open(profile.path()).unwrap().group_color(&folder),
        expected
    );
}

#[test]
fn isolation_selector_keeps_escape_inside_the_menu_and_cancel_discards_the_draft() {
    let profile = Profile::new();
    let mut store = Store::open(profile.path()).unwrap();
    let folder = store.create_group(None, "Isolation folder").unwrap();
    let mut window = ConnectionWindow::open(profile.path()).unwrap();
    let mut ui = Ui::new();
    open(&mut ui, &mut window, Message::SelectGroup(folder.clone()));
    open(&mut ui, &mut window, Message::EditGroupIsolation);
    let selector = window.navigation.field_id("isolation");
    assert_eq!(ui.focused(&window), Some(selector.clone()));
    ui.press(&mut window, Named::Space, Modifiers::empty());
    assert!(
        ui.key(
            &window,
            Key::Named(Named::Escape),
            Modifiers::empty(),
            false,
            None
        )
        .is_empty()
    );
    assert_eq!(ui.focused(&window), Some(selector));
    assert!(window.folder.is_some());
    open(
        &mut ui,
        &mut window,
        Message::GroupIsolation(IsolationChoice(Some(IsolationLevel::Process))),
    );
    focus_control(&mut ui, &mut window, "Cancel");
    let cancel = pending(&mut ui, &window);
    open(&mut ui, &mut window, cancel);
    assert_eq!(
        Store::open(profile.path())
            .unwrap()
            .group_isolation(&folder),
        None
    );
}

#[test]
fn quick_edit_retains_input_focus_and_close_review_has_a_separate_identity() {
    let profile = Profile::new();
    let mut store = Store::open(profile.path()).unwrap();
    let id = store.save(connection("Stored name", "")).unwrap();
    let mut window = ConnectionWindow::open(profile.path()).unwrap();
    let mut ui = Ui::new();
    ui.focus(&window, window.navigation.field_id("quick-tag"));
    for message in ui.key(
        &window,
        Key::Character("x".into()),
        Modifiers::empty(),
        false,
        Some("x"),
    ) {
        open(&mut ui, &mut window, message);
    }
    assert_eq!(
        ui.focused(&window),
        Some(window.navigation.field_id("quick-tag"))
    );
    assert!(window.quick.is_some());
    assert!(!window.request_close());
    ui.apply(&window, window.queue_prompt_focus());
    assert_eq!(
        ui.focused(&window),
        Some(window.navigation.field_id("Keep editing"))
    );
    let stale = window
        .navigation
        .prompt_message(PromptAction::DiscardAndClose)
        .unwrap();
    let keep = pending(&mut ui, &window);
    open(&mut ui, &mut window, keep);
    assert_eq!(
        ui.focused(&window),
        Some(window.navigation.field_id("quick-name"))
    );
    assert!(window.quick.is_some());
    assert!(!window.request_close());
    let Message::PromptAction(token, action) = stale else {
        panic!("review action missing");
    };
    assert!(window.accept_prompt_action(&token, action).is_none());
    assert_eq!(
        Store::open(profile.path()).unwrap().get(id).unwrap().tag,
        ""
    );
}

#[test]
fn shared_hide_review_has_its_own_cancel_and_approval_without_modifying_the_source() {
    let profile = Profile::new();
    let store = Store::open(profile.path()).unwrap();
    drop(store);
    let shared_file = profile.0.join("shared.xml");
    let xml = r#"<connections><connection id="one"><name>Shared target</name><host>shared.invalid</host><username>operator</username></connection></connections>"#;
    fs::write(&shared_file, xml).unwrap();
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
    let mut window = ConnectionWindow::open(profile.path()).unwrap();
    window.set_teamwork(catalog, None);
    let shared = window.shared_entries().next().unwrap().identity().clone();
    let mut ui = Ui::new();
    open(&mut ui, &mut window, Message::SelectShared(shared));
    open(&mut ui, &mut window, Message::Delete);
    assert_eq!(
        ui.focused(&window),
        Some(window.navigation.field_id("Cancel"))
    );
    let stale = window
        .navigation
        .prompt_message(PromptAction::Hide(true))
        .unwrap();
    let cancel = pending(&mut ui, &window);
    open(&mut ui, &mut window, cancel);
    open(&mut ui, &mut window, Message::Delete);
    assert!(task::into_stream(window.update(stale)).is_none());
    assert_eq!(window.shared_entries().count(), 1);
    focus_control(&mut ui, &mut window, "Hide locally");
    let hide = pending(&mut ui, &window);
    complete_persisted(&mut window, hide);
    assert_eq!(window.shared_entries().count(), 0);
    assert_eq!(fs::read_to_string(shared_file).unwrap(), xml);
}

#[test]
fn failed_folder_update_requires_a_fresh_confirmation_after_the_store_is_free() {
    let profile = Profile::new();
    let mut window = ConnectionWindow::open(profile.path()).unwrap();
    let mut ui = Ui::new();
    open(&mut ui, &mut window, Message::NewGroup);
    open(&mut ui, &mut window, Message::GroupName("Conflict".into()));
    Store::open(profile.path())
        .unwrap()
        .create_group(None, "Conflict")
        .unwrap();
    let stale = window
        .navigation
        .prompt_message(PromptAction::CommitFolder)
        .unwrap();
    let mut stream = task::into_stream(window.update(stale.clone())).unwrap();
    assert!(window.busy());
    let Some(Action::Output(completed @ Message::Completed(Err(_)))) = block_on(stream.next())
    else {
        panic!("expected a real store conflict");
    };
    let task = window.update(completed);
    ui.apply(&window, task);
    assert!(!window.busy());
    assert!(window.folder.is_some());
    let cancel = window
        .navigation
        .prompt_message(PromptAction::CancelFolder)
        .unwrap();
    open(&mut ui, &mut window, cancel);
    complete_persisted(&mut window, Message::Reload);
    open(&mut ui, &mut window, Message::NewGroup);
    open(
        &mut ui,
        &mut window,
        Message::GroupName("Reviewed retry".into()),
    );
    assert!(task::into_stream(window.update(stale)).is_none());
    assert!(
        !Store::open(profile.path())
            .unwrap()
            .has_group("Reviewed retry")
    );
    focus_control(&mut ui, &mut window, "Create");
    let fresh = pending(&mut ui, &window);
    complete_persisted(&mut window, fresh);
    assert!(
        Store::open(profile.path())
            .unwrap()
            .has_group("Reviewed retry")
    );
}

#[test]
fn assign_tag_has_a_scoped_cycle_and_a_separate_explicit_apply() {
    use crate::connection_window::tree_context::{Message as Context, Page};
    let profile = Profile::new();
    let mut store = Store::open(profile.path()).unwrap();
    let id = store.save(connection("Tag target", "before")).unwrap();
    let mut window = ConnectionWindow::open(profile.path()).unwrap();
    let mut ui = Ui::new();
    open(
        &mut ui,
        &mut window,
        Message::OpenTreeContext(RowKey::Connection(id), Point::ORIGIN),
    );
    open(
        &mut ui,
        &mut window,
        Message::TreeContext(Context::Activate(Page::Root, 6)),
    );
    assert_eq!(
        ui.focused(&window),
        Some(window.navigation.field_id("tag-name"))
    );
    assert!(
        ui.key(
            &window,
            Key::Character("a".into()),
            Modifiers::COMMAND,
            false,
            None
        )
        .is_empty()
    );
    for message in ui.key(
        &window,
        Key::Character("t".into()),
        Modifiers::empty(),
        false,
        Some("t"),
    ) {
        open(&mut ui, &mut window, message);
    }
    assert_eq!(
        Store::open(profile.path()).unwrap().get(id).unwrap().tag,
        "before"
    );
    ui.press(&mut window, Named::Tab, Modifiers::empty());
    assert_eq!(
        ui.focused(&window),
        Some(window.navigation.field_id("Cancel"))
    );
    ui.press(&mut window, Named::Tab, Modifiers::empty());
    assert_eq!(
        ui.focused(&window),
        Some(window.navigation.field_id("Apply"))
    );
    let save = pending(&mut ui, &window);
    complete_persisted(&mut window, save);
    assert_eq!(
        Store::open(profile.path()).unwrap().get(id).unwrap().tag,
        "t"
    );
}
