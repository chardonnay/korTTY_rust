use super::*;
use crate::ai_manager::local::navigation_tests::Ui;
use crate::ai_manager::local::{SOURCE_REVIEW_PAGE_SIZE, knowledge::source::SyncMode};
use crate::ai_manager::{Configuration, Dialog as Manager, Message as M, Page};
use iced::{Size, keyboard::key::Named, widget::operation};
use std::sync::Arc;

#[test]
fn new_store_source_selection_keeps_child_content_until_approval_or_cancel() {
    for kind in [SourceKind::File, SourceKind::Folder] {
        for approve in [false, true] {
            let profile = crate::snippets::tests::Profile::new();
            let root = profile.0.canonicalize().unwrap();
            let folder = root.join("sources");
            std::fs::create_dir(&folder).unwrap();
            let file = folder.join("notes.txt");
            std::fs::write(&file, "A separately reviewed source excerpt.").unwrap();
            let mut manager = Manager::new(
                Arc::new(Configuration::default()),
                root.clone(),
                Vec::new(),
                true,
                None,
            );
            manager.open_knowledge_form_for_test();
            send(
                &mut manager,
                Message::KnowledgeSettings(Action::Name("New store".into())),
            );
            send(&mut manager, Message::KnowledgeSettings(Action::Apply));
            assert_eq!(
                manager.knowledge_settings_title(),
                Some("Create knowledge store")
            );
            let _ = manager.update(M::Local(Message::PickNativeKnowledgeSources(kind)));
            let ticket = manager.local.generation;
            assert_eq!(
                manager.local.pending_native_knowledge_kind(ticket),
                Some(kind)
            );
            assert_eq!(
                manager.knowledge_settings_title(),
                Some("Create knowledge store")
            );
            assert!(manager.knowledge_settings_height().is_some());
            assert!(manager.knowledge_settings_view(Vec::new()).is_some());

            let selected = if kind == SourceKind::Folder {
                folder
            } else {
                file
            };
            let task = manager.update(M::Local(Message::NativeKnowledgeSourcesPicked(
                ticket,
                Some(vec![selected]),
            )));
            assert_eq!(
                manager.knowledge_settings_title(),
                Some("Create knowledge store")
            );
            assert!(manager.knowledge_settings_height().is_some());
            assert!(manager.knowledge_settings_view(Vec::new()).is_some());
            let mut ui = Ui::child(Size::new(668.0, 550.0));
            for message in ui.collect(&manager, task) {
                let _ = manager.update(message);
            }
            assert!(manager.local_state.stores.is_empty());
            assert_eq!(
                manager.knowledge_settings_title(),
                Some(if kind == SourceKind::File {
                    "Review files"
                } else {
                    "Create knowledge store"
                })
            );
            assert!(manager.knowledge_settings_height().is_some());
            assert!(manager.knowledge_settings_view(Vec::new()).is_some());
            let minimum = if kind == SourceKind::Folder {
                Size::new(440.0, 170.0)
            } else {
                Size::new(630.0, 350.0)
            };
            for size in [Size::new(668.0, 550.0), minimum] {
                let mut ui = Ui::child(size);
                let expected = 3;
                assert_eq!(ui.probe(&manager).len(), expected);
                ui.tab(&manager, false);
                assert_eq!(ui.cycle(&manager, false).len(), expected);
                assert_eq!(ui.cycle(&manager, true).len(), expected);
            }
            if approve {
                let task = manager.update(M::Local(if kind == SourceKind::Folder {
                    Message::ApproveFolder
                } else {
                    Message::ApproveBrowsedKnowledgeFiles
                }));
                for message in ui.collect(&manager, task) {
                    let _ = manager.update(message);
                }
                assert_eq!(manager.local_state.stores.len(), 1);
                assert_eq!(
                    manager.local_state.stores[0].sources.len()
                        + manager.local_state.stores[0].folders.len(),
                    1
                );
                assert!(!manager.local.consent);
            } else {
                send(&mut manager, Message::CloseKnowledgeSourcePicker);
                assert!(manager.local_state.stores.is_empty());
                send(
                    &mut manager,
                    Message::NativeKnowledgeSourcesPicked(
                        ticket,
                        Some(vec![root.join("sources/notes.txt")]),
                    ),
                );
                assert!(manager.local_state.stores.is_empty());
            }
            assert!(manager.knowledge_settings_title().is_none());
            assert!(manager.knowledge_settings_height().is_none());
            assert!(manager.knowledge_settings_view(Vec::new()).is_none());
            assert!(!root.join("ai-manager.json").exists());
            assert!(!root.join("knowledge-indexes").exists());
        }
    }
}

