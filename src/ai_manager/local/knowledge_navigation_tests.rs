use super::navigation_tests::Ui;
use super::*;
use crate::ai_manager::search::{InventoryAction, KnowledgeSetting as K, Setting};
use crate::ai_manager::{Dialog as Manager, Message as M, Page as ManagerPage};
use iced::advanced::widget::{Operation, operation};
use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::Id;
use iced::{Rectangle, Size, Vector};

fn fixture(root: &Path, editable: bool, stores: usize) -> Manager {
    let mut state = State::default();
    for i in 0..stores {
        let mut store = Store::new(&format!("Keyboard store {i:02}")).unwrap();
        store.embedding = Some(Embedding {
            endpoint: "127.0.0.1:1".into(),
            model: "fixture".into(),
            managed_model: None,
        });
        if i == 0 {
            for n in 0..129 {
                let path = root.join(format!("file-{n:03}.txt"));
                std::fs::write(&path, "Keyboard source excerpt.").unwrap();
                store.add_source(path).unwrap();
            }
            let folder = root.join("folder");
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("topic.txt"), "Folder excerpt.").unwrap();
            let (reply, _cancel) = store.folder_review(folder).unwrap();
            store
                .approve_folder(&reply.recv_blocking().unwrap().unwrap())
                .unwrap();
        }
        store.validate().unwrap();
        state.stores.push(store);
    }
    let mut manager = Manager::new(
        Arc::new(Configuration {
            local: state,
            ..Configuration::default()
        }),
        root.into(),
        Vec::new(),
        editable,
        None,
    );
    manager.page = ManagerPage::Knowledge;
    manager.local.select_store((stores > 0).then_some(0));
    manager
}
fn stores_id() -> Id {
    Id::from("ai-manager-knowledge-store-table")
}
fn sources_id() -> Id {
    Id::from("ai-manager-knowledge-source-table")
}
fn setting(manager: &Manager, value: K) -> Id {
    manager.revealed.control_id(Setting::Knowledge(value))
}
fn focus(ui: &mut Ui, manager: &Manager, target: Id) {
    for _ in 0..100 {
        if ui
            .probe(manager)
            .iter()
            .any(|item| item.focused && item.id == Some(target.clone()))
        {
            ui.focused(manager);
            return;
        }
        ui.tab(manager, false);
    }
    panic!("unreachable keyboard target {target:?}");
}
fn dispatch(ui: &mut Ui, manager: &mut Manager, message: M) {
    let task = manager.update(message);
    let replies = ui.collect(manager, task);
    for reply in replies {
        dispatch(ui, manager, reply);
    }
}
fn key(ui: &mut Ui, manager: &mut Manager, value: Named, modifiers: Modifiers) {
    let (messages, status) = ui.press_key(manager, Key::Named(value), modifiers, false);
    assert_eq!(status, [iced::event::Status::Captured]);
    for message in messages {
        dispatch(ui, manager, message);
    }
}
fn send(manager: &mut Manager, message: Message) {
    let _ = manager.update(M::Local(message));
}
fn selected_file(manager: &mut Manager) -> PathBuf {
    let path = manager.local_state.stores[0].sources[0].clone();
    send(
        manager,
        Message::SelectKnowledgeSource(0, SourceKind::File, path.clone()),
    );
    path
}
fn explicit(ui: &mut Ui, manager: &Manager, matches: fn(&M) -> bool) -> M {
    for value in [Named::Space, Named::Enter] {
        assert!(ui.press_event(manager, value, false, true).0.is_empty());
    }
    let messages = ui.press(manager, Named::Space, false).0;
    assert_eq!(messages.len(), 1, "one explicit action: {messages:?}");
    assert!(matches(&messages[0]), "wrong action: {messages:?}");
    messages.into_iter().next().unwrap()
}

