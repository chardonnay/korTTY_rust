use super::navigation_tests::Ui;
use super::*;
use crate::ai_manager::search::{Control, Setting};
use crate::ai_manager::{Configuration, Dialog as Manager, Message as M, Page as ManagerPage};
use iced::{Size, keyboard::key::Named, widget::operation};
use std::sync::atomic::Ordering;

fn fixture(root: &Path) -> Manager {
    let mut manager = Manager::new(
        Arc::new(Configuration::default()),
        root.into(),
        Vec::new(),
        true,
        None,
    );
    manager.page = ManagerPage::LocalModels;
    managed::install_child_navigation_fixture(&mut manager, "gguf");
    manager.local.managed.dismiss_action();
    manager.local.runtime_paths[2] = "/fixture/generic.zip".into();
    manager.local.backend_repair = Some(BackendRepair {
        model_id: "0123456789abcdef0123456789abcdef".into(),
        model_name: "Keyboard runtime repair".into(),
        required: PackageBackend::Cpu,
        paths: Default::default(),
        installed: false,
    });
    manager
}
fn ready(manager: &mut Manager) {
    manager.local.backend_repair.as_mut().unwrap().paths = [
        "/fixture/runtime-index-v1.json".into(),
        "/fixture/runtime-index-v1.sig".into(),
        "/fixture/runtime.zip".into(),
    ];
}
fn settle(manager: &mut Manager, ui: &mut Ui, task: Task<M>) {
    let mut tasks = vec![task];
    for _ in 0..8 {
        let Some(task) = tasks.pop() else {
            return;
        };
        for message in ui.collect(manager, task) {
            assert!(matches!(
                message,
                M::Local(Message::ManagedBackendLoaded(..) | Message::PolicyEmbeddingsLoaded(..))
            ));
            tasks.push(manager.update(message));
        }
    }
    assert!(tasks.is_empty());
}
fn send(manager: &mut Manager, ui: &mut Ui, message: Message) {
    let task = manager.update(M::Local(message));
    settle(manager, ui, task);
}
fn cycle(ui: &mut Ui, manager: &Manager, count: usize) {
    assert_eq!(ui.probe(manager).len(), count);
    ui.tab(manager, false);
    for backwards in [false, true] {
        assert_eq!(ui.cycle(manager, backwards).len(), count);
    }
    assert!(!manager.dirty());
}
fn pending(manager: &mut Manager, ui: &mut Ui) -> (u64, Arc<AtomicBool>) {
    ui.reveal(manager, Setting::Control(Control::CheckRuntimeOnline));
    manager.local.generation = manager.local.generation.wrapping_add(1);
    let generation = manager.local.generation;
    let (cancel, requested) = runtime_package::Cancel::test_token();
    manager.local.request = Some(Request::Runtime {
        cancel,
        requires_ai: true,
    });
    manager.local.status = Some("Checking the signed runtime channel…".into());
    manager
        .repair_focus
        .arm(generation, manager.repair_focus_target());
    assert!(ui.probe(manager).iter().all(|item| !item.focused));
    (generation, requested)
}

#[test]
fn repair_states_cycle_every_enabled_control_and_reveal_fields_at_native_sizes() {
    let root = crate::snippets::tests::Profile::new();
    for size in [Size::new(760.0, 480.0), Size::new(1120.0, 800.0)] {
        for (mode, count) in [
            ("empty", 7),
            ("paths", 8),
            ("catalog", 8),
            ("selected", 9),
            ("discard", 10),
            ("installed", 2),
            ("readonly", 2),
            ("offline", 6),
        ] {
            let mut manager = fixture(&root.0);
            if mode == "paths" {
                ready(&mut manager);
            }
            if matches!(mode, "catalog" | "selected" | "discard") {
                let catalog = runtime_package::online::Catalog::navigation_fixture(32);
                if mode != "catalog" {
                    manager.local.online.selected = Some(catalog.choices()[0].clone());
                }
                manager.local.online.catalog = Some(catalog);
            }
            if mode == "discard" {
                manager.local.online.discard_confirmed = true;
            }
            if mode == "installed" {
                manager.local.backend_repair.as_mut().unwrap().installed = true;
            }
            if mode == "readonly" {
                manager.editable = false;
            }
            if mode == "offline" {
                manager.local.runtime_downloads_allowed = false;
            }
            cycle(&mut Ui::new(size), &manager, count);
            assert!(!manager.local.busy());
        }
    }
}

