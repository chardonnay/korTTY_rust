use super::*;
use crate::settings_search::test_input;
use iced::keyboard::{Key, key::Named};
use iced::{Font, Renderer, Size};
use iced_runtime::{UserInterface, user_interface::Cache};
use profiles::{ConnectionMode, Number, Reasoning};
use search::{ProfileAction, ProfileSetting, Setting};

fn fixture(root: &std::path::Path, editable: bool) -> Dialog {
    let configuration = Configuration::decode(
        br#"{
        "profiles": {
            "profiles": [{"id": 1, "name": "Keyboard fixture", "connection_mode": "remote-open-ai",
                "endpoint": "https://example.invalid/v1", "model": "fixture", "trusted_remote_endpoint": true}],
            "last_id": 1
        }
    }"#,
    )
    .unwrap();
    let mut dialog = Dialog::new(
        Arc::new(configuration),
        root.into(),
        Vec::new(),
        editable,
        None,
    );
    let _ = dialog.update(Message::Profiles(profiles::Message::Select(1)));
    if editable {
        let _ = dialog.update(Message::Profiles(profiles::Message::TrustRemote(false)));
    }
    dialog
}

fn search_and_press(dialog: &mut Dialog, setting: ProfileSetting, keys: &[Named]) -> Vec<Message> {
    search_target_and_press(dialog, Setting::Profile(setting), keys)
}

fn search_target_and_press(dialog: &mut Dialog, setting: Setting, keys: &[Named]) -> Vec<Message> {
    let before = dialog.profiles.catalog().clone();
    let _ = dialog.update(Message::Search(setting.title().into()));
    let reveal = dialog.update(Message::SearchChoose);
    assert_eq!(dialog.revealed.setting, Some(setting));
    assert_eq!(
        dialog.profiles.catalog().clone(),
        before,
        "search must preserve the draft"
    );
    press_revealed(dialog, reveal, keys)
}

fn press_revealed(dialog: &Dialog, reveal: Task<Message>, keys: &[Named]) -> Vec<Message> {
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
            &[iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                modified_key: key.clone(),
                key,
                physical_key: iced::keyboard::key::Physical::Unidentified(
                    iced::keyboard::key::NativeCode::Unidentified,
                ),
                location: iced::keyboard::Location::Standard,
                modifiers: iced::keyboard::Modifiers::empty(),
                text: (*named == Named::Space).then(|| " ".into()),
                repeat: false,
            })],
            iced::mouse::Cursor::Unavailable,
            &mut renderer,
            &mut iced::advanced::clipboard::Null,
            &mut messages,
        );
    }
    messages
}

#[test]
fn profile_selectors_receive_search_focus_commit_and_cancel_without_changing_other_fields() {
    let root = crate::snippets::tests::Profile::new();
    let mut dialog = fixture(&root.0, true);
    let before = dialog.profiles.catalog().clone();
    let cancelled = search_and_press(
        &mut dialog,
        ProfileSetting::Connection,
        &[Named::Space, Named::End, Named::Escape],
    );
    assert!(cancelled.is_empty());
    assert_eq!(dialog.profiles.catalog().clone(), before);
    let committed = search_and_press(
        &mut dialog,
        ProfileSetting::Connection,
        &[Named::Space, Named::Home, Named::Enter],
    );
    assert!(matches!(
        committed.as_slice(),
        [Message::Profiles(profiles::Message::ConnectionMode(
            ConnectionMode::External
        ))]
    ));
    let committed = search_and_press(
        &mut dialog,
        ProfileSetting::Reasoning,
        &[Named::Space, Named::End, Named::Enter],
    );
    assert!(matches!(
        committed.as_slice(),
        [Message::Profiles(profiles::Message::Reasoning(
            Reasoning::ExtraHigh
        ))]
    ));
    let committed = search_and_press(
        &mut dialog,
        ProfileSetting::Vision,
        &[Named::Space, Named::End, Named::Enter],
    );
    assert!(matches!(
        committed.as_slice(),
        [Message::Profiles(profiles::Message::Vision(
            profiles::Vision::Disabled
        ))]
    ));
    assert_eq!(
        dialog.profiles.catalog().clone(),
        before,
        "events remain unapplied until dispatch"
    );
}