#[test]
fn inventory_search_reveals_an_existing_store_and_focuses_explicit_actions_on_first_visit() {
    let root = crate::snippets::tests::Profile::new();
    for size in [Size::new(760.0, 480.0), Size::new(1120.0, 800.0)] {
        for selection in [None, Some(usize::MAX)] {
            for action in [
                InventoryAction::ConfigureStore,
                InventoryAction::OpenTestSearch,
                InventoryAction::Refresh,
                InventoryAction::AddFiles,
                InventoryAction::AddFolder,
            ] {
                let mut manager = fixture(&root.0, true, 3);
                manager.local.select_store(selection);
                manager.page = ManagerPage::General;
                let before = manager.local_state.clone();
                let target = Setting::Knowledge(K::Inventory(action));
                let _ = manager.update(M::Search(
                    Setting::Knowledge(K::Inventory(action)).title().into(),
                ));
                assert_eq!(
                    manager.search_results().next(),
                    Some(crate::ai_manager::search::Target::Setting(target))
                );
                let task = manager.update(M::SearchChoose);
                assert_eq!(manager.local.selected, Some(0), "{action:?}");
                assert_eq!(manager.revealed.setting, Some(target));
                let mut ui = Ui::new(size);
                ui.apply(&manager, task);
                let id = setting(&manager, K::Inventory(action));
                assert!(
                    ui.probe(&manager).iter().any(|item| {
                        item.id == Some(id.clone()) && item.focused && item.visible
                    })
                );
                let messages = ui.press(&manager, Named::Space, false).0;
                assert_eq!(messages.len(), 1);
                assert!(matches!(
                    (&action, &messages[0]),
                    (
                        InventoryAction::ConfigureStore,
                        M::Local(Message::KnowledgeSettings(
                            knowledge_settings::Action::Open { create: false }
                        )),
                    ) | (
                        InventoryAction::OpenTestSearch,
                        M::Local(Message::RevealKnowledgeSetting(K::TestQuery)),
                    ) | (
                        InventoryAction::Refresh,
                        M::Local(Message::RefreshKnowledgeInventory)
                    ) | (
                        InventoryAction::AddFiles,
                        M::Local(Message::PickNativeKnowledgeSources(SourceKind::File)),
                    ) | (
                        InventoryAction::AddFolder,
                        M::Local(Message::PickNativeKnowledgeSources(SourceKind::Folder)),
                    )
                ));
                assert_eq!(manager.local_state, before);
                assert!(!manager.local.busy() && !manager.local.consent_current());
                assert!(manager.knowledge_settings_title().is_none());
                assert!(!manager.local.knowledge_source_picker_open());
                assert!(!manager.dirty());
                assert!(!root.0.join("ai-manager.json").exists());
            }
        }
    }
}

#[test]
fn inventory_search_preserves_a_later_store_and_its_explicit_source_selection() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = fixture(&root.0, true, 3);
    let file = root.0.join("later-store.txt");
    std::fs::write(&file, "Keep the selected store and source.").unwrap();
    manager.local_state.stores[2]
        .add_source(file.clone())
        .unwrap();
    send(&mut manager, Message::SelectStore(2));
    send(
        &mut manager,
        Message::SelectKnowledgeSource(2, SourceKind::File, file),
    );
    let before = manager.local_state.clone();
    let sources = manager.local.selected_sources.clone();
    assert_eq!(sources.len(), 1);
    for action in [
        InventoryAction::ConfigureStore,
        InventoryAction::OpenTestSearch,
        InventoryAction::Refresh,
        InventoryAction::AddFiles,
        InventoryAction::AddFolder,
        InventoryAction::CancelIndexing,
        InventoryAction::SyncMode,
        InventoryAction::AdvancedSource,
        InventoryAction::ToggleSource,
        InventoryAction::RemoveSources,
    ] {
        let _ = manager.update(M::Search(
            Setting::Knowledge(K::Inventory(action)).title().into(),
        ));
        let _ = manager.update(M::SearchChoose);
        assert_eq!(
            manager.revealed.setting,
            Some(Setting::Knowledge(K::Inventory(action)))
        );
        assert_eq!(manager.local.selected, Some(2));
        assert_eq!(manager.local.selected_sources, sources);
        assert_eq!(manager.local_state, before);
        assert!(!manager.local.busy() && !manager.local.consent_current());
        assert!(manager.knowledge_settings_title().is_none());
        assert!(!manager.local.knowledge_source_picker_open());
        assert!(!root.0.join("ai-manager.json").exists());
    }
}