#[test]
fn repair_search_and_install_focus_preserve_separate_paths_without_starting_work() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = fixture(&root.0);
    ready(&mut manager);
    let expected = manager.local.runtime_import();
    let mut ui = Ui::new(Size::new(760.0, 480.0));
    for control in [
        Control::SignedIndex,
        Control::IndexSignature,
        Control::RuntimePackage,
        Control::InstallRuntime,
        Control::CloseRuntimeRepair,
    ] {
        ui.reveal(&mut manager, Setting::Control(control));
        assert_eq!(
            ui.focused(&manager).1,
            Some(manager.revealed.control_id(Setting::Control(control)))
        );
        assert!(manager.local.request.is_none());
    }
    ui.reveal(&mut manager, Setting::Control(Control::InstallRuntime));
    assert!(
        ui.press_event(&manager, Named::Enter, false, true)
            .0
            .is_empty()
    );
    assert!(matches!(
        ui.press(&manager, Named::Enter, false).0.as_slice(),
        [M::Local(Message::ImportRuntime)]
    ));
    assert!(manager.local.request.is_none());
    assert_eq!(manager.local.runtime_import().archive, expected.archive);
    assert_eq!(
        manager.local.runtime_import().expected_backend,
        Some(PackageBackend::Cpu)
    );
    send(&mut manager, &mut ui, Message::CloseBackendRepair);
    assert_eq!(
        manager.local.runtime_import().archive,
        PathBuf::from("/fixture/generic.zip")
    );
    assert!(manager.local.managed.has_selection());
}

#[test]
fn package_picker_selection_download_and_discard_are_separate_explicit_actions() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = fixture(&root.0);
    let catalog = runtime_package::online::Catalog::navigation_fixture(32);
    manager.local.online.catalog = Some(Arc::clone(&catalog));
    let mut ui = Ui::new(Size::new(760.0, 480.0));
    ui.reveal(&mut manager, Setting::Control(Control::RuntimeOnlineChoice));
    ui.press(&manager, Named::Space, false);
    ui.press(&manager, Named::End, false);
    ui.tab(&manager, false);
    assert!(manager.local.online.selected.is_none());
    ui.reveal(&mut manager, Setting::Control(Control::RuntimeOnlineChoice));
    ui.press(&manager, Named::Space, false);
    ui.press(&manager, Named::End, false);
    let messages = ui.press(&manager, Named::Enter, false).0;
    assert!(
        matches!(messages.as_slice(),[M::Local(Message::ChooseRuntimeOnline(choice))] if choice==catalog.choices().last().unwrap())
    );
    for message in messages {
        let task = manager.update(message);
        settle(&mut manager, &mut ui, task);
    }
    assert!(manager.local.request.is_none());
    ui.reveal(
        &mut manager,
        Setting::Control(Control::DownloadRuntimeOnline),
    );
    assert!(
        ui.press_event(&manager, Named::Space, false, true)
            .0
            .is_empty()
    );
    assert!(matches!(
        ui.press(&manager, Named::Space, false).0.as_slice(),
        [M::Local(Message::InstallRuntimeOnline)]
    ));
    assert!(manager.local.request.is_none());
    ui.reveal(
        &mut manager,
        Setting::Control(Control::DiscardRuntimeDownload),
    );
    let messages = ui.press(&manager, Named::Space, false).0;
    assert!(matches!(
        messages.as_slice(),
        [M::Local(Message::ReviewRuntimeDownloadDiscard(true))]
    ));
    for message in messages {
        let task = manager.update(message);
        settle(&mut manager, &mut ui, task);
    }
    assert!(manager.local.online.discard_confirmed);
    ui.reveal(&mut manager, Setting::Control(Control::KeepRuntimeDownload));
    let messages = ui.press(&manager, Named::Space, false).0;
    assert!(matches!(
        messages.as_slice(),
        [M::Local(Message::ReviewRuntimeDownloadDiscard(false))]
    ));
    for message in messages {
        let task = manager.update(message);
        settle(&mut manager, &mut ui, task);
    }
    assert!(!manager.local.online.discard_confirmed && manager.local.request.is_none());
    manager.local.backend_repair.as_mut().unwrap().required = PackageBackend::Metal;
    assert!(
        !manager
            .local
            .can_reveal_runtime_control(Control::RuntimeOnlineChoice, true, true)
    );
    assert!(
        !manager
            .local
            .can_reveal_runtime_control(Control::DownloadRuntimeOnline, true, true)
    );
}

#[test]
fn cancellation_remains_available_read_only_and_waits_for_the_runtime_worker() {
    let root = crate::snippets::tests::Profile::new();
    for control in [Control::CloseRuntimeRepair, Control::CancelRuntimeRequest] {
        let mut manager = fixture(&root.0);
        let mut ui = Ui::new(Size::new(760.0, 480.0));
        let (generation, requested) = pending(&mut manager, &mut ui);
        manager.editable = false;
        cycle(&mut ui, &manager, 3);
        ui.reveal(&mut manager, Setting::Control(control));
        let messages = ui.press(&manager, Named::Space, false).0;
        assert!(matches!(
            messages.as_slice(),
            [M::Local(Message::CloseBackendRepair | Message::Cancel)]
        ));
        for message in messages {
            let task = manager.update(message);
            settle(&mut manager, &mut ui, task);
        }
        assert!(requested.load(Ordering::Acquire));
        assert!(manager.local.busy() && manager.local.backend_repair_open());
        assert_eq!(manager.local.active_request_generation(), Some(generation));
        send(
            &mut manager,
            &mut ui,
            Message::Finished(generation, Err("Fixture runtime cancelled".into())),
        );
        assert!(!manager.local.busy() && manager.local.backend_repair_open());
        ui.reveal(&mut manager, Setting::Control(Control::CloseRuntimeRepair));
        send(&mut manager, &mut ui, Message::CloseBackendRepair);
        assert!(!manager.local.backend_repair_open());
        assert!(manager.local.managed.has_selection());
    }
}