#[test]
fn profile_https_keyboard_approvals_are_independent_and_require_endpoint_trust() {
    let root = crate::snippets::tests::Profile::new();
    let mut dialog = fixture(&root.0, true);
    let _ = dialog.update(Message::Profiles(profiles::Message::ModelMode(
        profiles::ModelMode::ServerDefault,
    )));
    for setting in [
        ProfileSetting::ReviewedAgentHttps,
        ProfileSetting::ReviewedPlanningHttps,
    ] {
        assert!(search_and_press(&mut dialog, setting, &[Named::Space]).is_empty());
    }
    for message in search_and_press(&mut dialog, ProfileSetting::Trust, &[Named::Space]) {
        let _ = dialog.update(message);
    }
    assert!(dialog.profiles.selected().unwrap().trusted_remote_endpoint);
    assert!(
        !dialog
            .profiles
            .selected()
            .unwrap()
            .permits_reviewed_agent_https()
    );
    for message in search_and_press(
        &mut dialog,
        ProfileSetting::ReviewedAgentHttps,
        &[Named::Space],
    ) {
        let _ = dialog.update(message);
    }
    assert!(
        dialog
            .profiles
            .selected()
            .unwrap()
            .permits_reviewed_agent_https()
    );
    assert!(
        !dialog
            .profiles
            .selected()
            .unwrap()
            .permits_reviewed_planning_https()
    );
    for message in search_and_press(
        &mut dialog,
        ProfileSetting::ReviewedPlanningHttps,
        &[Named::Space],
    ) {
        let _ = dialog.update(message);
    }
    assert!(
        dialog
            .profiles
            .selected()
            .unwrap()
            .permits_reviewed_agent_https()
    );
    assert!(
        dialog
            .profiles
            .selected()
            .unwrap()
            .permits_reviewed_planning_https()
    );
    for message in search_and_press(&mut dialog, ProfileSetting::Trust, &[Named::Space]) {
        let _ = dialog.update(message);
    }
    assert!(
        !dialog
            .profiles
            .selected()
            .unwrap()
            .permits_reviewed_agent_https()
    );
    assert!(
        !dialog
            .profiles
            .selected()
            .unwrap()
            .permits_reviewed_planning_https()
    );
    assert!(
        dialog
            .saved
            .profiles
            .profile(1)
            .unwrap()
            .trusted_remote_endpoint
    );
}

#[test]
fn profile_unset_override_focuses_switch_and_enabled_override_focuses_numeric_input() {
    let root = crate::snippets::tests::Profile::new();
    let mut dialog = fixture(&root.0, true);
    for (setting, number) in [
        (ProfileSetting::Timeout, Number::Timeout),
        (ProfileSetting::OutputLimit, Number::OutputTokens),
    ] {
        let messages = search_and_press(&mut dialog, setting, &[Named::Space]);
        assert!(
            matches!(messages.as_slice(), [Message::Profiles(profiles::Message::Override(actual, true))] if *actual == number)
        );
        for message in messages {
            let _ = dialog.update(message);
        }
        let messages = search_and_press(&mut dialog, setting, &[Named::Backspace]);
        assert!(
            matches!(messages.as_slice(), [Message::Profiles(profiles::Message::Number(actual, _))] if *actual == number)
        );
    }
}

#[test]
fn readonly_profile_controls_do_not_emit_keyboard_edits() {
    let root = crate::snippets::tests::Profile::new();
    let mut dialog = fixture(&root.0, false);
    let before = dialog.profiles.catalog().clone();
    for setting in [
        ProfileSetting::Connection,
        ProfileSetting::Reasoning,
        ProfileSetting::Trust,
        ProfileSetting::Timeout,
        ProfileSetting::ReviewedAgentHttps,
    ] {
        assert!(
            search_and_press(
                &mut dialog,
                setting,
                &[Named::Space, Named::ArrowDown, Named::Enter]
            )
            .is_empty(),
            "{setting:?}"
        );
    }
    assert_eq!(dialog.profiles.catalog().clone(), before);
}

