use super::navigation_tests::Ui;
use super::*;
use crate::ai_manager::search::{ManagedSetting, MlxSetting};
use crate::ai_manager::{Configuration, Dialog as Manager, Message as M, Page as ManagerPage};
use crate::private_files::Directory;
use iced::futures::executor::block_on;
use iced::keyboard::key::Named;
use iced::{Size, widget::operation};

const TABLE: Setting = Setting::Managed(ManagedSetting::Select);
const MLX: Setting = Setting::Mlx(MlxSetting::Select);

fn inventory_entry(root: &Path, mlx: bool, index: usize) -> PathBuf {
    let id = format!("{:032x}", index + if mlx { 100 } else { 1 });
    let kind = if mlx { "mlx-models" } else { "llama-models" };
    let directory = Directory::open(root, true)
        .unwrap()
        .private_child(kind, true)
        .unwrap()
        .private_child(&id, true)
        .unwrap();
    let (file, model) = if mlx {
        (
            "model.json",
            serde_json::json!({"id":id,"name":format!("MLX count fixture {index}"),"bytes":64,"idle_minutes":10,"assets":{"model.safetensors":64}}),
        )
    } else {
        (
            "model-v1.json",
            serde_json::json!({"id":id,"name":format!("GGUF count fixture {index}"),"bytes":32,"context_tokens":4096}),
        )
    };
    directory
        .replace_file(file, &serde_json::to_vec(&model).unwrap())
        .unwrap();
    root.join(kind).join(id).join(file)
}