#[test]
fn matching_activation_receipt_requires_a_separate_return_to_the_model() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = fixture(&root.0);
    ready(&mut manager);
    manager.local.backend_repair.as_mut().unwrap().required = PackageBackend::Metal;
    let mut ui = Ui::new(Size::new(760.0, 480.0));
    send(
        &mut manager,
        &mut ui,
        Message::Finished(
            0,
            Ok(Output::RuntimeActivated(
                "fixture-cpu".into(),
                runtime_package::PackageInventory::fixture("fixture-cpu", PackageBackend::Cpu),
                false,
            )),
        ),
    );
    assert!(!manager.local.backend_repair.as_ref().unwrap().installed);
    send(
        &mut manager,
        &mut ui,
        Message::Finished(
            0,
            Ok(Output::RuntimeActivated(
                "fixture-metal".into(),
                runtime_package::PackageInventory::fixture(
                    "different-metal-package",
                    PackageBackend::Metal,
                ),
                false,
            )),
        ),
    );
    assert!(!manager.local.backend_repair.as_ref().unwrap().installed);
    send(
        &mut manager,
        &mut ui,
        Message::Finished(
            0,
            Ok(Output::RuntimeActivated(
                "fixture-metal".into(),
                runtime_package::PackageInventory::fixture("fixture-metal", PackageBackend::Metal),
                false,
            )),
        ),
    );
    assert!(manager.local.backend_repair.as_ref().unwrap().installed);
    cycle(&mut ui, &manager, 2);
    ui.reveal(&mut manager, Setting::Control(Control::CloseRuntimeRepair));
    assert!(manager.local.backend_repair_open() && !manager.local.busy());
    let messages = ui.press(&manager, Named::Enter, false).0;
    assert!(matches!(
        messages.as_slice(),
        [M::Local(Message::CloseBackendRepair)]
    ));
    for message in messages {
        let task = manager.update(message);
        settle(&mut manager, &mut ui, task);
    }
    assert!(!manager.local.backend_repair_open());
    assert!(manager.local.managed.has_selection() && !manager.local.busy());
}

#[test]
fn matching_channel_completion_restores_only_its_valid_vacant_focus() {
    let root = crate::snippets::tests::Profile::new();
    for size in [Size::new(760.0, 480.0), Size::new(1120.0, 800.0)] {
        for failed in [false, true] {
            let mut manager = fixture(&root.0);
            let mut ui = Ui::new(size);
            let (generation, _) = pending(&mut manager, &mut ui);
            let result = if failed {
                Err("Fixture channel unavailable".into())
            } else {
                Ok(Output::RuntimeCatalog(
                    runtime_package::online::Catalog::navigation_fixture(3),
                ))
            };
            send(&mut manager, &mut ui, Message::Finished(generation, result));
            assert_eq!(ui.focused(&manager).1, Some(manager.repair_focus_target()));
            assert!(!manager.local.busy());
            ui.tab(&manager, false);
            ui.focused(&manager);
        }
    }
}

#[test]
fn newer_keyboard_pointer_search_and_cancel_intents_reject_queued_repair_focus() {
    let root = crate::snippets::tests::Profile::new();
    for mode in ["tab-before", "tab-after", "pointer", "search", "cancel"] {
        let mut manager = fixture(&root.0);
        let mut ui = Ui::new(Size::new(760.0, 480.0));
        let (generation, _) = pending(&mut manager, &mut ui);
        if mode == "tab-before" {
            ui.tab(&manager, false);
        }
        let task = manager.update(M::Local(Message::Finished(
            generation,
            Ok(Output::RuntimeCatalog(
                runtime_package::online::Catalog::navigation_fixture(3),
            )),
        )));
        if mode == "tab-after" {
            ui.tab(&manager, false);
        }
        if mode == "pointer" {
            ui.apply(&manager, operation::focus(manager.search_id.clone()));
        }
        if mode == "search" {
            let _ = manager.update(M::Search("signed index".into()));
        }
        if mode == "cancel" {
            let _ = manager.update(M::Local(Message::CloseBackendRepair));
        }
        settle(&mut manager, &mut ui, task);
        if matches!(mode, "tab-before" | "tab-after" | "pointer") {
            assert_eq!(ui.focused(&manager).1, Some(manager.search_id.clone()));
        } else {
            assert!(
                !ui.probe(&manager)
                    .iter()
                    .any(|item| item.focused && item.id == Some(manager.repair_focus_target()))
            );
        }
    }
}
