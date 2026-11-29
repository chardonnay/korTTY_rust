use super::*;
use crate::local_ai::runtime_package::online::policy as runtime_policy;
use crate::settings_search::test_input;
use iced::advanced::clipboard;
use iced::futures::{StreamExt, executor::block_on};
use iced::keyboard::{Event, Key, Location, Modifiers, key, key::Named};
use iced::{Font, Renderer, Size};
use iced_runtime::{UserInterface, user_interface::Cache};
use local::Role;
use search::{LocalPreference, Setting};

fn configuration() -> Configuration {
    Configuration::decode(br#"{
        "profiles": {
            "profiles": [
                {"id":1,"name":"Default fixture","endpoint":"127.0.0.1:11434","model":"fixture-one"},
                {"id":2,"name":"Secondary fixture","endpoint":"127.0.0.1:11435","model":"fixture-two"}
            ],
            "default":1,"last_id":2
        }
    }"#).unwrap()
}

fn fixture(root: &Path, editable: bool) -> Dialog {
    Dialog::new(
        Arc::new(configuration()),
        root.into(),
        Vec::new(),
        editable,
        None,
    )
}

fn search_and_press(dialog: &mut Dialog, setting: Setting, keys: &[Named]) -> Vec<Message> {
    let before = dialog.local_state.clone();
    let _ = dialog.update(Message::Search(setting.title().into()));
    let reveal = dialog.update(Message::SearchChoose);
    assert_eq!(dialog.revealed.setting, Some(setting));
    assert_eq!(
        dialog.local_state, before,
        "search must preserve preferences"
    );
    let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
    let mut ui = UserInterface::build(
        dialog.view(Vec::new(), Vec::new()),
        Size::new(800.0, 550.0),
        Cache::default(),
        &mut renderer,
    );
    test_input::apply(&mut ui, &renderer, reveal);
    let mut messages = Vec::new();
    for named in keys {
        let key = Key::Named(*named);
        ui.update(
            &[iced::Event::Keyboard(Event::KeyPressed {
                modified_key: key.clone(),
                key,
                physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
                location: Location::Standard,
                modifiers: Modifiers::empty(),
                text: (*named == Named::Space).then(|| " ".into()),
                repeat: false,
            })],
            iced::mouse::Cursor::Unavailable,
            &mut renderer,
            &mut clipboard::Null,
            &mut messages,
        );
    }
    messages
}

fn apply(dialog: &mut Dialog, messages: Vec<Message>) {
    for message in messages {
        let _ = dialog.update(message);
    }
}

fn finish_tasks(dialog: &mut Dialog, task: Task<Message>) {
    let mut queue = std::collections::VecDeque::from([task]);
    let mut outputs = 0;
    while let Some(task) = queue.pop_front() {
        let Some(mut stream) = iced_runtime::task::into_stream(task) else {
            continue;
        };
        while let Some(action) = block_on(stream.next()) {
            if let iced_runtime::Action::Output(message) = action {
                outputs += 1;
                assert!(outputs < 64, "unexpected repeated preference task");
                if let Message::Saved(Err(error)) = &message {
                    panic!("save failed: {error}");
                }
                queue.push_back(dialog.update(message));
            }
        }
    }
    assert!(outputs > 0, "the pending task must actually complete");
}