#[test]
fn profile_and_wizard_commands_precede_native_text_input() {
    use iced::advanced::clipboard;
    use iced::keyboard::{Event, Location, Modifiers, key};
    let root = crate::snippets::tests::Profile::new();
    for wizard in [false, true] {
        for command in ["s", "f", "w"] {
            let mut dialog = fixture(&root.0, true);
            if wizard {
                dialog.open_profile_wizard_for_test();
            }
            let reveal = dialog.update(Message::Reveal(search::Target::Setting(Setting::Profile(
                ProfileSetting::Endpoint,
            ))));
            let before = serde_json::to_value(dialog.profiles.selected()).unwrap();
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
                ("s", [Message::Save]) | ("f", [Message::Find]) | ("w", [Message::Close])
            ));
            drop(ui);
            assert_eq!(
                serde_json::to_value(dialog.profiles.selected()).unwrap(),
                before
            );
        }
    }
}

#[test]
fn profile_action_search_focuses_without_starting_work_until_activation() {
    let root = crate::snippets::tests::Profile::new();
    let mut dialog = fixture(&root.0, true);
    for action in [ProfileAction::TestConnection, ProfileAction::LoadModels] {
        let target = Setting::ProfileAction(action);
        assert!(search_target_and_press(&mut dialog, target, &[]).is_empty());
        assert!(dialog.request.is_none());
        let messages = search_target_and_press(&mut dialog, target, &[Named::Enter]);
        assert!(match action {
            ProfileAction::TestConnection => matches!(
                messages.as_slice(),
                [Message::Profiles(profiles::Message::Test)]
            ),
            ProfileAction::LoadModels => matches!(
                messages.as_slice(),
                [Message::Profiles(profiles::Message::Discover)]
            ),
            _ => unreachable!(),
        });
        assert!(
            dialog.request.is_none(),
            "activation messages have not been dispatched"
        );
    }
    let messages = search_and_press(&mut dialog, ProfileSetting::RecordedUsage, &[Named::Space]);
    // Search started a local-ledger refresh whose result has not been dispatched.
    assert!(
        messages.is_empty(),
        "recorded usage stays disabled while loading"
    );
    let mut readonly = fixture(&root.0, false);
    assert!(
        !readonly.search_target_available(search::Target::Setting(Setting::Profile(
            ProfileSetting::CloudProvider
        ),))
    );
    for action in [
        ProfileAction::TestConnection,
        ProfileAction::LoadModels,
        ProfileAction::Delete,
    ] {
        assert!(
            !readonly
                .search_target_available(search::Target::Setting(Setting::ProfileAction(action)))
        );
    }
    assert!(
        search_and_press(
            &mut readonly,
            ProfileSetting::RecordedUsage,
            &[Named::Space]
        )
        .is_empty()
    );
}