fn inventory_work(manager: &mut Manager, ui: &mut Ui, action: managed::Message) {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let task = manager.update(M::Local(Message::Managed(action.clone())));
        let completions = ui.collect(manager, task);
        if manager.local.busy() {
            assert_eq!(
                completions
                    .iter()
                    .filter(|message| matches!(message, M::Local(Message::Finished(..))))
                    .count(),
                1
            );
            for message in completions {
                assert!(matches!(
                    message,
                    M::Local(Message::Finished(..) | Message::PolicyEmbeddingsLoaded(..))
                ));
                finish(manager, ui, message);
            }
            assert!(!manager.local.busy());
            return;
        }
        for message in completions {
            assert!(matches!(
                message,
                M::Local(Message::PolicyEmbeddingsLoaded(..))
            ));
            finish(manager, ui, message);
        }
        assert!(Instant::now() < deadline, "inventory worker unavailable");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn combined_inventory_refresh_counts_every_visible_registration() {
    for (gguf, mlx) in [(0, 1), (0, 0), (1, 0), (1, 1), (2, 3)] {
        if mlx > 0 && !local_ai::mlx_runtime::supported() {
            continue;
        }
        let root = crate::snippets::tests::Profile::new();
        for index in 0..gguf {
            inventory_entry(&root.0, false, index);
        }
        for index in 0..mlx {
            inventory_entry(&root.0, true, index);
        }
        let mut manager = manager(&root.0);
        manager.page = ManagerPage::LocalModels;
        let mut ui = Ui::new(Size::new(760.0, 480.0));
        inventory_work(&mut manager, &mut ui, managed::Message::Refresh);
        let count = gguf + mlx;
        let expected = if count == 1 {
            "1 managed model".to_owned()
        } else {
            format!("{count} managed models")
        };
        assert_eq!(manager.local.status.as_deref(), Some(expected.as_str()));
        no_selection(&manager);
        inventory_entry(&root.0, false, gguf);
        inventory_work(&mut manager, &mut ui, managed::Message::Refresh);
        let expected = if count == 0 {
            "1 managed model".to_owned()
        } else {
            format!("{} managed models", count + 1)
        };
        assert_eq!(manager.local.status.as_deref(), Some(expected.as_str()));
        std::fs::remove_dir_all(root.0.join("llama-models")).unwrap();
        inventory_work(&mut manager, &mut ui, managed::Message::Refresh);
        let expected = if mlx == 1 {
            "1 managed model".to_owned()
        } else {
            format!("{mlx} managed models")
        };
        assert_eq!(manager.local.status.as_deref(), Some(expected.as_str()));
        assert!(!manager.local.busy() && !manager.dirty());
    }
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn combined_inventory_refresh_preserves_cached_rows_warnings_and_action_notices() {
    let root = crate::snippets::tests::Profile::new();
    inventory_entry(&root.0, false, 0);
    let manifest = inventory_entry(&root.0, true, 0);
    let mut manager = manager(&root.0);
    manager.page = ManagerPage::LocalModels;
    let mut ui = Ui::new(Size::new(1120.0, 800.0));
    inventory_work(&mut manager, &mut ui, managed::Message::Refresh);
    assert_eq!(manager.local.status.as_deref(), Some("2 managed models"));
    std::fs::write(&manifest, b"{ invalid MLX manifest").unwrap();
    Directory::open(&root.0, false)
        .unwrap()
        .replace_file("managed-model-default.json", b"{ invalid default")
        .unwrap();
    inventory_entry(&root.0, false, 1);
    inventory_work(&mut manager, &mut ui, managed::Message::Refresh);
    let status = manager.local.status.as_deref().unwrap();
    assert!(status.starts_with("3 managed models. "), "{status}");
    assert!(
        status.contains("Could not read the default model"),
        "{status}"
    );
    assert!(
        status.contains("Could not read the MLX inventory"),
        "{status}"
    );
    assert_eq!(manager.local.mlx.inventory().count(), 1);
    std::fs::remove_file(root.0.join("managed-model-default.json")).unwrap();
    inventory_entry(&root.0, true, 0);
    inventory_entry(&root.0, true, 1);
    inventory_work(&mut manager, &mut ui, managed::Message::Refresh);
    assert_eq!(manager.local.status.as_deref(), Some("4 managed models"));
    let _ = manager.update(M::Local(Message::Managed(
        managed::Message::SelectInstalled(
            managed::inventory::ModelId::Gguf(format!("{:032x}", 1)),
            None,
        ),
    )));
    let _ = manager.update(M::Local(Message::RevealManagedSetting(
        ManagedSetting::Name,
    )));
    let _ = manager.update(M::Local(Message::Managed(managed::Message::Name(
        "Renamed count fixture".into(),
    ))));
    inventory_work(&mut manager, &mut ui, managed::Message::SaveConfiguration);
    assert_eq!(
        manager.local.status.as_deref(),
        Some("Saved settings for Renamed count fixture.")
    );
    assert_eq!(manager.local.mlx.inventory().count(), 2);
    assert!(!manager.dirty());
}
fn manager(root: &Path) -> Manager {
    Manager::new(
        Arc::new(Configuration::default()),
        root.into(),
        Vec::new(),
        true,
        None,
    )
}
fn populate(root: &Path) {
    let directory = Directory::open(root, true).unwrap();
    let gguf = directory
        .private_child("llama-models", true)
        .unwrap()
        .private_child("00000000000000000000000000000001", true)
        .unwrap();
    gguf.replace_file("model-v1.json", br#"{"id":"00000000000000000000000000000001","name":"GGUF focus fixture","bytes":32,"context_tokens":4096}"#).unwrap();
    let mlx = directory
        .private_child("mlx-models", true)
        .unwrap()
        .private_child("00000000000000000000000000000002", true)
        .unwrap();
    mlx.replace_file("model.json", br#"{"id":"00000000000000000000000000000002","name":"MLX focus fixture","bytes":64,"idle_minutes":10,"assets":{"model.safetensors":64}}"#).unwrap();
}
fn begin(manager: &mut Manager, ui: &mut Ui, setting: Setting) -> M {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let task = manager.update(M::Search(setting.title().into()));
        ui.apply(manager, task);
        ui.apply(manager, operation::focus(manager.search_id.clone()));
        let task = manager.update(M::SearchChoose);
        let outputs = ui.collect(manager, task);
        if manager.local.busy() {
            assert_eq!(outputs.len(), 1);
            assert_eq!(
                manager.local.inventory_request_generation(),
                manager.local.active_request_generation()
            );
            assert_eq!(ui.focused(manager).1, Some(manager.search_id.clone()));
            return outputs.into_iter().next().unwrap();
        }
        assert!(outputs.is_empty());
        assert!(
            Instant::now() < deadline,
            "managed worker did not become available"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}
fn generation(message: &M) -> u64 {
    match message {
        M::Local(Message::Finished(generation, _)) => *generation,
        _ => panic!("expected inventory completion"),
    }
}
fn target_focused(ui: &mut Ui, manager: &Manager, setting: Setting) -> bool {
    ui.probe(manager)
        .iter()
        .any(|f| f.id.as_ref() == Some(&manager.revealed.control_id(setting)) && f.focused)
}
fn finish(manager: &mut Manager, ui: &mut Ui, message: M) {
    let mut pending = std::collections::VecDeque::from([manager.update(message)]);
    let mut delivered = 0;
    while let Some(task) = pending.pop_front() {
        for message in ui.collect(manager, task) {
            assert!(
                matches!(
                    message,
                    M::Local(
                        Message::ManagedBackendLoaded(..) | Message::PolicyEmbeddingsLoaded(..)
                    )
                ),
                "completion may only refresh passive metadata: {message:?}"
            );
            delivered += 1;
            assert!(delivered <= 8);
            pending.push_back(manager.update(message));
        }
    }
}
fn no_selection(manager: &Manager) {
    assert!(!manager.local.managed.has_selection());
    assert!(!manager.local.mlx.has_inventory_selection());
    assert!(!manager.local.busy() && !manager.dirty());
}

fn scroll_offset(ui: &mut Ui, manager: &Manager) -> iced::Vector {
    use iced::advanced::widget::{Operation, operation::Scrollable};
    struct Capture {
        viewport: iced::widget::Id,
        value: Arc<std::sync::Mutex<Option<iced::Vector>>>,
    }
    impl Operation for Capture {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }
        fn scrollable(
            &mut self,
            id: Option<&iced::widget::Id>,
            _: iced::Rectangle,
            _: iced::Rectangle,
            translation: iced::Vector,
            _: &mut dyn Scrollable,
        ) {
            if id == Some(&self.viewport) {
                *self.value.lock().unwrap() = Some(translation);
            }
        }
    }
    let value = Arc::new(std::sync::Mutex::new(None));
    ui.apply(
        manager,
        iced_runtime::task::effect(iced_runtime::Action::widget(Capture {
            viewport: manager.revealed.viewport.clone(),
            value: Arc::clone(&value),
        })),
    );
    value
        .lock()
        .unwrap()
        .expect("the page viewport must be present")
}

#[test]
fn initial_real_gguf_and_mlx_inventory_search_transfers_focus_and_reveals_without_selection() {
    let root = crate::snippets::tests::Profile::new();
    populate(&root.0);
    for setting in [TABLE, MLX] {
        if setting == MLX && !local_ai::mlx_runtime::supported() {
            continue;
        }
        for size in [Size::new(800.0, 550.0), Size::new(1120.0, 800.0)] {
            let mut manager = manager(&root.0);
            let mut ui = Ui::new(size);
            let completion = begin(&mut manager, &mut ui, setting);
            finish(&mut manager, &mut ui, completion);
            assert_eq!(
                ui.focused(&manager).1,
                Some(manager.revealed.control_id(setting))
            );
            no_selection(&manager);
            let messages = ui.press(&manager, Named::Home, false).0;
            assert!(matches!(
                messages.as_slice(),
                [M::Local(Message::Managed(
                    managed::Message::SelectInstalled(_, Some(_))
                ))]
            ));
        }
    }
}

#[test]
fn empty_and_failed_inventories_do_not_select_or_retry() {
    let root = crate::snippets::tests::Profile::new();
    for failure in [false, true] {
        let mut manager = manager(&root.0);
        let mut ui = Ui::new(Size::new(800.0, 550.0));
        let mut completion = begin(&mut manager, &mut ui, TABLE);
        let generation = generation(&completion);
        if failure {
            completion = M::Local(Message::Finished(
                generation,
                Err("Fixture inventory failed".into()),
            ));
        }
        finish(&mut manager, &mut ui, completion);
        if failure {
            assert_eq!(ui.focused(&manager).1, Some(manager.search_id.clone()));
        } else {
            assert_eq!(
                ui.focused(&manager).1,
                Some(manager.revealed.control_id(TABLE))
            );
        }
        assert!(manager.inventory_focus.take(generation).is_none());
        no_selection(&manager);
    }
}

#[test]
fn later_tab_intent_rejects_a_queued_transfer_even_before_its_widget_operation_runs() {
    let root = crate::snippets::tests::Profile::new();
    populate(&root.0);
    for after_completion in [false, true] {
        let mut manager = manager(&root.0);
        let mut ui = Ui::new(Size::new(800.0, 550.0));
        let completion = begin(&mut manager, &mut ui, TABLE);
        let (transfer, tab) = if after_completion {
            let transfer = manager.update(completion);
            (transfer, manager.focus_next(false).unwrap())
        } else {
            let tab = manager.focus_next(false).unwrap();
            (manager.update(completion), tab)
        };
        ui.apply(&manager, transfer);
        assert_eq!(ui.focused(&manager).1, Some(manager.search_id.clone()));
        ui.apply(&manager, tab);
        assert!(!target_focused(&mut ui, &manager, TABLE));
    }
}

#[test]
fn pointer_like_focus_without_a_controller_message_is_preserved_and_does_not_scroll() {
    let root = crate::snippets::tests::Profile::new();
    populate(&root.0);
    let mut manager = manager(&root.0);
    let mut ui = Ui::new(Size::new(800.0, 550.0));
    let completion = begin(&mut manager, &mut ui, TABLE);
    ui.apply(&manager, operation::focus_next());
    let before = ui.focused(&manager);
    assert_ne!(before.1, Some(manager.search_id.clone()));
    ui.apply(
        &manager,
        operation::snap_to(
            manager.revealed.viewport.clone(),
            operation::RelativeOffset::START,
        ),
    );
    let offset = scroll_offset(&mut ui, &manager);
    finish(&mut manager, &mut ui, completion);
    assert_eq!(ui.focused(&manager), before);
    assert!(!target_focused(&mut ui, &manager, TABLE));
    assert_eq!(scroll_offset(&mut ui, &manager), offset);
}

#[test]
fn newer_search_find_page_cancel_modal_and_endpoint_changes_reject_old_offers() {
    let root = crate::snippets::tests::Profile::new();
    populate(&root.0);
    for intent in ["search", "find", "page", "cancel", "modal", "endpoint"] {
        let mut manager = manager(&root.0);
        let mut ui = Ui::new(Size::new(800.0, 550.0));
        let completion = begin(&mut manager, &mut ui, TABLE);
        let offer = manager.update(completion);
        let task = match intent {
            "search" => manager.update(M::Search("runtime".into())),
            "find" => manager.update(M::Find),
            "page" => {
                let task = manager.update(M::Page(ManagerPage::General));
                manager.page = ManagerPage::LocalModels;
                manager.revealed.setting = Some(TABLE);
                task
            }
            "cancel" => manager.update(M::Local(Message::Cancel)),
            "modal" => {
                manager.prompt_close(Some(8));
                Task::none()
            }
            "endpoint" => manager.update(M::Local(Message::Endpoint("127.0.0.1:1234".into()))),
            _ => unreachable!(),
        };
        ui.apply(&manager, task);
        ui.apply(&manager, offer);
        assert!(!target_focused(&mut ui, &manager, TABLE), "{intent}");
    }
}

#[test]
fn repeated_search_waits_for_the_same_request_and_stale_completions_cannot_consume_it() {
    let root = crate::snippets::tests::Profile::new();
    populate(&root.0);
    let mut manager = manager(&root.0);
    let mut ui = Ui::new(Size::new(800.0, 550.0));
    let completion = begin(&mut manager, &mut ui, TABLE);
    let generation = generation(&completion);
    let task = manager.update(M::Search(TABLE.title().into()));
    ui.apply(&manager, task);
    let task = manager.update(M::SearchChoose);
    ui.apply(&manager, task);
    assert_eq!(
        manager.local.inventory_request_generation(),
        Some(generation)
    );
    let stale = M::Local(Message::Finished(
        generation.wrapping_sub(1),
        Err("stale".into()),
    ));
    finish(&mut manager, &mut ui, stale);
    assert!(manager.local.busy());
    finish(&mut manager, &mut ui, completion);
    assert_eq!(
        ui.focused(&manager).1,
        Some(manager.revealed.control_id(TABLE))
    );
    no_selection(&manager);
}

#[test]
fn cancelling_a_real_inventory_then_revealing_again_requires_a_new_search_intent() {
    let root = crate::snippets::tests::Profile::new();
    populate(&root.0);
    let mut manager = manager(&root.0);
    let mut ui = Ui::new(Size::new(800.0, 550.0));
    let completion = begin(&mut manager, &mut ui, TABLE);
    let task = manager.update(M::Local(Message::Cancel));
    ui.apply(&manager, task);
    finish(&mut manager, &mut ui, completion);
    assert_eq!(ui.focused(&manager).1, Some(manager.search_id.clone()));
    let task = manager.update(M::Search(TABLE.title().into()));
    ui.apply(&manager, task);
    let task = manager.update(M::SearchChoose);
    ui.apply(&manager, task);
    assert_eq!(
        ui.focused(&manager).1,
        Some(manager.revealed.control_id(TABLE))
    );
    no_selection(&manager);
}

#[test]
fn real_managed_worker_contention_does_not_arm_or_retry_until_a_new_explicit_search() {
    let root = crate::snippets::tests::Profile::new();
    populate(&root.0);
    let deadline = Instant::now() + Duration::from_secs(30);
    let (release, pending) = loop {
        let (send, receive) = std::sync::mpsc::channel();
        match runtime_package::work(move |_| {
            receive
                .recv_timeout(Duration::from_secs(30))
                .map_err(|e| e.to_string())
        }) {
            Ok(pending) => break (send, pending),
            Err(_) => {
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    };
    let mut manager = manager(&root.0);
    let mut ui = Ui::new(Size::new(800.0, 550.0));
    let task = manager.update(M::Search(TABLE.title().into()));
    ui.apply(&manager, task);
    ui.apply(&manager, operation::focus(manager.search_id.clone()));
    let task = manager.update(M::SearchChoose);
    ui.apply(&manager, task);
    assert!(!manager.local.busy());
    assert!(manager.local.inventory_request_generation().is_none());
    assert!(
        manager
            .inventory_focus
            .take(manager.local.generation)
            .is_none()
    );
    release.send(()).unwrap();
    block_on(pending.reply.recv()).unwrap().unwrap();
    drop(pending);
    assert!(!manager.local.busy());
    assert!(manager.local.managed.picker_needs_models());
    let completion = begin(&mut manager, &mut ui, TABLE);
    finish(&mut manager, &mut ui, completion);
    assert_eq!(
        ui.focused(&manager).1,
        Some(manager.revealed.control_id(TABLE))
    );
}

#[test]
fn replacing_the_request_rejects_an_old_queued_offer_even_with_the_same_search_target() {
    let root = crate::snippets::tests::Profile::new();
    populate(&root.0);
    let mut manager = manager(&root.0);
    let mut ui = Ui::new(Size::new(800.0, 550.0));
    let completion = begin(&mut manager, &mut ui, TABLE);
    let old_generation = generation(&completion);
    let old_offer = manager.update(completion);
    let deadline = Instant::now() + Duration::from_secs(30);
    let current = loop {
        let task = manager.update(M::Local(Message::Managed(managed::Message::Refresh)));
        let messages = ui.collect(&manager, task);
        let mut completion = None;
        for message in messages {
            if matches!(message, M::Local(Message::Finished(..))) {
                assert!(completion.replace(message).is_none());
            } else {
                assert!(matches!(
                    message,
                    M::Local(Message::PolicyEmbeddingsLoaded(..))
                ));
                finish(&mut manager, &mut ui, message);
            }
        }
        if manager.local.busy() {
            break completion.expect("inventory completion");
        }
        assert!(completion.is_none());
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_ne!(generation(&current), old_generation);
    let task = manager.update(M::Search(TABLE.title().into()));
    ui.apply(&manager, task);
    ui.apply(&manager, operation::focus(manager.search_id.clone()));
    let task = manager.update(M::SearchChoose);
    ui.apply(&manager, task);
    let current_offer = manager.update(current);
    ui.apply(&manager, old_offer);
    assert_eq!(ui.focused(&manager).1, Some(manager.search_id.clone()));
    ui.apply(&manager, current_offer);
    assert_eq!(
        ui.focused(&manager).1,
        Some(manager.revealed.control_id(TABLE))
    );
    no_selection(&manager);
}

#[test]
fn unrelated_requests_and_read_only_views_do_not_arm_but_disabled_ai_allows_inventory_inspection() {
    let root = crate::snippets::tests::Profile::new();
    populate(&root.0);
    for readonly in [false, true] {
        let mut manager = manager(&root.0);
        let mut ui = Ui::new(Size::new(800.0, 550.0));
        if readonly {
            manager.editable = false;
        } else {
            manager.local.generation = 1;
            manager.local.request = Some(Request::Ai {
                _cancel: local_ai::Cancel::test_handle(),
            });
        }
        let task = manager.update(M::Search(TABLE.title().into()));
        ui.apply(&manager, task);
        ui.apply(&manager, operation::focus(manager.search_id.clone()));
        let task = manager.update(M::SearchChoose);
        ui.apply(&manager, task);
        assert!(manager.local.inventory_request_generation().is_none());
        assert!(
            manager
                .inventory_focus
                .take(manager.local.generation)
                .is_none()
        );
        if !readonly {
            finish(
                &mut manager,
                &mut ui,
                M::Local(Message::Finished(1, Ok(Output::Models(Vec::new())))),
            );
        }
        assert_eq!(ui.focused(&manager).1, Some(manager.search_id.clone()));
    }
    let mut config = Configuration::default();
    config.general.features_enabled = false;
    let mut manager = Manager::new(Arc::new(config), root.0.clone(), Vec::new(), true, None);
    let mut ui = Ui::new(Size::new(800.0, 550.0));
    let completion = begin(&mut manager, &mut ui, TABLE);
    finish(&mut manager, &mut ui, completion);
    assert_eq!(
        ui.focused(&manager).1,
        Some(manager.revealed.control_id(TABLE))
    );
    no_selection(&manager);
}