#[test]
fn local_role_search_focuses_without_starting_inventory_and_keeps_roles_independent() {
    let root = crate::snippets::tests::Profile::new();
    let mut dialog = fixture(&root.0, true);
    for role in Role::ALL {
        let before = dialog.local_state.clone();
        let messages = search_and_press(
            &mut dialog,
            Setting::Role(role),
            &[Named::Space, Named::End, Named::Enter],
        );
        assert_eq!(dialog.page, Page::LocalPreferences);
        assert_eq!(dialog.local_section, LocalSection::Roles);
        assert!(
            !dialog.local.busy(),
            "role search must not start an unrelated inventory"
        );
        assert!(
            matches!(messages.as_slice(), [Message::Local(local::Message::Role(actual, Some(ProfileRef::Numeric(2))))] if *actual == role)
        );
        apply(&mut dialog, messages);
        assert_eq!(
            dialog.local_state.profile(role),
            Some(&ProfileRef::Numeric(2))
        );
        for other in Role::ALL.into_iter().filter(|other| *other != role) {
            assert_eq!(dialog.local_state.profile(other), before.profile(other));
        }
        assert!(dialog.saved.local.profile(role).is_none());
        let cancelled = search_and_press(
            &mut dialog,
            Setting::Role(role),
            &[Named::Space, Named::Home, Named::Escape],
        );
        assert!(cancelled.is_empty());
        assert_eq!(
            dialog.local_state.profile(role),
            Some(&ProfileRef::Numeric(2))
        );
    }
    let messages = search_and_press(
        &mut dialog,
        Setting::Role(Role::Coding),
        &[Named::Space, Named::Home, Named::Enter],
    );
    assert!(matches!(
        messages.as_slice(),
        [Message::Local(local::Message::Role(Role::Coding, None))]
    ));
    apply(&mut dialog, messages);
    assert!(dialog.local_state.profile(Role::Coding).is_none());
    assert_eq!(
        dialog.local_state.profile(Role::Agent),
        Some(&ProfileRef::Numeric(2))
    );
}

#[test]
fn readonly_local_role_search_never_emits_edits() {
    let root = crate::snippets::tests::Profile::new();
    let mut dialog = fixture(&root.0, false);
    let before = dialog.local_state.clone();
    for role in Role::ALL {
        assert!(
            search_and_press(
                &mut dialog,
                Setting::Role(role),
                &[Named::Space, Named::End, Named::Enter]
            )
            .is_empty()
        );
    }
    assert_eq!(dialog.local_state, before);
    assert!(!dialog.local.busy());
}

#[test]
fn an_unavailable_role_reference_can_be_replaced_with_the_default() {
    let root = crate::snippets::tests::Profile::new();
    let mut dialog = fixture(&root.0, true);
    dialog
        .local_state
        .set_profile(Role::Coding, Some(ProfileRef::Numeric(99)));
    let messages = search_and_press(
        &mut dialog,
        Setting::Role(Role::Coding),
        &[Named::Space, Named::Home, Named::Enter],
    );
    assert!(matches!(
        messages.as_slice(),
        [Message::Local(local::Message::Role(Role::Coding, None))]
    ));
    apply(&mut dialog, messages);
    assert!(dialog.local_state.profile(Role::Coding).is_none());
}

#[test]
fn role_search_keeps_a_pending_inventory_and_works_after_its_completion() {
    let root = crate::snippets::tests::Profile::new();
    let mut dialog = fixture(&root.0, true);
    let inventory = dialog.local.open_managed_models().map(Message::Local);
    assert!(dialog.local.busy());
    let before = dialog.local_state.clone();
    assert!(search_and_press(&mut dialog, Setting::Role(Role::Text), &[Named::Space]).is_empty());
    assert!(
        dialog.local.busy(),
        "search must leave the existing worker in place"
    );
    assert_eq!(dialog.local_state, before);
    finish_tasks(&mut dialog, inventory);
    assert!(!dialog.local.busy());
    let messages = search_and_press(
        &mut dialog,
        Setting::Role(Role::Text),
        &[Named::Space, Named::End, Named::Enter],
    );
    assert!(matches!(
        messages.as_slice(),
        [Message::Local(local::Message::Role(
            Role::Text,
            Some(ProfileRef::Numeric(2))
        ))]
    ));
    assert!(
        !dialog.local.busy(),
        "the renewed reveal must not start inventory again"
    );
}

