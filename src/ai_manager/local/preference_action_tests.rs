use super::*;
use crate::ai_manager::search::{HubSetting, LocalPreference, Target};
use crate::ai_manager::{Dialog as Manager, Message as M, Page as ManagerPage, setup};
use crate::settings_search::test_input;
use huggingface::{Action as HubAction, Token};
use iced::advanced::clipboard;
use iced::futures::{StreamExt, executor::block_on};
use iced::keyboard::{Event, Key, Location, Modifiers, key, key::Named};
use iced::{Font, Renderer, Size};
use iced_runtime::{Action, UserInterface, user_interface::Cache as UiCache};

const ACCESS: Setting = Setting::LocalPreference(LocalPreference::HubAccess);
const SETUP: Setting = Setting::LocalPreference(LocalPreference::EmbeddingSetup);
const REFRESH: Setting = Setting::LocalPreference(LocalPreference::RefreshEmbeddingModels);

fn manager(root: &Path, editable: bool) -> Manager {
    Manager::new(
        Arc::new(Configuration::default()),
        root.into(),
        Vec::new(),
        editable,
        None,
    )
}

fn credentials() -> Vec<CredentialChoice> {
    ["first", "second"]
        .map(|name| CredentialChoice {
            id: format!("fixture-{name}"),
            label: format!("{name} fixture"),
            username: String::new(),
        })
        .into()
}

fn press(
    manager: &mut Manager,
    setting: Setting,
    credentials: Vec<CredentialChoice>,
    keys: &[Named],
) -> Vec<M> {
    let before = manager.local_state.clone();
    let _ = manager.update(M::Search(setting.title().into()));
    let reveal = manager.update(M::SearchChoose);
    assert_eq!(manager.revealed.setting, Some(setting));
    let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
    let mut ui = UserInterface::build(
        manager.view(credentials, Vec::new()),
        Size::new(800.0, 550.0),
        UiCache::default(),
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
    drop(ui);
    assert_eq!(manager.local_state, before);
    messages
}

fn finish(manager: &mut Manager, task: Task<M>) -> Vec<M> {
    let mut queue = std::collections::VecDeque::from([task]);
    let mut observed = Vec::new();
    let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
    let mut cache = UiCache::default();
    while let Some(task) = queue.pop_front() {
        let Some(mut stream) = iced_runtime::task::into_stream(task) else {
            continue;
        };
        while let Some(action) = block_on(stream.next()) {
            match action {
                Action::Output(message) => {
                    assert!(observed.len() < 32, "unexpected repeated preference task");
                    observed.push(message.clone());
                    queue.push_back(manager.update(message));
                }
                Action::Widget(mut operation) => {
                    let mut ui = UserInterface::build(
                        manager.view(Vec::new(), Vec::new()),
                        Size::new(800.0, 550.0),
                        std::mem::take(&mut cache),
                        &mut renderer,
                    );
                    loop {
                        ui.operate(&renderer, operation.as_mut());
                        let iced::advanced::widget::operation::Outcome::Chain(next) =
                            operation.finish()
                        else {
                            break;
                        };
                        operation = next;
                    }
                    cache = ui.into_cache();
                }
                _ => panic!("unexpected preference effect"),
            }
        }
    }
    observed
}

fn dispatch(manager: &mut Manager, messages: Vec<M>) {
    for message in messages {
        let task = manager.update(message);
        assert!(
            iced_runtime::task::into_stream(task).is_none(),
            "selection must not start I/O"
        );
    }
}

fn unavailable(manager: &mut Manager) {
    manager.local.policy_embeddings = Some(PolicyEmbeddings {
        unavailable: true,
        ..PolicyEmbeddings::default()
    });
}

#[test]
fn both_access_pickers_select_session_references_and_cancel_without_starting_io() {
    for setting in [ACCESS, Setting::Hub(HubSetting::Access)] {
        let root = crate::snippets::tests::Profile::new();
        let mut manager = manager(&root.0, true);
        let baseline = manager.saved.clone();
        let selected = press(
            &mut manager,
            setting,
            credentials(),
            &[Named::Space, Named::End, Named::Enter],
        );
        assert!(
            matches!(selected.as_slice(), [M::Local(Message::HuggingFace(HubAction::Token(Token::Saved(choice))))] if choice.id == "fixture-second")
        );
        dispatch(&mut manager, selected);
        assert_eq!(manager.local.hf.token.as_deref(), Some("fixture-second"));
        let selected = press(
            &mut manager,
            setting,
            credentials(),
            &[
                Named::Space,
                Named::Home,
                Named::Escape,
                Named::Space,
                Named::Home,
                Named::Enter,
            ],
        );
        assert!(matches!(
            selected.as_slice(),
            [M::Local(Message::HuggingFace(HubAction::Token(
                Token::Anonymous
            )))]
        ));
        assert_eq!(manager.local.hf.token.as_deref(), Some("fixture-second"));
        dispatch(&mut manager, selected);
        assert!(manager.local.hf.token.is_none());
        assert!(manager.saved.as_ref() == baseline.as_ref());
        assert!(!manager.dirty());
        assert!(!manager.local.busy());
    }
}

#[test]
fn missing_vault_reference_is_preserved_on_escape_and_can_be_replaced_with_anonymous() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = manager(&root.0, true);
    manager.local.hf.token = Some("locked-or-removed-reference".into());
    assert!(
        press(
            &mut manager,
            ACCESS,
            Vec::new(),
            &[Named::Space, Named::Home, Named::Escape]
        )
        .is_empty()
    );
    assert_eq!(
        manager.local.hf.token.as_deref(),
        Some("locked-or-removed-reference")
    );
    let selected = press(
        &mut manager,
        ACCESS,
        Vec::new(),
        &[Named::Space, Named::Home, Named::Enter],
    );
    assert!(matches!(
        selected.as_slice(),
        [M::Local(Message::HuggingFace(HubAction::Token(
            Token::Anonymous
        )))]
    ));
    dispatch(&mut manager, selected);
    assert!(manager.local.hf.token.is_none());
    assert!(!manager.dirty());
}