#[test]
fn model_form_search_and_keyboard_follow_the_selected_endpoint() {
    use profiles::{Field, ModelMode};

    let root = crate::snippets::tests::Profile::new();
    let mut dialog = fixture(&root.0, true);
    let model_mode = ProfileSetting::ModelMode;
    let select_mode = |dialog: &mut Dialog, mode| {
        let _ = dialog.update(Message::Profiles(profiles::Message::ConnectionMode(mode)));
    };

    select_mode(&mut dialog, ConnectionMode::AnthropicExact);
    assert!(
        search_and_press(
            &mut dialog,
            model_mode,
            &[Named::Space, Named::End, Named::Enter]
        )
        .is_empty()
    );
    let _ = dialog.update(Message::Profiles(profiles::Message::ModelMode(
        ModelMode::Auto,
    )));
    assert_eq!(
        dialog.profiles.selected().unwrap().model_mode,
        ModelMode::Manual
    );

    select_mode(&mut dialog, ConnectionMode::RemoteOpenAiExact);
    let messages = search_and_press(
        &mut dialog,
        model_mode,
        &[Named::Space, Named::End, Named::Enter],
    );
    assert!(matches!(
        messages.as_slice(),
        [Message::Profiles(profiles::Message::ModelMode(
            ModelMode::ServerDefault
        ))]
    ));
    for message in messages {
        let _ = dialog.update(message);
    }
    let reasoning = Setting::Profile(ProfileSetting::Reasoning);
    let _ = dialog.update(Message::Search(reasoning.title().into()));
    assert!(
        !dialog
            .search_results()
            .any(|target| target == search::Target::Setting(reasoning))
    );

    select_mode(&mut dialog, ConnectionMode::LmStudio);
    let _ = dialog.update(Message::Profiles(profiles::Message::ModelMode(
        ModelMode::Auto,
    )));
    let model = Setting::Profile(ProfileSetting::Model);
    let _ = dialog.update(Message::Search(model.title().into()));
    assert!(
        dialog
            .search_results()
            .any(|target| target == search::Target::Setting(model))
    );
    let messages = search_and_press(
        &mut dialog,
        ProfileSetting::AvailableModels,
        &[Named::Enter],
    );
    assert!(matches!(
        messages.as_slice(),
        [Message::Profiles(profiles::Message::Discover)]
    ));
    assert!(dialog.request.is_none());

    let _ = dialog.update(Message::Profiles(profiles::Message::Edit(
        Field::Endpoint,
        "https://gateway.example.invalid/team/api/v1/chat".into(),
    )));
    let endpoint_changed = dialog.profiles.selected().unwrap();
    assert_eq!(endpoint_changed.model_mode, ModelMode::Auto);
    assert!(!endpoint_changed.supports_model_discovery());
    let models = Setting::Profile(ProfileSetting::AvailableModels);
    let _ = dialog.update(Message::Search(models.title().into()));
    assert!(
        !dialog
            .search_results()
            .any(|target| target == search::Target::Setting(models))
    );
    assert!(dialog.request.is_none());

    let mut wizard = fixture(&root.0, true);
    wizard.open_profile_wizard_for_test();
    assert!(wizard.profile_wizard_open());
    let vision = Setting::Profile(ProfileSetting::Vision);
    let _ = wizard.update(Message::Search(vision.title().into()));
    assert!(
        wizard
            .search_results()
            .any(|target| target == search::Target::Setting(vision))
    );
}

#[test]
fn profile_editor_tabs_from_test_to_save_without_activating_either_action() {
    let root = crate::snippets::tests::Profile::new();
    let mut dialog = fixture(&root.0, true);
    let test = Setting::ProfileAction(ProfileAction::TestConnection);
    let _ = dialog.update(Message::Search(test.title().into()));
    let reveal = dialog.update(Message::SearchChoose);
    let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
    let mut ui = UserInterface::build(
        dialog.view(Vec::new(), Vec::new()),
        Size::new(760.0, 480.0),
        Cache::default(),
        &mut renderer,
    );
    test_input::apply(&mut ui, &renderer, reveal);
    for _ in 0..2 {
        test_input::apply(
            &mut ui,
            &renderer,
            dialog
                .focus_next(false)
                .expect("profile editor handles Tab"),
        );
    }
    let messages = test_input::press(&mut ui, &mut renderer, Key::Named(Named::Enter), None);
    assert!(matches!(
        messages.as_slice(),
        [Message::Profiles(profiles::Message::Save)]
    ));
    assert!(dialog.request.is_none());
}