#[test]
fn runtime_preferences_have_keyboard_selection_and_keep_permission_guards() {
    let root = crate::snippets::tests::Profile::new();
    let mut dialog = fixture(&root.0, true);
    let setting = Setting::LocalPreference(LocalPreference::RuntimeUpdatePolicy);
    let messages = search_and_press(
        &mut dialog,
        setting,
        &[Named::Space, Named::End, Named::Enter],
    );
    assert!(matches!(
        messages.as_slice(),
        [Message::Local(local::Message::RuntimeUpdateMode(
            runtime_policy::Mode::AutomaticStable
        ))]
    ));
    assert_eq!(
        dialog.local_state.runtime_update.mode,
        runtime_policy::Mode::Off
    );
    assert!(!dialog.local.busy());
    let setting = Setting::LocalPreference(LocalPreference::RuntimeBackend);
    let messages = search_and_press(
        &mut dialog,
        setting,
        &[Named::Space, Named::Home, Named::ArrowDown, Named::Enter],
    );
    assert!(matches!(
        messages.as_slice(),
        [Message::Local(local::Message::RuntimeUpdateBackend(
            runtime_policy::Backend::Cpu
        ))]
    ));
    assert_eq!(
        dialog.local_state.runtime_update.backend,
        runtime_policy::Backend::Auto
    );
    for editable in [false, true] {
        let mut denied = fixture(&root.0, editable);
        if editable {
            denied.local.set_runtime_downloads_allowed(false);
        }
        let before = denied.local_state.clone();
        for setting in [
            LocalPreference::RuntimeUpdatePolicy,
            LocalPreference::RuntimeBackend,
        ] {
            assert!(
                search_and_press(
                    &mut denied,
                    Setting::LocalPreference(setting),
                    &[Named::Space, Named::End, Named::Enter]
                )
                .is_empty()
            );
        }
        assert_eq!(denied.local_state, before);
    }
}

#[test]
fn local_preference_commands_precede_native_text_payloads() {
    let root = crate::snippets::tests::Profile::new();
    for command in ["f", "s", "w"] {
        let mut dialog = fixture(&root.0, true);
        let _ = dialog.update(Message::Search(Setting::Embedding.title().into()));
        let reveal = dialog.update(Message::SearchChoose);
        assert_eq!(dialog.revealed.setting, Some(Setting::Embedding));
        assert!(!dialog.local.busy());
        let before = dialog.local_state.clone();
        let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
        let mut ui = UserInterface::build(
            dialog.view(Vec::new(), Vec::new()),
            Size::new(800.0, 550.0),
            Cache::default(),
            &mut renderer,
        );
        test_input::apply(&mut ui, &renderer, reveal);
        let mut messages = Vec::new();
        let (_, statuses) = ui.update(
            &[iced::Event::Keyboard(Event::KeyPressed {
                key: Key::Character(command.into()),
                modified_key: Key::Character(command.into()),
                physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
                location: Location::Standard,
                modifiers: Modifiers::COMMAND,
                text: Some(command.into()),
                repeat: false,
            })],
            iced::mouse::Cursor::Unavailable,
            &mut renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        assert_eq!(statuses, [iced::event::Status::Captured]);
        assert!(matches!(
            (command, messages.as_slice()),
            ("f", [Message::Find]) | ("s", [Message::Save]) | ("w", [Message::Close])
        ));
        drop(ui);
        assert_eq!(dialog.local_state, before);
    }
}

#[test]
fn local_role_drafts_and_offline_runtime_backend_persist_only_on_save() {
    let root = crate::snippets::tests::Profile::new();
    configuration()
        .save_fixture_at(&root.0, &Configuration::default())
        .unwrap();
    let saved = Configuration::load_fixture_from(&root.0).unwrap();
    let mut dialog = Dialog::new(Arc::new(saved), root.0.clone(), Vec::new(), true, None);
    for role in Role::ALL {
        let messages = search_and_press(
            &mut dialog,
            Setting::Role(role),
            &[Named::Space, Named::End, Named::Enter],
        );
        apply(&mut dialog, messages);
    }
    let messages = search_and_press(
        &mut dialog,
        Setting::LocalPreference(LocalPreference::RuntimeBackend),
        &[Named::Space, Named::Home, Named::ArrowDown, Named::Enter],
    );
    apply(&mut dialog, messages);
    let original = Configuration::load_fixture_from(&root.0).unwrap();
    assert_eq!(
        original.local.runtime_update,
        runtime_policy::Settings::default()
    );
    assert!(
        Role::ALL
            .into_iter()
            .all(|role| original.local.profile(role).is_none())
    );
    let save = dialog.update(Message::Save);
    finish_tasks(&mut dialog, save);
    assert!(!dialog.dirty(), "{}", dialog.notice);
    let saved = Configuration::load_fixture_from(&root.0).unwrap();
    for role in Role::ALL {
        assert_eq!(saved.local.profile(role), Some(&ProfileRef::Numeric(2)));
    }
    assert_eq!(
        saved.local.runtime_update.backend,
        runtime_policy::Backend::Cpu
    );
    assert_eq!(saved.local.runtime_update.mode, runtime_policy::Mode::Off);
}