#[test]
fn access_selection_respects_read_only_feature_worker_and_download_guards() {
    for guard in ["read-only", "features", "worker", "downloads"] {
        let root = crate::snippets::tests::Profile::new();
        let mut manager = manager(&root.0, guard != "read-only");
        manager.local.hf.token = Some("fixture-first".into());
        match guard {
            "features" => manager.general.features_enabled = false,
            "worker" => {
                manager.local.request = Some(Request::Runtime {
                    cancel: runtime_package::Cancel::test_token().0,
                    requires_ai: false,
                })
            }
            "downloads" => manager.local.set_model_downloads_allowed(false),
            _ => {}
        }
        let before = manager.local_state.clone();
        if guard == "downloads" {
            assert!(!manager.search_target_available(Target::Setting(ACCESS)));
        } else {
            let messages = press(
                &mut manager,
                ACCESS,
                credentials(),
                &[Named::Space, Named::End, Named::Enter],
            );
            assert!(!messages.iter().any(|message| matches!(
                message,
                M::Local(Message::HuggingFace(HubAction::Token(_)))
            )));
        }
        manager.page = ManagerPage::LocalPreferences;
        manager.local_section = LocalSection::HuggingFace;
        dispatch(
            &mut manager,
            vec![M::Local(Message::HuggingFace(HubAction::Token(
                Token::Anonymous,
            )))],
        );
        assert_eq!(manager.local.hf.token.as_deref(), Some("fixture-first"));
        assert_eq!(manager.local_state, before);
    }
}

#[test]
fn selecting_a_reference_does_not_bypass_page_or_vault_request_guards() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = manager(&root.0, true);
    let messages = press(
        &mut manager,
        ACCESS,
        credentials(),
        &[Named::Space, Named::End, Named::Enter],
    );
    dispatch(&mut manager, messages);
    dispatch(
        &mut manager,
        vec![M::Local(Message::HuggingFace(HubAction::Search))],
    );
    assert!(!manager.local.busy());
    assert!(
        manager.local.status.is_none(),
        "preferences must not dispatch Hub requests"
    );
    manager.page = ManagerPage::LocalModels;
    dispatch(
        &mut manager,
        vec![M::Local(Message::HuggingFace(HubAction::Search))],
    );
    assert_eq!(
        manager.local.status.as_deref(),
        Some("Unlock the vault to use the selected Hugging Face token.")
    );
    assert!(!manager.local.busy());
    assert!(!manager.dirty());
}

#[test]
fn setup_action_opens_the_embedding_wizard_and_cancel_preserves_configuration() {
    for key in [Named::Space, Named::Enter] {
        let root = crate::snippets::tests::Profile::new();
        let mut manager = manager(&root.0, true);
        let before = manager.local_state.clone();
        let messages = press(&mut manager, SETUP, Vec::new(), &[key]);
        assert!(matches!(
            messages.as_slice(),
            [M::Setup(setup::Message::Open(Some(setup::Role::Embedding)))]
        ));
        dispatch(&mut manager, messages);
        assert!(manager.setup.is_some());
        let cancel = manager.update(M::Setup(setup::Message::Cancel));
        finish(&mut manager, cancel);
        assert!(manager.setup.is_none());
        assert_eq!(manager.local_state, before);
        assert!(!manager.dirty());
        assert!(!manager.local.busy());
    }
}