fn visible_row(ui: &mut Ui, manager: &Manager, list: Id, row: Id) {
    struct Visible {
        list: Id,
        row: Id,
        viewport: Option<(Rectangle, Vector)>,
        bounds: Option<Rectangle>,
    }
    impl Operation for Visible {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }
        fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
            if id == Some(&self.row) {
                self.bounds = Some(bounds);
            }
        }
        fn scrollable(
            &mut self,
            id: Option<&Id>,
            bounds: Rectangle,
            _: Rectangle,
            translation: Vector,
            _: &mut dyn operation::Scrollable,
        ) {
            if id == Some(&self.list) {
                self.viewport = Some((bounds, translation));
            }
        }
        fn finish(&self) -> operation::Outcome<()> {
            let (bounds, (viewport, offset)) = self
                .bounds
                .zip(self.viewport)
                .expect("selected row and its viewport");
            assert!(
                bounds.y - offset.y >= viewport.y - 0.5
                    && bounds.y + bounds.height - offset.y <= viewport.y + viewport.height + 0.5,
                "selected row must be fully visible: {bounds:?}, {viewport:?}, {offset:?}"
            );
            operation::Outcome::None
        }
    }
    ui.apply(
        manager,
        iced_runtime::task::effect(iced_runtime::Action::widget(Visible {
            list,
            row,
            viewport: None,
            bounds: None,
        })),
    );
}

#[test]
fn knowledge_parent_cycles_every_enabled_control_at_both_sizes_without_selecting_or_starting_work()
{
    let root = crate::snippets::tests::Profile::new();
    for size in [Size::new(800.0, 550.0), Size::new(1120.0, 800.0)] {
        for variant in [
            "empty",
            "populated",
            "selected",
            "path",
            "consent",
            "automatic",
            "readonly",
            "busy",
            "folder-review",
            "store-removal",
        ] {
            let mut manager = fixture(
                &root.0,
                variant != "readonly",
                if variant == "empty" { 0 } else { 3 },
            );
            if matches!(variant, "selected" | "path") {
                selected_file(&mut manager);
            }
            if variant == "path" {
                manager.local.manual_source = true;
                manager.local.source = root.0.join("file-000.txt").display().to_string();
            }
            if variant == "consent" {
                send(&mut manager, Message::Consent(true));
                manager.local.query = "reviewed query".into();
            }
            if variant == "automatic" {
                manager.local_state.stores[0]
                    .set_file_sync(root.0.join("file-000.txt"), SyncMode::Automatic);
            }
            if variant == "busy" {
                manager.local.request = Some(Request::Ai {
                    _cancel: local_ai::Cancel::test_handle(),
                });
            }
            if variant == "folder-review" {
                let (reply, _cancel) = manager.local_state.stores[0]
                    .folder_review(root.0.join("folder"))
                    .unwrap();
                manager.local.folder_review = Some(reply.recv_blocking().unwrap().unwrap());
            }
            if variant == "store-removal" {
                manager.local.confirm_remove = true;
            }
            let before = manager.local_state.clone();
            let selection = manager.local.selected_sources.clone();
            let mut ui = Ui::new(size);
            let count = ui.probe(&manager).len();
            eprintln!("Knowledge cycle {variant} {size:?}: {count} controls");
            assert!(
                count >= 10,
                "{variant}: navigation and footer remain reachable"
            );
            if matches!(
                variant,
                "populated"
                    | "selected"
                    | "path"
                    | "consent"
                    | "automatic"
                    | "folder-review"
                    | "store-removal"
            ) {
                for target in [
                    stores_id(),
                    sources_id(),
                    setting(&manager, K::Create),
                    setting(&manager, K::Inventory(InventoryAction::ConfigureStore)),
                    setting(&manager, K::FolderSync),
                    setting(&manager, K::EmbeddingConsent),
                    setting(&manager, K::TestQuery),
                ] {
                    assert!(
                        ui.probe(&manager)
                            .iter()
                            .any(|item| item.id == Some(target.clone())),
                        "missing {target:?} in {variant}"
                    );
                }
            }
            if matches!(variant, "readonly" | "busy") {
                assert!(
                    !ui.probe(&manager)
                        .iter()
                        .any(|item| item.id == Some(stores_id())
                            || item.id == Some(sources_id())
                            || item.id == Some(setting(&manager, K::EmbeddingConsent)))
                );
            }
            ui.tab(&manager, false);
            for backwards in [false, true] {
                assert_eq!(ui.cycle(&manager, backwards).len(), count, "{variant}");
            }
            assert_eq!(manager.local_state, before);
            assert_eq!(manager.local.selected_sources, selection);
            assert_eq!(manager.local.busy(), variant == "busy");
            assert!(!root.0.join("ai-manager.json").exists());
        }
    }
}