#[test]
fn profile_test_feedback_tracks_validation_cancellation_and_the_tested_profile() {
    use std::io::Write;

    use crate::local_ai::test_support::{
        accept, exclusive_run, fixture_response, listener, request,
    };
    use iced::futures::{StreamExt as _, executor::block_on};
    use profiles::{Field, Message as ProfileMessage, TestState};

    let _exclusive = exclusive_run();
    let root = crate::snippets::tests::Profile::new();
    let mut dialog = fixture(&root.0, true);
    let _ = dialog.update(Message::Page(Page::Profiles));
    let send = |dialog: &mut Dialog, message| dialog.update(Message::Profiles(message));
    let _ = send(&mut dialog, ProfileMessage::Add);
    let id = dialog.profiles.selected().unwrap().id;
    let _ = send(
        &mut dialog,
        ProfileMessage::Edit(Field::Endpoint, "invalid".into()),
    );
    let _ = send(&mut dialog, ProfileMessage::Test);
    assert_eq!(
        dialog.profiles.test_result().unwrap().state,
        TestState::Failed
    );

    let (listener, _) = listener();
    let endpoint = listener.local_addr().unwrap().to_string();
    let _ = send(&mut dialog, ProfileMessage::Edit(Field::Endpoint, endpoint));
    let _ = send(
        &mut dialog,
        ProfileMessage::Edit(Field::Model, "model-fixture".into()),
    );
    assert!(dialog.profiles.test_result().is_none());

    let finish = |task| {
        let mut events = iced_runtime::task::into_stream(task).unwrap();
        let Some(iced_runtime::Action::Output(completed @ Message::RequestDone(..))) =
            block_on(events.next())
        else {
            panic!("expected a test result");
        };
        completed
    };
    let test = send(&mut dialog, ProfileMessage::Test);
    assert_eq!(
        dialog.profiles.test_result().unwrap().state,
        TestState::Running
    );
    let mut stream = accept(&listener);
    let _ = request(&mut stream);
    let _ = dialog.update(Message::CancelRequest);
    drop(stream);
    let _ = dialog.update(finish(test));
    assert_eq!(
        dialog.profiles.test_result().unwrap().state,
        TestState::Cancelled
    );

    let test = send(&mut dialog, ProfileMessage::Test);
    let mut stream = accept(&listener);
    let _ = request(&mut stream);
    stream
        .get_mut()
        .write_all(fixture_response("200 OK", "", "OK").as_bytes())
        .unwrap();
    drop(stream);
    let _ = dialog.update(finish(test));
    let result = dialog.profiles.test_result().unwrap();
    assert_eq!(result.state, TestState::Passed);
    assert!(result.message.contains("model-fixture"));
    let _ = send(
        &mut dialog,
        ProfileMessage::Section(profiles::Section::Budget),
    );
    assert_eq!(
        dialog.profiles.test_result().unwrap().state,
        TestState::Passed
    );

    let test = send(&mut dialog, ProfileMessage::Test);
    let mut stream = accept(&listener);
    let _ = request(&mut stream);
    let _ = send(&mut dialog, ProfileMessage::Select(1));
    stream
        .get_mut()
        .write_all(fixture_response("200 OK", "", "OK").as_bytes())
        .unwrap();
    drop(stream);
    let _ = dialog.update(finish(test));
    assert!(dialog.profiles.test_result().is_none());
    let _ = send(&mut dialog, ProfileMessage::Select(id));
    assert!(dialog.profiles.test_result().is_none());
}

