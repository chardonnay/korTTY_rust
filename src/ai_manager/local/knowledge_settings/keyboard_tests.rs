use super::*;
use crate::ai_manager::local::navigation_tests::Ui;
use crate::ai_manager::{Configuration, Dialog as Manager, Message as M, Page};
use iced::{Size, keyboard::key::Named, widget::operation};
use std::sync::Arc;

fn fixture(root: &Path, editable: bool) -> Manager {
    let configuration = Configuration::decode(
        &serde_json::to_vec(&serde_json::json!({
            "local": { "stores": [Store::new("Keyboard store").unwrap()] }
        }))
        .unwrap(),
    )
    .unwrap();
    let mut manager = Manager::new(
        Arc::new(configuration),
        root.into(),
        Vec::new(),
        editable,
        None,
    );
    manager.page = Page::Knowledge;

    manager.local.select_store(Some(0));
    manager
        .local
        .open_knowledge_settings(&manager.local_state, false, false);
    manager
}
fn send(manager: &mut Manager, message: Message) {
    let _ = manager.update(M::Local(message));
}
fn action(manager: &mut Manager, action: Action) {
    send(manager, Message::KnowledgeSettings(action));
}
fn cycle(ui: &mut Ui, manager: &Manager, expected: usize) {
    let before = manager.local_state.clone();
    assert!(manager.focus_next(false).is_none());
    assert_eq!(ui.probe(manager).len(), expected);
    ui.tab(manager, false);
    for backwards in [false, true] {
        assert_eq!(ui.cycle(manager, backwards).len(), expected);
    }
    assert!(!manager.local.busy());
    assert_eq!(manager.local_state, before);
}
fn focus(ui: &mut Ui, manager: &Manager, setting: KnowledgeSetting) {
    let id = manager.revealed.control_id(Setting::Knowledge(setting));
    for _ in 0..30 {
        ui.tab(manager, false);
        if ui.focused(manager).1 == Some(id.clone()) {
            return;
        }
    }
    panic!("knowledge setting was not reachable");
}

#[test]
fn compact_and_normal_store_forms_cycle_and_reveal_every_enabled_control() {
    let root = crate::snippets::tests::Profile::new();
    for size in [Size::new(440.0, 278.0), Size::new(668.0, 470.0)] {
        for backend in [
            None,
            Some(knowledge_backend::Backend::Local),
            Some(knowledge_backend::Backend::Qdrant),
        ] {
            let mut manager = fixture(&root.0, true);
            if let Some(backend) = backend {
                action(&mut manager, Action::Advanced);
                send(
                    &mut manager,
                    Message::KnowledgeBackend {
                        store: 0,
                        edit: knowledge_backend::Edit::Backend(backend),
                    },
                );
            }
            let count = match backend {
                None => 6,
                Some(knowledge_backend::Backend::Local) => 10,
                Some(knowledge_backend::Backend::Qdrant) => 14,
            };
            cycle(&mut Ui::child(size), &manager, count);
        }
    }
}

#[test]
fn keyboard_agent_toggle_save_cancel_and_repeat_keep_the_store_draft_scoped() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = fixture(&root.0, true);
    let original = manager.local_state.clone();
    let mut ui = Ui::child(Size::new(440.0, 278.0));
    focus(&mut ui, &manager, KnowledgeSetting::AgentKnowledge);
    assert!(ui.press(&manager, Named::Enter, false).0.is_empty());
    assert!(
        ui.press_event(&manager, Named::Space, false, true)
            .0
            .is_empty()
    );
    let messages = ui.press(&manager, Named::Space, false).0;
    assert!(matches!(
        messages.as_slice(),
        [M::Local(Message::EnableAutonomousKnowledge {
            store: 0,
            enabled: true
        })]
    ));
    for message in messages {
        let _ = manager.update(message);
    }
    assert_eq!(manager.local_state, original);
    action(
        &mut manager,
        Action::Name("Cancelled keyboard draft".into()),
    );
    ui.tab(&manager, true); // Embedding
    ui.tab(&manager, true); // Name
    ui.tab(&manager, true); // Cancel
    assert!(
        ui.press_event(&manager, Named::Enter, false, true)
            .0
            .is_empty()
    );
    let messages = ui.press(&manager, Named::Enter, false).0;
    assert!(matches!(
        messages.as_slice(),
        [M::Local(Message::KnowledgeSettings(Action::Cancel))]
    ));
    for message in messages {
        let _ = manager.update(message);
    }
    assert!(manager.knowledge_settings_title().is_none());
    assert_eq!(manager.local_state, original);

    manager
        .local
        .open_knowledge_settings(&manager.local_state, false, false);
    action(&mut manager, Action::Name("Saved keyboard draft".into()));
    let mut ui = Ui::child(Size::new(668.0, 278.0));
    ui.tab(&manager, true); // Cancel
    ui.tab(&manager, true); // Save
    assert!(
        ui.press_event(&manager, Named::Space, false, true)
            .0
            .is_empty()
    );
    let messages = ui.press(&manager, Named::Space, false).0;
    assert!(matches!(
        messages.as_slice(),
        [M::Local(Message::KnowledgeSettings(Action::Apply))]
    ));
    for message in messages {
        let _ = manager.update(message);
    }
    assert!(manager.knowledge_settings_title().is_none());
    assert_eq!(manager.local_state.stores[0].name, "Saved keyboard draft");
    assert_eq!(manager.local_state.stores[0].id(), original.stores[0].id());
    assert!(manager.dirty());
}

