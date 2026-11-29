use super::navigation_tests::Ui;
use super::*;
use crate::ai_manager::search::{ManagedSetting, MlxSetting, Setting};
use crate::ai_manager::{Configuration, Dialog as Manager, Message as M, Page as ManagerPage};
use iced::keyboard::key::Named;
use iced::{Size, widget::operation};

fn manager(root: &Path, kind: &str) -> Manager {
    let mut manager = Manager::new(
        Arc::new(Configuration::default()),
        root.into(),
        Vec::new(),
        true,
        None,
    );
    manager.page = ManagerPage::LocalModels;
    if kind == "mlx" {
        mlx::install_child_navigation_fixture(&mut manager);
    } else {
        managed::install_child_navigation_fixture(&mut manager, kind);
    }
    manager
}
fn focus(ui: &mut Ui, manager: &Manager, setting: Setting) {
    ui.apply(
        manager,
        operation::focus(manager.revealed.control_id(setting)),
    );
    ui.focused(manager);
}
fn cycle(ui: &mut Ui, manager: &Manager, count: usize) {
    assert!(
        manager.focus_next(false).is_none(),
        "parent traversal must be blocked"
    );
    assert_eq!(ui.probe(manager).len(), count);
    ui.tab(manager, false);
    for backwards in [false, true] {
        assert_eq!(ui.cycle(manager, backwards).len(), count);
    }
}

#[test]
fn gguf_and_mlx_configuration_cycles_wrap_and_reveal_every_enabled_field() {
    let root = crate::snippets::tests::Profile::new();
    for (kind, sizes, count) in [
        (
            "gguf",
            [Size::new(460.0, 314.0), Size::new(700.0, 480.0)],
            10,
        ),
        ("mlx", [Size::new(446.0, 212.0), Size::new(622.0, 248.0)], 5),
    ] {
        if kind == "mlx" && !crate::local_ai::mlx_runtime::supported() {
            continue;
        }
        for size in sizes {
            let manager = manager(&root.0, kind);
            let mut ui = Ui::child(size);
            cycle(&mut ui, &manager, count);
            assert!(!manager.local.busy() && !manager.dirty());
        }
    }
}

#[test]
fn gguf_backend_and_purpose_menus_cancel_on_tab_without_changing_the_draft() {
    let root = crate::snippets::tests::Profile::new();
    let manager = manager(&root.0, "gguf");
    let mut ui = Ui::child(Size::new(460.0, 314.0));
    for (setting, next) in [
        (ManagedSetting::Backend, ManagedSetting::Purpose),
        (ManagedSetting::Purpose, ManagedSetting::Context),
    ] {
        // Focus through traversal so the compact frame is scrolled first.
        ui.tab(&manager, false);
        for _ in 0..10 {
            if ui.focused(&manager).1
                == Some(manager.revealed.control_id(Setting::Managed(setting)))
            {
                break;
            }
            ui.tab(&manager, false);
        }
        assert!(ui.press(&manager, Named::Space, false).0.is_empty());
        assert!(ui.press(&manager, Named::End, false).0.is_empty());
        ui.tab(&manager, false);
        if next == ManagedSetting::Purpose {
            assert_eq!(
                ui.focused(&manager).1,
                Some(manager.revealed.control_id(Setting::Managed(next)))
            );
        }
        let messages = ui.press(&manager, Named::Enter, false).0;
        assert!(messages.is_empty(), "Tab must dismiss the pending choice");
    }
    assert!(!manager.local.busy() && !manager.dirty());
}