fn fixture(root: &Path, editable: bool) -> Manager {
    let folder = root.join("folder");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("notes.txt"), "Reviewed folder excerpt.").unwrap();
    let mut store = Store::new("Source keyboard store").unwrap();
    let (reply, _cancel) = store.folder_review(folder).unwrap();
    store
        .approve_folder(&reply.recv_blocking().unwrap().unwrap())
        .unwrap();
    for i in 0..=SOURCE_REVIEW_PAGE_SIZE {
        let file = root.join(format!("file-{i:03}.txt"));
        std::fs::write(&file, "Reviewed individual excerpt.").unwrap();
        store.add_source(file).unwrap();
    }
    let configuration = Configuration::decode(
        &serde_json::to_vec(&serde_json::json!({
            "local": {"stores": [store]}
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
}
fn send(manager: &mut Manager, message: Message) {
    let _ = manager.update(M::Local(message));
}
fn select_file(manager: &mut Manager) -> std::path::PathBuf {
    let file = manager.local_state.stores[0].sources[0].clone();
    manager.local.selected_sources =
        std::collections::BTreeSet::from([(SourceKind::File, file.clone())]);
    file
}
fn cycle(manager: &Manager, size: Size, count: usize) {
    let before = manager.local_state.clone();
    let mut ui = Ui::child(size);
    assert!(manager.focus_next(false).is_none());
    assert_eq!(ui.probe(manager).len(), count);
    ui.tab(manager, false);
    for backwards in [false, true] {
        assert_eq!(ui.cycle(manager, backwards).len(), count);
    }
    assert_eq!(manager.local_state, before);
    assert!(!manager.local.busy());
}
fn activate(ui: &mut Ui, manager: &Manager, expected: fn(&M) -> bool) -> M {
    assert!(
        ui.press_event(manager, Named::Space, false, true)
            .0
            .is_empty()
    );
    let messages = ui.press(manager, Named::Space, false).0;
    assert_eq!(messages.len(), 1, "one explicit action: {messages:?}");
    assert!(expected(&messages[0]), "unexpected action: {messages:?}");
    messages.into_iter().next().unwrap()
}
fn install_file_review(manager: &mut Manager) {
    let (reply, _cancel) = crate::ai_manager::local::file_review::start(
        manager.local_state.stores[0].sources.clone(),
        Some(1024),
    )
    .unwrap();
    manager.local.source_picker = Some(KnowledgeSourcePicker::ReviewFiles {
        review: reply.recv_blocking().unwrap().unwrap(),
        page: 0,
        size_limit: "1024".into(),
    });
}
fn install_updates(manager: &mut Manager) {
    let (reply, _cancel) = manager.local_state.stores[0]
        .review_source_updates(0, &manager.local.selected_sources)
        .unwrap();
    manager.local.source_updates = Some(reply.recv_blocking().unwrap().unwrap());
}

#[test]
fn source_children_wrap_and_reveal_compact_and_normal_controls_without_work() {
    let root = crate::snippets::tests::Profile::new();
    for compact in [true, false] {
        for editable in [true, false] {
            for kind in ["file", "folder", "sync", "remove", "files", "updates"] {
                let mut manager = fixture(&root.0, editable);
                let file = select_file(&mut manager);
                // Open as editable, then apply the manager's current read-only view guard.
                match kind {
                    "file" => {
                        manager.local.file_size = Some(super::super::FileSizeEdit {
                            path: file,
                            input: "50".into(),
                            edited: false,
                        })
                    }
                    "folder" => {
                        let folder = &manager.local_state.stores[0].folders[0];
                        manager.local.folder_advanced = Some(super::super::FolderAdvanced {
                            store: 0,
                            path: folder.root.clone(),
                            original: folder.options.clone(),
                            draft: super::super::knowledge_options::Draft::advanced(
                                &folder.options,
                            ),
                        });
                    }
                    "sync" => {
                        manager.local.source_sync_editor =
                            manager.local.source_sync_edit(&manager.local_state, 0)
                    }
                    "remove" => {
                        manager.local.source_removal = Some(super::super::SourceRemoval {
                            store: 0,
                            id: manager.local_state.stores[0].id().map(str::to_owned),
                            name: manager.local_state.stores[0].name.clone(),
                            sources: manager.local.selected_sources.clone(),
                        })
                    }
                    "files" => install_file_review(&mut manager),
                    "updates" => {
                        manager.local.selected_sources.clear();
                        install_updates(&mut manager);
                    }
                    _ => unreachable!(),
                }
                let (size, enabled) = match kind {
                    "file" => (
                        if compact {
                            Size::new(410.0, 200.0)
                        } else {
                            Size::new(526.0, 228.0)
                        },
                        3,
                    ),
                    "folder" => (
                        if compact {
                            Size::new(410.0, 200.0)
                        } else {
                            Size::new(526.0, 485.0)
                        },
                        8,
                    ),
                    "sync" => (Size::new(if compact { 405.0 } else { 526.0 }, 172.0), 3),
                    "remove" => (Size::new(if compact { 420.0 } else { 530.0 }, 196.0), 2),
                    "files" => (
                        if compact {
                            Size::new(630.0, 350.0)
                        } else {
                            Size::new(800.0, 550.0)
                        },
                        5,
                    ),
                    "updates" => (
                        if compact {
                            Size::new(630.0, 350.0)
                        } else {
                            Size::new(800.0, 550.0)
                        },
                        3,
                    ),
                    _ => unreachable!(),
                };
                let count = if editable {
                    enabled
                } else if kind == "folder" {
                    3 // The two read-only pattern editors remain inspectable.
                } else if matches!(kind, "files" | "updates") {
                    2
                } else {
                    1
                };
                assert!(
                    manager.knowledge_settings_title().is_some(),
                    "missing {kind} child (editable={editable}, compact={compact})"
                );
                cycle(&manager, size, count);
            }
        }
    }
}

#[test]
fn sync_menu_tab_discards_choice_and_explicit_ok_only_changes_parent_draft() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = fixture(&root.0, true);
    let file = select_file(&mut manager);
    let original = manager.local_state.clone();
    send(&mut manager, Message::OpenSourceSync(0));
    let mut ui = Ui::child(Size::new(405.0, 172.0));
    ui.tab(&manager, false);
    ui.press(&manager, Named::Space, false);
    ui.press(&manager, Named::End, false);
    ui.tab(&manager, false);
    assert_eq!(
        manager.local.source_sync_editor.as_ref().unwrap().mode,
        SyncMode::Manual
    );
    assert_eq!(manager.local_state, original);
    ui.tab(&manager, true);
    ui.press(&manager, Named::Space, false);
    ui.press(&manager, Named::End, false);
    let messages = ui.press(&manager, Named::Enter, false).0;
    assert!(matches!(
        messages.as_slice(),
        [M::Local(Message::SourceSyncMode(SyncMode::Automatic))]
    ));
    for message in messages {
        let _ = manager.update(message);
    }
    assert_eq!(manager.local_state, original);
    ui.tab(&manager, false);
    let message = activate(&mut ui, &manager, |m| {
        matches!(m, M::Local(Message::ApplySourceSync))
    });
    let _ = manager.update(message);
    assert!(manager.knowledge_settings_title().is_none());
    assert_eq!(
        manager.local_state.stores[0].file_sync(&file),
        SyncMode::Automatic
    );
    assert!(manager.dirty());
    assert!(!root.0.join("ai-manager.json").exists());
}

#[test]
fn file_limit_and_removal_require_explicit_actions_and_cancel_preserves_sources() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = fixture(&root.0, true);
    let file = select_file(&mut manager);
    let original = manager.local_state.clone();
    send(&mut manager, Message::ConfigureFileSize(0, file.clone()));
    send(&mut manager, Message::FileSize("1".into()));
    let mut ui = Ui::child(Size::new(410.0, 200.0));
    ui.tab(&manager, true);
    let message = activate(&mut ui, &manager, |m| {
        matches!(m, M::Local(Message::CancelFileSize))
    });
    let _ = manager.update(message);
    assert_eq!(manager.local_state, original);
    send(&mut manager, Message::ConfigureFileSize(0, file.clone()));
    send(&mut manager, Message::FileSize("1".into()));
    let mut ui = Ui::child(Size::new(410.0, 200.0));
    ui.tab(&manager, true);
    ui.tab(&manager, true);
    let message = activate(&mut ui, &manager, |m| {
        matches!(m, M::Local(Message::ApplyFileSize(_, _)))
    });
    let _ = manager.update(message);
    assert_eq!(
        manager.local_state.stores[0].file_size_limit(&file),
        Some(1024 * 1024)
    );
    let before_removal = manager.local_state.clone();
    send(&mut manager, Message::ReviewSourceRemoval(0));
    let mut ui = Ui::child(Size::new(420.0, 196.0));
    ui.tab(&manager, true);
    let message = activate(&mut ui, &manager, |m| {
        matches!(m, M::Local(Message::CancelSourceRemoval))
    });
    let _ = manager.update(message);
    assert_eq!(manager.local_state, before_removal);
    send(&mut manager, Message::ReviewSourceRemoval(0));
    let mut ui = Ui::child(Size::new(420.0, 196.0));
    ui.tab(&manager, false);
    let message = activate(&mut ui, &manager, |m| {
        matches!(m, M::Local(Message::RemoveSelectedSources))
    });
    let _ = manager.update(message);
    assert!(!manager.local_state.stores[0].sources.contains(&file));
    assert!(file.is_file());
    assert!(!root.0.join("ai-manager.json").exists());
}

#[test]
fn folder_space_toggles_only_the_child_draft_and_cancel_discards_it() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = fixture(&root.0, true);
    let original = manager.local_state.clone();
    send(&mut manager, Message::ConfigureFolder(0));
    let mut ui = Ui::child(Size::new(410.0, 200.0));
    ui.tab(&manager, false);
    assert!(ui.press(&manager, Named::Enter, false).0.is_empty());
    let message = activate(&mut ui, &manager, |m| {
        matches!(m, M::Local(Message::EditFolderAdvanced(_)))
    });
    let _ = manager.update(message);
    assert_eq!(manager.local_state, original);
    assert_ne!(
        manager
            .local
            .folder_advanced
            .as_ref()
            .unwrap()
            .draft
            .options()
            .unwrap(),
        original.stores[0].folders[0].options
    );
    ui.tab(&manager, true);
    let message = activate(&mut ui, &manager, |m| {
        matches!(m, M::Local(Message::CancelFolderAdvanced))
    });
    let _ = manager.update(message);
    assert_eq!(manager.local_state, original);
    assert!(!manager.dirty());
}