#[test]
fn backend_menu_tab_cancels_and_numeric_keys_only_edit_the_open_form() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = fixture(&root.0, true);
    action(&mut manager, Action::Advanced);
    let original = manager.local_state.clone();
    manager.revealed.setting = Some(Setting::Knowledge(KnowledgeSetting::LocalDimensions));
    let mut ui = Ui::child(Size::new(440.0, 470.0));
    focus(&mut ui, &manager, KnowledgeSetting::VectorStorage);
    assert!(ui.press(&manager, Named::Space, false).0.is_empty());
    assert!(ui.press(&manager, Named::End, false).0.is_empty());
    ui.tab(&manager, false);
    assert_eq!(
        ui.focused(&manager).1,
        Some(
            manager
                .revealed
                .control_id(Setting::Knowledge(KnowledgeSetting::LocalDimensions))
        )
    );
    assert!(
        manager
            .local
            .knowledge_settings
            .as_ref()
            .unwrap()
            .store
            .qdrant
            .is_none()
    );
    let messages = ui.press(&manager, Named::ArrowUp, false).0;
    assert!(
        matches!(messages.as_slice(),[M::Local(Message::KnowledgeBackend{store:0,edit:knowledge_backend::Edit::Dimensions(value)})] if value=="1024")
    );
    for message in messages {
        let _ = manager.update(message);
    }
    assert_eq!(
        manager
            .local
            .knowledge_settings
            .as_ref()
            .unwrap()
            .store
            .local_dimensions,
        Some(1024)
    );
    assert_eq!(manager.local_state, original);
    focus(&mut ui, &manager, KnowledgeSetting::VectorStorage);
    ui.press(&manager, Named::Space, false);
    ui.press(&manager, Named::End, false);
    let messages = ui.press(&manager, Named::Enter, false).0;
    assert!(matches!(
        messages.as_slice(),
        [M::Local(Message::KnowledgeBackend {
            store: 0,
            edit: knowledge_backend::Edit::Backend(knowledge_backend::Backend::Qdrant)
        })]
    ));
    for message in messages {
        let _ = manager.update(message);
    }
    manager.revealed.setting = Some(Setting::Knowledge(
        KnowledgeSetting::QdrantCredentialVariable,
    ));
    focus(&mut ui, &manager, KnowledgeSetting::QdrantAuthentication);
    ui.press(&manager, Named::Space, false);
    ui.tab(&manager, false);
    assert_eq!(
        ui.focused(&manager).1,
        Some(manager.revealed.control_id(Setting::Knowledge(
            KnowledgeSetting::QdrantCredentialVariable
        )))
    );
    assert_eq!(manager.local_state, original);
    assert!(!manager.local.busy());
}