#[test]
fn store_arrows_reveal_the_last_row_preserve_same_store_drafts_and_enter_opens_only_configuration()
{
    let root = crate::snippets::tests::Profile::new();
    let mut manager = fixture(&root.0, true, 32);
    let before = manager.local_state.clone();
    let mut ui = Ui::new(Size::new(800.0, 550.0));
    focus(&mut ui, &manager, stores_id());
    key(&mut ui, &mut manager, Named::End, Modifiers::empty());
    assert_eq!(manager.local.selected, Some(31));
    ui.focused(&manager);
    visible_row(
        &mut ui,
        &manager,
        knowledge_navigation::store_list_id(),
        knowledge_navigation::store_row_id(),
    );
    key(&mut ui, &mut manager, Named::Home, Modifiers::empty());
    assert_eq!(manager.local.selected, Some(0));
    let file = selected_file(&mut manager);
    send(&mut manager, Message::Consent(true));
    let consent = manager.local.consent_current();
    key(&mut ui, &mut manager, Named::Home, Modifiers::empty());
    assert!(
        manager
            .local
            .selected_sources
            .contains(&(SourceKind::File, file))
    );
    assert_eq!(manager.local.consent_current(), consent);
    assert!(
        ui.press_event(&manager, Named::Enter, false, true)
            .0
            .is_empty()
    );
    key(&mut ui, &mut manager, Named::Enter, Modifiers::empty());
    assert_eq!(
        manager.knowledge_settings_title(),
        Some("Configure knowledge store")
    );
    assert!(manager.focus_next(false).is_none());
    assert_eq!(manager.local_state, before);
    send(
        &mut manager,
        Message::KnowledgeSettings(knowledge_settings::Action::Cancel),
    );
    assert!(!manager.dirty() && !manager.local.busy());
}

#[test]
fn source_arrows_range_select_all_and_enter_keep_the_lead_visible_and_do_not_approve_sources() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = fixture(&root.0, true, 3);
    let before = manager.local_state.clone();
    let mut ui = Ui::new(Size::new(800.0, 550.0));
    focus(&mut ui, &manager, sources_id());
    key(&mut ui, &mut manager, Named::End, Modifiers::empty());
    assert_eq!(manager.local.selected_sources.len(), 1);
    assert!(
        manager
            .local
            .selected_sources
            .contains(&(SourceKind::Folder, root.0.join("folder")))
    );
    visible_row(
        &mut ui,
        &manager,
        knowledge_navigation::source_list_id(),
        knowledge_navigation::source_row_id(),
    );
    ui.focused(&manager);
    key(&mut ui, &mut manager, Named::Home, Modifiers::empty());
    visible_row(
        &mut ui,
        &manager,
        knowledge_navigation::source_list_id(),
        knowledge_navigation::source_row_id(),
    );
    key(&mut ui, &mut manager, Named::End, Modifiers::SHIFT);
    assert_eq!(manager.local.selected_sources.len(), 130);
    key(&mut ui, &mut manager, Named::ArrowUp, Modifiers::SHIFT);
    assert_eq!(manager.local.selected_sources.len(), 129);
    assert!(
        !manager
            .local
            .selected_sources
            .contains(&(SourceKind::Folder, root.0.join("folder")))
    );
    let (messages, status) = ui.press_key(
        &manager,
        Key::Character("a".into()),
        Modifiers::COMMAND,
        false,
    );
    assert_eq!(status, [iced::event::Status::Captured]);
    for message in messages {
        dispatch(&mut ui, &mut manager, message);
    }
    assert_eq!(manager.local.selected_sources.len(), 130);
    key(&mut ui, &mut manager, Named::Enter, Modifiers::empty());
    assert!(manager.knowledge_settings_title().is_none());
    for command in ["f", "s", "w"] {
        assert!(
            ui.press_key(
                &manager,
                Key::Character(command.into()),
                Modifiers::COMMAND,
                false
            )
            .0
            .is_empty()
        );
    }
    key(&mut ui, &mut manager, Named::Home, Modifiers::empty());
    key(&mut ui, &mut manager, Named::Enter, Modifiers::empty());
    assert!(manager.knowledge_source_advanced_open());
    assert_eq!(manager.local_state, before);
    assert!(!manager.local.busy());
    assert!(!manager.local.consent_current());
}