#[test]
fn file_review_pages_and_changed_limit_do_not_approve_files_implicitly() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = fixture(&root.0, true);
    install_file_review(&mut manager);
    let original = manager.local_state.clone();
    let mut approval_ui = Ui::child(Size::new(630.0, 350.0));
    approval_ui.tab(&manager, true); // Cancel.
    approval_ui.tab(&manager, true); // Add ready files.
    let message = activate(&mut approval_ui, &manager, |m| {
        matches!(m, M::Local(Message::ApproveBrowsedKnowledgeFiles))
    });
    assert!(matches!(
        message,
        M::Local(Message::ApproveBrowsedKnowledgeFiles)
    ));
    assert_eq!(manager.local_state, original);
    assert!(!manager.local.busy());
    let mut ui = Ui::child(Size::new(630.0, 350.0));
    ui.tab(&manager, false);
    let message = activate(&mut ui, &manager, |m| {
        matches!(m, M::Local(Message::FileReviewPage(1)))
    });
    let _ = manager.update(message);
    assert_eq!(manager.local_state, original);
    cycle(&manager, Size::new(630.0, 350.0), 5);
    send(&mut manager, Message::FileReviewLimit("2048".into()));
    let mut ui = Ui::child(Size::new(630.0, 350.0));
    ui.apply(
        &manager,
        operation::focus(iced::widget::Id::from("ai-manager-file-review-limit")),
    );
    ui.tab(&manager, false);
    let message = activate(&mut ui, &manager, |m| {
        matches!(m, M::Local(Message::ReviewWithFileLimit))
    });
    // Inspect the distinct rescan action without dispatching it here.
    assert!(matches!(message, M::Local(Message::ReviewWithFileLimit)));
    assert_eq!(manager.local_state, original);
    assert!(!manager.local.busy());
    ui.tab(&manager, true);
    ui.tab(&manager, true); // Previous page.
    ui.tab(&manager, true); // Cancel wraps from Previous.
    let message = activate(&mut ui, &manager, |m| {
        matches!(m, M::Local(Message::CloseKnowledgeSourcePicker))
    });
    let _ = manager.update(message);
    assert!(manager.knowledge_settings_title().is_none());
}