#[test]
fn profile_removal_keyboard_review_cancels_or_changes_only_the_draft() {
    let root = crate::snippets::tests::Profile::new();
    let mut dialog = fixture(&root.0, true);
    let initial = dialog.profiles.catalog().clone();
    for cancel in [true, false] {
        for message in search_target_and_press(
            &mut dialog,
            Setting::ProfileAction(ProfileAction::Delete),
            &[Named::Enter],
        ) {
            let _ = dialog.update(message);
        }
        assert_eq!(dialog.profiles.catalog(), &initial);
        assert!(
            dialog
                .profiles
                .can_reveal_profile_action(ProfileAction::ConfirmDelete, true)
        );
        let action = if cancel {
            ProfileAction::CancelDelete
        } else {
            ProfileAction::ConfirmDelete
        };
        let messages =
            search_target_and_press(&mut dialog, Setting::ProfileAction(action), &[Named::Space]);
        assert!(matches!(
            (cancel, messages.as_slice()),
            (true, [Message::Profiles(profiles::Message::CancelDelete)])
                | (false, [Message::Profiles(profiles::Message::ConfirmDelete)])
        ));
        for message in messages {
            let _ = dialog.update(message);
        }
        if cancel {
            assert_eq!(dialog.profiles.catalog(), &initial);
        }
    }
    assert!(dialog.profiles.catalog().profile(1).is_none());
    assert!(dialog.saved.profiles.profile(1).is_some());
}

#[test]
fn provider_preset_keyboard_selection_preserves_cancel_and_requires_fresh_trust() {
    let root = crate::snippets::tests::Profile::new();
    for wizard in [false, true] {
        let mut dialog = fixture(&root.0, true);
        if wizard {
            dialog.open_profile_wizard_for_test();
        } else {
            let _ = dialog.update(Message::Profiles(profiles::Message::TrustRemote(true)));
        }
        let before = serde_json::to_value(dialog.profiles.selected()).unwrap();
        assert!(
            search_and_press(
                &mut dialog,
                ProfileSetting::CloudProvider,
                &[Named::Space, Named::End, Named::Escape]
            )
            .is_empty()
        );
        assert_eq!(
            serde_json::to_value(dialog.profiles.selected()).unwrap(),
            before
        );
        let messages = search_and_press(
            &mut dialog,
            ProfileSetting::CloudProvider,
            &[
                Named::Space,
                Named::End,
                Named::Escape,
                Named::Space,
                Named::End,
                Named::Enter,
            ],
        );
        assert!(matches!(
            messages.as_slice(),
            [Message::Profiles(profiles::Message::CloudProvider(_))]
        ));
        for message in messages {
            let _ = dialog.update(message);
        }
        let selected = dialog.profiles.selected().unwrap();
        assert_eq!(selected.endpoint, "https://api.minimax.io/v1");
        assert!(!selected.trusted_remote_endpoint);
    }
}

#[test]
fn discovered_model_picker_uses_the_focused_choice_without_requesting_discovery() {
    let root = crate::snippets::tests::Profile::new();
    let mut dialog = fixture(&root.0, true);
    dialog.profiles.set_models(
        1,
        "https://example.invalid/v1",
        vec!["fixture-z".into(), "fixture-a".into()],
    );
    let messages = search_and_press(
        &mut dialog,
        ProfileSetting::AvailableModels,
        &[Named::Space, Named::End, Named::Enter],
    );
    assert!(
        matches!(messages.as_slice(), [Message::Profiles(profiles::Message::Edit(profiles::Field::Model, model))] if model == "fixture-z")
    );
    assert!(dialog.request.is_none());
    for message in messages {
        let _ = dialog.update(message);
    }
    assert_eq!(dialog.profiles.selected().unwrap().model, "fixture-z");
}

#[test]
fn recorded_usage_keyboard_action_respects_idle_and_readonly_states() {
    let root = crate::snippets::tests::Profile::new();
    for editable in [true, false] {
        let mut dialog = fixture(&root.0, editable);
        // Represent an idle page, without dropping an asynchronous ledger result.
        dialog.page = Page::Profiles;
        dialog
            .profiles
            .update(profiles::Message::Section(profiles::Section::Budget), false);
        dialog.revealed.setting = Some(Setting::Profile(ProfileSetting::RecordedUsage));
        let messages = press_revealed(&dialog, dialog.revealed.apply(), &[Named::Space]);
        if editable {
            assert!(matches!(
                messages.as_slice(),
                [Message::Profiles(profiles::Message::LoadUsage)]
            ));
        } else {
            assert!(messages.is_empty());
        }
    }
}