#[test]
fn read_only_empty_name_and_populated_store_skip_unavailable_controls() {
    let root = crate::snippets::tests::Profile::new();
    let manager = fixture(&root.0, false);
    let mut ui = Ui::child(Size::new(440.0, 278.0));
    cycle(&mut ui, &manager, 2); // Advanced and Cancel are inspection actions.
    let mut manager = fixture(&root.0, true);
    action(&mut manager, Action::Name(String::new()));
    cycle(&mut Ui::child(Size::new(440.0, 278.0)), &manager, 5);
    action(&mut manager, Action::Cancel);
    manager.local_state.stores[0]
        .add_source(root.0.join("fixture.txt"))
        .unwrap();
    manager
        .local
        .open_knowledge_settings(&manager.local_state, false, true);
    cycle(&mut Ui::child(Size::new(440.0, 470.0)), &manager, 5); // Name, Agent, Advanced, Save, Cancel.
}

#[test]
fn new_store_source_kind_menu_and_cancel_preserve_the_parent_draft() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = fixture(&root.0, true);
    action(&mut manager, Action::Cancel);
    manager
        .local
        .open_knowledge_settings(&manager.local_state, true, false);
    action(&mut manager, Action::Name("New keyboard store".into()));
    action(&mut manager, Action::Apply);
    assert!(matches!(
        manager.local.source_picker,
        Some(KnowledgeSourcePicker::ChooseInitial(SourceKind::Folder))
    ));
    let mut ui = Ui::child(Size::new(440.0, 178.0));
    cycle(&mut ui, &manager, 3);
    ui.apply(
        &manager,
        operation::focus(iced::widget::Id::from(
            "ai-manager-initial-knowledge-source",
        )),
    );
    ui.press(&manager, Named::Space, false);
    ui.press(&manager, Named::Home, false);
    ui.tab(&manager, false);
    assert!(matches!(
        manager.local.source_picker,
        Some(KnowledgeSourcePicker::ChooseInitial(SourceKind::Folder))
    ));
    // Continue is separate and must not be triggered by opening/traversing the menu.
    ui.tab(&manager, false);
    assert!(
        ui.press_event(&manager, Named::Space, false, true)
            .0
            .is_empty()
    );
    let messages = ui.press(&manager, Named::Space, false).0;
    assert!(matches!(
        messages.as_slice(),
        [M::Local(Message::CloseKnowledgeSourcePicker)]
    ));
    for message in messages {
        let _ = manager.update(message);
    }
    assert!(manager.knowledge_settings_title().is_none());
    assert_eq!(manager.local_state.stores.len(), 1);
    assert!(!manager.local.busy() && !manager.dirty());
}

#[test]
fn keyboard_role_bindings_keep_the_expected_profile_and_cancel_discards_them() {
    use crate::ai_manager::profiles::ProfileRef;
    let root = crate::snippets::tests::Profile::new();
    let configuration=Configuration::decode(br#"{
        "profiles":{"profiles":[{"id":1,"name":"Role fixture","endpoint":"127.0.0.1:11434","model":"fixture"}],"last_id":1,"default":1},
        "local":{"roles":[1,1,null,null],"stores":[{"name":"Role store","sources":[]}]}
    }"#).unwrap();
    let mut manager = Manager::new(
        Arc::new(configuration),
        root.0.clone(),
        Vec::new(),
        true,
        None,
    );
    manager.page = Page::Knowledge;
    manager.local.select_store(Some(0));
    manager
        .local
        .open_knowledge_settings(&manager.local_state, false, false);
    let original = manager.local_state.clone();
    let mut ui = Ui::child(Size::new(440.0, 278.0));
    cycle(&mut ui, &manager, 8);
    for (role, setting) in [
        (Role::Text, KnowledgeSetting::TerminalChatProfile),
        (Role::Coding, KnowledgeSetting::CodeAnalysisProfile),
    ] {
        focus(&mut ui, &manager, setting);
        let messages = ui.press(&manager, Named::Space, false).0;
        assert!(
            matches!(messages.as_slice(),[M::Local(Message::BindKnowledgeProfile{store:0,role:actual,expected_role:ProfileRef::Numeric(1),binding:Some(ProfileRef::Numeric(1))})] if *actual==role)
        );
        for message in messages {
            let _ = manager.update(message);
        }
    }
    let draft = &manager.local.knowledge_settings.as_ref().unwrap().store;
    assert_eq!(draft.text_profile, Some(ProfileRef::Numeric(1)));
    assert_eq!(draft.coding_profile, Some(ProfileRef::Numeric(1)));
    assert_eq!(manager.local_state, original);
    action(&mut manager, Action::Cancel);
    assert_eq!(manager.local_state, original);
    assert!(!manager.dirty());
}