#[test]
fn update_review_pages_cancel_and_approval_do_not_grant_embedding_consent() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = fixture(&root.0, true);
    install_updates(&mut manager);
    let original = manager.local_state.clone();
    let mut ui = Ui::child(Size::new(630.0, 350.0));
    ui.tab(&manager, false);
    let message = activate(&mut ui, &manager, |m| {
        matches!(m, M::Local(Message::FolderReviewPage(1)))
    });
    let _ = manager.update(message);
    assert_eq!(manager.local_state, original);
    cycle(&manager, Size::new(630.0, 350.0), 3);
    ui.tab(&manager, true);
    let message = activate(&mut ui, &manager, |m| {
        matches!(m, M::Local(Message::CancelSourceUpdates))
    });
    let _ = manager.update(message);
    assert!(manager.local.source_updates.is_none());
    assert_eq!(manager.local_state, original);
    install_updates(&mut manager);
    let mut ui = Ui::child(Size::new(630.0, 350.0));
    ui.tab(&manager, true);
    ui.tab(&manager, true);
    let message = activate(&mut ui, &manager, |m| {
        matches!(m, M::Local(Message::ApproveSourceUpdates))
    });
    let _ = manager.update(message);
    assert!(manager.local.approved_update.is_some());
    assert!(!manager.local.consent && !manager.local.busy());
    assert!(!root.0.join("ai-manager.json").exists());
}