#[test]
fn never_unload_toggles_with_space_and_tab_skips_the_disabled_timeout() {
    let root = crate::snippets::tests::Profile::new();
    for kind in ["gguf", "mlx"] {
        if kind == "mlx" && !crate::local_ai::mlx_runtime::supported() {
            continue;
        }
        let mut manager = manager(&root.0, kind);
        let mut ui = Ui::child(Size::new(700.0, 480.0));
        let setting = if kind == "gguf" {
            Setting::Managed(ManagedSetting::NeverUnload)
        } else {
            Setting::Mlx(MlxSetting::NeverUnload)
        };
        focus(&mut ui, &manager, setting);
        let (messages, status) = ui.press(&manager, Named::Space, false);
        assert_eq!(status, [iced::event::Status::Captured]);
        assert!(matches!(
            messages.as_slice(),
            [M::Local(Message::Managed(managed::Message::NeverUnload(
                true
            )))] | [M::Local(Message::Mlx(mlx::Action::NeverUnload(true)))]
        ));
        let task = manager.update(messages.into_iter().next().unwrap());
        ui.apply(&manager, task);
        assert_eq!(ui.probe(&manager).len(), if kind == "gguf" { 9 } else { 4 });
        ui.tab(&manager, true);
        // The skipped timeout is anonymous; reverse traversal reaches GPU or Name.
        assert_eq!(ui.focused(&manager).0, if kind == "gguf" { 5 } else { 0 });
        assert!(!manager.local.busy() && !manager.dirty());
    }
}

#[test]
fn configuration_save_and_cancel_have_explicit_nonrepeating_keyboard_actions() {
    let root = crate::snippets::tests::Profile::new();
    for kind in ["gguf", "mlx"] {
        if kind == "mlx" && !crate::local_ai::mlx_runtime::supported() {
            continue;
        }
        let mut manager = manager(&root.0, kind);
        let mut ui = Ui::child(Size::new(700.0, 480.0));
        ui.tab(&manager, true); // Vacant reverse traversal starts at Cancel.
        for key in [Named::Space, Named::Enter] {
            let messages = ui.press(&manager, key, false).0;
            assert!(matches!(
                messages.as_slice(),
                [M::Local(Message::Managed(managed::Message::CancelAction))]
                    | [M::Local(Message::Mlx(mlx::Action::CancelConfiguration))]
            ));
            assert!(ui.press_event(&manager, key, false, true).0.is_empty());
        }
        ui.tab(&manager, true); // Save.
        for key in [Named::Space, Named::Enter] {
            let messages = ui.press(&manager, key, false).0;
            assert!(matches!(
                messages.as_slice(),
                [M::Local(Message::Managed(
                    managed::Message::SaveConfiguration
                ))] | [M::Local(Message::Mlx(mlx::Action::Configure))]
            ));
            assert!(ui.press_event(&manager, key, false, true).0.is_empty());
        }
        ui.tab(&manager, false);
        let message = ui
            .press(&manager, Named::Space, false)
            .0
            .into_iter()
            .next()
            .unwrap();
        let _ = manager.update(message);
        assert!(manager.model_configuration_kind().is_none());
        assert!(!manager.local.busy() && !manager.dirty());
    }
}

#[test]
fn stable_runtime_review_cycles_only_actions_allowed_by_policy_and_worker_state() {
    let root = crate::snippets::tests::Profile::new();
    for guard in ["ready", "downloads-denied", "busy", "readonly"] {
        let mut manager = Manager::new(
            Arc::new(Configuration::default()),
            root.0.clone(),
            Vec::new(),
            guard != "readonly",
            None,
        );
        manager.page = ManagerPage::LocalModels;
        manager.local.online.review = Some(online::Review::Stable {
            upgrade: false,
            required: None,
            start: Vec::new(),
            approved: false,
        });
        if guard == "downloads-denied" {
            manager.set_runtime_downloads_allowed(false);
        }
        if guard == "busy" {
            manager.local.request = Some(Request::Ai {
                _cancel: local_ai::Cancel::test_handle(),
            });
        }
        let count = match guard {
            "ready" => 3,
            "downloads-denied" => 2,
            _ => 1,
        };
        let mut ui = Ui::child(Size::new(420.0, 188.0));
        cycle(&mut ui, &manager, count);
        ui.tab(&manager, true);
        let messages = ui.press(&manager, Named::Space, false).0;
        assert!(matches!(
            messages.as_slice(),
            [M::Local(Message::CloseRuntimeReview)]
        ));
        assert!(
            ui.press_event(&manager, Named::Space, false, true)
                .0
                .is_empty()
        );
    }
}