#[test]
fn parent_actions_have_separate_nonrepeating_keyboard_messages_and_toggle_only_the_named_source() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = fixture(&root.0, true, 3);
    let file = selected_file(&mut manager);
    let before = manager.local_state.clone();
    type ExpectedAction = fn(&M) -> bool;
    let cases: [(K, ExpectedAction); 11] = [
        (K::Create, |m| {
            matches!(
                m,
                M::Local(Message::KnowledgeSettings(
                    knowledge_settings::Action::Open { create: true }
                ))
            )
        }),
        (K::Inventory(InventoryAction::ConfigureStore), |m| {
            matches!(
                m,
                M::Local(Message::KnowledgeSettings(
                    knowledge_settings::Action::Open { create: false }
                ))
            )
        }),
        (K::ReviewStoreRemoval, |m| {
            matches!(m, M::Local(Message::ConfirmRemove(true)))
        }),
        (K::Inventory(InventoryAction::Refresh), |m| {
            matches!(m, M::Local(Message::RefreshKnowledgeInventory))
        }),
        (K::Inventory(InventoryAction::OpenTestSearch), |m| {
            matches!(m, M::Local(Message::RevealKnowledgeSetting(K::TestQuery)))
        }),
        (K::Inventory(InventoryAction::AddFiles), |m| {
            matches!(
                m,
                M::Local(Message::PickNativeKnowledgeSources(SourceKind::File))
            )
        }),
        (K::Inventory(InventoryAction::AddFolder), |m| {
            matches!(
                m,
                M::Local(Message::PickNativeKnowledgeSources(SourceKind::Folder))
            )
        }),
        (K::Update, |m| {
            matches!(m, M::Local(Message::ReviewSourceUpdates(0)))
        }),
        (K::Inventory(InventoryAction::SyncMode), |m| {
            matches!(m, M::Local(Message::OpenSourceSync(0)))
        }),
        (K::Inventory(InventoryAction::AdvancedSource), |m| {
            matches!(m, M::Local(Message::ConfigureFileSize(0, _)))
        }),
        (K::Inventory(InventoryAction::RemoveSources), |m| {
            matches!(m, M::Local(Message::ReviewSourceRemoval(0)))
        }),
    ];
    let mut ui = Ui::new(Size::new(800.0, 550.0));
    for (target, expected) in cases {
        focus(&mut ui, &manager, setting(&manager, target));
        let _ = explicit(&mut ui, &manager, expected);
    }
    assert_eq!(manager.local_state, before);
    assert!(!manager.local.busy() && !manager.dirty());
    focus(
        &mut ui,
        &manager,
        setting(&manager, K::Inventory(InventoryAction::ToggleSource)),
    );
    let message = explicit(&mut ui, &manager, |m| {
        matches!(m, M::Local(Message::SourceEnabled { enabled: false, .. }))
    });
    dispatch(&mut ui, &mut manager, message);
    assert!(!manager.local_state.stores[0].source_enabled(SourceKind::File, &file));
    assert!(
        manager.local_state.stores[0]
            .source_enabled(SourceKind::File, &root.0.join("file-001.txt"))
    );
    assert!(manager.dirty());
    assert!(!root.0.join("ai-manager.json").exists());
}

#[test]
fn folder_picker_consent_and_automatic_approval_remain_distinct_from_navigation_and_search_input() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = fixture(&root.0, true, 3);
    manager.local_state.stores[0].set_file_sync(root.0.join("file-000.txt"), SyncMode::Automatic);
    let before = manager.local_state.clone();
    let mut ui = Ui::new(Size::new(800.0, 550.0));
    focus(&mut ui, &manager, setting(&manager, K::FolderSync));
    ui.press(&manager, Named::Space, false);
    ui.press(&manager, Named::End, false);
    ui.tab(&manager, false);
    assert_eq!(
        manager.local.folder_options.options().unwrap().sync,
        SyncMode::Manual
    );
    focus(
        &mut ui,
        &manager,
        setting(&manager, K::AutomaticEmbeddingApproval),
    );
    let _ = explicit(&mut ui, &manager, |m| {
        matches!(m, M::Local(Message::ApproveAutomaticEmbedding(0)))
    });
    assert_eq!(manager.local_state, before);
    focus(&mut ui, &manager, setting(&manager, K::EmbeddingConsent));
    assert!(ui.press(&manager, Named::Enter, false).0.is_empty());
    assert!(
        ui.press_event(&manager, Named::Space, false, true)
            .0
            .is_empty()
    );
    key(&mut ui, &mut manager, Named::Space, Modifiers::empty());
    assert!(manager.local.consent_current());
    assert_eq!(manager.local_state, before);
    assert!(!manager.local.busy());
    focus(&mut ui, &manager, setting(&manager, K::TestQuery));
    assert!(
        ui.press_key(
            &manager,
            Key::Character("a".into()),
            Modifiers::COMMAND,
            false
        )
        .0
        .is_empty()
    );
    assert!(manager.local.selected_sources.is_empty());
    assert!(!root.0.join("ai-manager.json").exists());
}