#[test]
fn setup_disabled_states_do_not_emit_or_accept_an_open_action() {
    for guard in ["read-only", "features", "dirty", "worker"] {
        let root = crate::snippets::tests::Profile::new();
        let mut manager = manager(&root.0, guard != "read-only");
        match guard {
            "features" => manager.general.features_enabled = false,
            "dirty" => manager.local_state.endpoint = "127.0.0.1:11999".into(),
            "worker" => {
                manager.local.request = Some(Request::Runtime {
                    cancel: runtime_package::Cancel::test_token().0,
                    requires_ai: false,
                })
            }
            _ => {}
        }
        let before = manager.local_state.clone();
        let messages = press(
            &mut manager,
            SETUP,
            Vec::new(),
            &[Named::Space, Named::Enter],
        );
        assert!(
            !messages
                .iter()
                .any(|message| matches!(message, M::Setup(_)))
        );
        dispatch(
            &mut manager,
            vec![M::Setup(setup::Message::Open(Some(setup::Role::Embedding)))],
        );
        assert!(manager.setup.is_none());
        assert_eq!(manager.local_state, before);
    }
}

#[test]
fn refresh_action_reloads_policy_inventory_and_preserves_preferences_even_with_ai_off() {
    for ai_enabled in [false, true] {
        let root = crate::snippets::tests::Profile::new();
        let mut manager = manager(&root.0, true);
        manager.general.features_enabled = ai_enabled;
        unavailable(&mut manager);
        let before = manager.local_state.clone();
        let messages = press(&mut manager, REFRESH, Vec::new(), &[Named::Enter]);
        assert!(matches!(
            messages.as_slice(),
            [M::Local(Message::RefreshEmbeddingModels)]
        ));
        let refresh = manager.update(messages.into_iter().next().unwrap());
        assert!(
            manager.local.policy_embedding_load.is_some(),
            "refresh must reload policy models as well as the managed registry"
        );
        let observed = finish(&mut manager, refresh);
        assert!(
            observed
                .iter()
                .any(|message| matches!(message, M::Local(Message::PolicyEmbeddingsLoaded(_))))
        );
        assert!(manager.local.policy_embedding_load.is_none());
        assert!(
            !manager
                .local
                .policy_embeddings
                .as_ref()
                .unwrap()
                .unavailable
        );
        if !manager.local.embedding_inventory_ready() {
            assert_eq!(
                manager.local.status.as_deref(),
                Some("A managed local model operation is already running")
            );
        }
        assert_eq!(manager.local_state, before);
        assert!(!manager.local.busy());
    }
}

#[test]
fn refresh_rejects_read_only_and_pending_inventory_states() {
    for guard in ["read-only", "worker", "policy"] {
        let root = crate::snippets::tests::Profile::new();
        let mut manager = manager(&root.0, guard != "read-only");
        unavailable(&mut manager);
        match guard {
            "worker" => {
                manager.local.request = Some(Request::Runtime {
                    cancel: runtime_package::Cancel::test_token().0,
                    requires_ai: false,
                })
            }
            "policy" => {
                let (load, task) = ModelInventory::start(
                    |_| PolicyEmbeddings::default(),
                    PolicyEmbeddings::default,
                    Message::PolicyEmbeddingsLoaded,
                );
                drop(task);
                manager.local.policy_embedding_load = Some(load);
            }
            _ => {}
        }
        let before = manager.local_state.clone();
        assert!(!manager.search_target_available(Target::Setting(REFRESH)));
        dispatch(
            &mut manager,
            vec![M::Local(Message::RefreshEmbeddingModels)],
        );
        assert!(
            manager
                .local
                .policy_embeddings
                .as_ref()
                .unwrap()
                .unavailable
        );
        assert_eq!(manager.local_state, before);
    }
}

#[test]
fn unavailable_actions_are_not_offered_as_search_results() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = manager(&root.0, true);
    manager.local_state.embedding = "configured-model".into();
    for setting in [SETUP, REFRESH] {
        assert!(!manager.search_target_available(Target::Setting(setting)));
        let _ = manager.update(M::Search(setting.title().into()));
        assert!(
            !manager
                .search_results()
                .any(|target| target == Target::Setting(setting))
        );
    }
}