#[test]
fn version_rows_scroll_and_wrap_without_selecting_or_downloading_on_focus() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = Manager::new(
        Arc::new(Configuration::default()),
        root.0.clone(),
        Vec::new(),
        true,
        None,
    );
    manager.page = ManagerPage::LocalModels;
    let catalog = runtime_package::online::Catalog::navigation_fixture(32);
    manager.local.online.selected = Some(catalog.choices()[0].clone());
    manager.local.online.catalog = Some(Arc::clone(&catalog));
    manager.local.online.review = Some(online::Review::Versions);
    for size in [Size::new(440.0, 228.0), Size::new(598.0, 378.0)] {
        let mut ui = Ui::child(size);
        cycle(&mut ui, &manager, 35); // 32 rows, follow stable, install, cancel.
        assert_eq!(
            manager.local.online.selected.as_ref(),
            Some(&catalog.choices()[0])
        );
        assert!(!manager.local.busy());
        let messages = ui.press(&manager, Named::Enter, false).0;
        assert!(
            matches!(messages.as_slice(),[M::Local(Message::ChooseRuntimeOnline(choice))] if choice==&catalog.choices()[0])
        );
    }
}

#[test]
fn import_backend_start_and_removal_reviews_keep_focus_and_confirmation_separate() {
    let root = crate::snippets::tests::Profile::new();
    for kind in ["import", "backend", "start", "remove"] {
        for size in [Size::new(430.0, 232.0), Size::new(650.0, 360.0)] {
            let manager = manager(&root.0, kind);
            let mut ui = Ui::child(size);
            cycle(&mut ui, &manager, if kind == "import" { 5 } else { 2 });
            ui.tab(&manager, true);
            let messages = ui.press(&manager, Named::Enter, false).0;
            assert!(matches!(
                messages.as_slice(),
                [M::Local(Message::Managed(managed::Message::CancelAction))]
            ));
            assert!(
                ui.press_event(&manager, Named::Enter, false, true)
                    .0
                    .is_empty()
            );
            assert!(!manager.local.busy() && !manager.dirty());
        }
    }
}

#[test]
fn search_into_a_compact_configuration_uses_the_child_scroll_viewport() {
    let root = crate::snippets::tests::Profile::new();
    for (kind, query, size) in [
        ("gguf", "GGUF GPU layers", Size::new(460.0, 314.0)),
        ("mlx", "MLX model idle minutes", Size::new(446.0, 212.0)),
    ] {
        if kind == "mlx" && !crate::local_ai::mlx_runtime::supported() {
            continue;
        }
        let mut manager = manager(&root.0, kind);
        manager.cancel_model_configuration();
        assert!(manager.model_configuration_kind().is_none());
        let _ = manager.update(M::Search(query.into()));
        let task = manager.update(M::SearchChoose);
        assert!(manager.model_configuration_kind().is_some());
        let mut ui = Ui::child(size);
        ui.apply(&manager, task);
        let target = if kind == "gguf" {
            Setting::Managed(ManagedSetting::GpuLayers)
        } else {
            Setting::Mlx(MlxSetting::Idle)
        };
        assert_eq!(
            ui.focused(&manager).1,
            Some(manager.revealed.control_id(target))
        );
        assert!(!manager.local.busy() && !manager.dirty());
    }
}

#[test]
fn child_focus_operations_leave_the_parent_and_other_dialogs_unchanged() {
    let root = crate::snippets::tests::Profile::new();
    let manager = manager(&root.0, "gguf");
    let mut parent = Ui::new(Size::new(800.0, 550.0));
    parent.apply(&manager, operation::focus(manager.search_id.clone()));
    let child_task = manager.focus_child_next(false).unwrap();
    parent.apply(&manager, child_task);
    assert_eq!(parent.focused(&manager).1, Some(manager.search_id.clone()));
    let other = Manager::new(
        Arc::new(Configuration::default()),
        root.0.clone(),
        Vec::new(),
        true,
        None,
    );
    let mut child = Ui::child(Size::new(460.0, 314.0));
    child.tab(&manager, false);
    let before = child.focused(&manager);
    child.apply(&manager, other.focus_next(false).unwrap());
    assert_eq!(child.focused(&manager), before);
}