#[test]
fn inline_folder_review_buttons_are_separate_from_approval_and_store_removal_cancel() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = fixture(&root.0, true, 3);
    let before = manager.local_state.clone();
    let (reply, _cancel) = manager.local_state.stores[0]
        .folder_review(root.0.join("folder"))
        .unwrap();
    manager.local.folder_review = Some(reply.recv_blocking().unwrap().unwrap());
    let mut ui = Ui::new(Size::new(800.0, 550.0));
    focus(&mut ui, &manager, setting(&manager, K::FolderReviewApprove));
    let _ = explicit(&mut ui, &manager, |m| {
        matches!(m, M::Local(Message::ApproveFolder))
    });
    assert_eq!(manager.local_state, before);
    assert!(!manager.local.consent_current());
    focus(&mut ui, &manager, setting(&manager, K::FolderReviewDiscard));
    let message = explicit(&mut ui, &manager, |m| {
        matches!(m, M::Local(Message::DiscardFolderReview))
    });
    dispatch(&mut ui, &mut manager, message);
    assert!(manager.local.folder_review.is_none());
    send(&mut manager, Message::ConfirmRemove(true));
    focus(&mut ui, &manager, setting(&manager, K::CancelStoreRemoval));
    let message = explicit(&mut ui, &manager, |m| {
        matches!(m, M::Local(Message::ConfirmRemove(false)))
    });
    dispatch(&mut ui, &mut manager, message);
    assert!(!manager.local.confirm_remove);
    assert_eq!(manager.local_state, before);
}

#[test]
fn stale_table_navigation_is_rejected_after_page_search_worker_permission_or_child_changes() {
    let root = crate::snippets::tests::Profile::new();
    for guard in ["page", "search", "busy", "readonly", "child", "close"] {
        let mut manager = fixture(&root.0, true, 3);
        let file = selected_file(&mut manager);
        let before = manager.local_state.clone();
        let selection = manager.local.selected_sources.clone();
        match guard {
            "page" => manager.page = ManagerPage::General,
            "search" => {
                let _ = manager.update(M::Search("source".into()));
            }
            "busy" => {
                manager.local.request = Some(Request::Ai {
                    _cancel: local_ai::Cancel::test_handle(),
                })
            }
            "readonly" => manager.editable = false,
            "child" => send(&mut manager, Message::ConfigureFileSize(0, file)),
            "close" => manager.prompt_close(Some(1)),
            _ => unreachable!(),
        }
        for event in [
            Message::NavigateKnowledgeStore(1),
            Message::NavigateKnowledgeSource(0, None, Modifiers::COMMAND),
        ] {
            assert!(
                iced_runtime::task::into_stream(manager.update(M::Local(event))).is_none(),
                "{guard} must not run or scroll stale navigation"
            );
        }
        assert_eq!(manager.local.selected, Some(0));
        assert_eq!(manager.local.selected_sources, selection);
        assert_eq!(manager.local_state, before);
    }
}

#[test]
fn busy_store_and_folder_reviews_reject_stale_approval_but_allow_cancel() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = fixture(&root.0, true, 3);
    let before = manager.local_state.clone();
    let (reply, _cancel) = manager.local_state.stores[0]
        .folder_review(root.0.join("folder"))
        .unwrap();
    manager.local.folder_review = Some(reply.recv_blocking().unwrap().unwrap());
    manager.local.confirm_remove = true;
    manager.local.request = Some(Request::Ai {
        _cancel: local_ai::Cancel::test_handle(),
    });
    send(&mut manager, Message::RemoveStore);
    send(&mut manager, Message::ApproveFolder);
    assert_eq!(manager.local_state, before);
    assert!(manager.local.confirm_remove && manager.local.folder_review.is_some());
    let mut ui = Ui::new(Size::new(800.0, 550.0));
    assert!(!ui.probe(&manager).iter().any(|item| item.id
        == Some(setting(&manager, K::ConfirmStoreRemoval))
        || item.id == Some(setting(&manager, K::FolderReviewApprove))));
    send(&mut manager, Message::ConfirmRemove(false));
    assert!(!manager.local.confirm_remove);
    assert!(manager.local.busy());
}
