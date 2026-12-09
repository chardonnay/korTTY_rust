use super::navigation_tests::Ui;
use super::*;
use crate::ai_manager::search::{Control, Setting};
use crate::ai_manager::{Configuration, Dialog as Manager, Message as M, Page as ManagerPage};
use iced::futures::{StreamExt, executor::block_on};
use iced::keyboard::key::Named;
use iced::{
    Size,
    widget::{Id, operation},
};
use iced_runtime::Action;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};

const REFRESH: Setting = Setting::Control(Control::RefreshModels);
const MODEL: Setting = Setting::Control(Control::InstalledModel);

fn manager(root: &Path) -> Manager {
    Manager::new(
        Arc::new(Configuration::default()),
        root.into(),
        Vec::new(),
        true,
        None,
    )
}
fn pending(manager: &mut Manager, ui: &mut Ui) -> u64 {
    ui.reveal(manager, REFRESH);
    let generation = manager.local.generation.wrapping_add(1);
    manager.local.generation = generation;
    manager.local.request = Some(Request::Ai {
        _cancel: local_ai::Cancel::test_handle(),
    });
    manager
        .refresh_focus
        .arm(generation, manager.refresh_focus_target());
    // Render the busy view: its disabled Refresh button replaces the keyboard wrapper.
    let focused = ui.probe(manager);
    assert!(focused.iter().all(|item| !item.focused));
    generation
}
fn finish(manager: &mut Manager, generation: u64, result: Result<Vec<String>, String>) -> Task<M> {
    manager.update(M::Local(Message::Finished(
        generation,
        result.map(Output::Models),
    )))
}
fn focused(ui: &mut Ui, manager: &Manager, id: Id) -> bool {
    ui.probe(manager)
        .iter()
        .any(|item| item.id.as_ref() == Some(&id) && item.focused)
}
fn names() -> Vec<String> {
    vec!["fixture-a".into(), "fixture-z".into()]
}

#[test]
fn successful_empty_and_failed_refresh_restore_the_trigger_at_both_sizes() {
    let root = crate::snippets::tests::Profile::new();
    for size in [Size::new(800.0, 550.0), Size::new(1120.0, 800.0)] {
        for result in [
            Ok(names()),
            Ok(Vec::new()),
            Err("Fixture discovery failed".into()),
        ] {
            let mut manager = manager(&root.0);
            let mut ui = Ui::new(size);
            let generation = pending(&mut manager, &mut ui);
            let task = finish(&mut manager, generation, result);
            ui.apply(&manager, task);
            assert_eq!(ui.focused(&manager).1, Some(manager.refresh_focus_target()));
            assert!(!manager.local.busy() && !manager.dirty());
        }
    }
}

#[test]
fn restored_refresh_continues_to_the_model_picker_without_an_implicit_request() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = manager(&root.0);
    let mut ui = Ui::new(Size::new(800.0, 550.0));
    let generation = pending(&mut manager, &mut ui);
    let task = finish(&mut manager, generation, Ok(names()));
    ui.apply(&manager, task);
    ui.tab(&manager, false);
    assert_eq!(
        ui.focused(&manager).1,
        Some(manager.revealed.control_id(MODEL))
    );
    assert!(ui.press(&manager, Named::Space, false).0.is_empty());
    assert!(ui.press(&manager, Named::End, false).0.is_empty());
    let (messages, _) = ui.press(&manager, Named::Enter, false);
    assert!(matches!(messages.as_slice(),[M::Local(Message::Model(model))] if model=="fixture-z"));
    assert!(!manager.local.busy() && !manager.dirty());
}

#[test]
fn a_new_tab_intent_cancels_restoration_even_before_its_widget_operation_runs() {
    let root = crate::snippets::tests::Profile::new();
    for after_completion in [false, true] {
        let mut manager = manager(&root.0);
        let mut ui = Ui::new(Size::new(800.0, 550.0));
        let generation = pending(&mut manager, &mut ui);
        let (completion, tab) = if after_completion {
            let completion = finish(&mut manager, generation, Ok(names()));
            (completion, manager.focus_next(false).unwrap())
        } else {
            let tab = manager.focus_next(false).unwrap();
            (finish(&mut manager, generation, Ok(names())), tab)
        };
        ui.apply(&manager, completion);
        assert!(!focused(&mut ui, &manager, manager.refresh_focus_target()));
        ui.apply(&manager, tab);
        assert_eq!(ui.focused(&manager).1, Some(manager.search_id.clone()));
    }
}

#[test]
fn an_existing_focus_without_a_controller_message_is_never_replaced() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = manager(&root.0);
    let mut ui = Ui::new(Size::new(800.0, 550.0));
    let generation = pending(&mut manager, &mut ui);
    // Pointer focus can change without an application message.
    ui.apply(&manager, operation::focus(manager.search_id.clone()));
    let task = finish(&mut manager, generation, Ok(names()));
    ui.apply(&manager, task);
    assert_eq!(ui.focused(&manager).1, Some(manager.search_id.clone()));
}

#[test]
fn newer_find_endpoint_and_page_changes_reject_already_queued_focus_offers() {
    let root = crate::snippets::tests::Profile::new();
    for intent in ["find", "endpoint", "page", "modal", "features", "readonly"] {
        let mut manager = manager(&root.0);
        let mut ui = Ui::new(Size::new(800.0, 550.0));
        let generation = pending(&mut manager, &mut ui);
        let completion = finish(&mut manager, generation, Ok(names()));
        match intent {
            "find" => {
                let task = manager.update(M::Find);
                ui.apply(&manager, task);
            }
            "endpoint" => {
                let _ = manager.update(M::Local(Message::Endpoint("127.0.0.1:11435".into())));
            }
            "page" => {
                let _ = manager.update(M::Page(ManagerPage::General));
                // Recreate the same target without starting an unrelated inventory.
                manager.page = ManagerPage::LocalModels;
                manager.revealed.setting = Some(REFRESH);
            }
            "modal" => manager.prompt_close(Some(7)),
            "features" => {
                let _ = manager.update(M::Features(false));
            }
            "readonly" => manager.editable = false,
            _ => unreachable!(),
        }
        ui.apply(&manager, completion);
        assert!(
            !focused(&mut ui, &manager, manager.refresh_focus_target()),
            "{intent}"
        );
        if intent == "find" {
            assert_eq!(ui.focused(&manager).1, Some(manager.search_id.clone()));
        }
    }
}

#[test]
fn cancelled_replaced_and_stale_completions_cannot_restore_old_focus() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = manager(&root.0);
    let mut ui = Ui::new(Size::new(800.0, 550.0));
    let old = pending(&mut manager, &mut ui);
    let task = manager.update(M::Local(Message::Cancel));
    ui.apply(&manager, task);
    let late = finish(&mut manager, old, Ok(names()));
    ui.apply(&manager, late);
    assert!(!focused(&mut ui, &manager, manager.refresh_focus_target()));
    assert!(manager.local.models.is_empty());
    let current = pending(&mut manager, &mut ui);
    let late = finish(&mut manager, old, Ok(vec!["stale".into()]));
    ui.apply(&manager, late);
    assert!(manager.local.busy());
    assert!(manager.local.models.is_empty());
    let ready = finish(&mut manager, current, Ok(names()));
    let newest = pending(&mut manager, &mut ui);
    ui.apply(&manager, ready);
    assert!(!focused(&mut ui, &manager, manager.refresh_focus_target()));
    let task = finish(&mut manager, newest, Ok(vec!["newest".into()]));
    ui.apply(&manager, task);
    assert_eq!(ui.focused(&manager).1, Some(manager.refresh_focus_target()));
    assert_eq!(manager.local.models, ["newest"]);
    let duplicate = finish(&mut manager, current, Ok(vec!["duplicate".into()]));
    ui.apply(&manager, duplicate);
    assert_eq!(manager.local.models, ["newest"]);
}

#[test]
fn restoration_preserves_a_changed_scroll_position_until_the_next_explicit_tab() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = manager(&root.0);
    let mut ui = Ui::new(Size::new(800.0, 550.0));
    let generation = pending(&mut manager, &mut ui);
    ui.apply(
        &manager,
        operation::snap_to(
            manager.revealed.viewport.clone(),
            operation::RelativeOffset::START,
        ),
    );
    let task = finish(&mut manager, generation, Ok(names()));
    ui.apply(&manager, task);
    let items = ui.probe(&manager);
    let trigger = items
        .iter()
        .find(|item| item.id.as_ref() == Some(&manager.refresh_focus_target()))
        .unwrap();
    assert!(
        trigger.focused && !trigger.visible,
        "restoration must not undo a user's scroll"
    );
    ui.tab(&manager, false);
    assert_eq!(
        ui.focused(&manager).1,
        Some(manager.revealed.control_id(MODEL))
    );
}

#[test]
fn unrelated_background_progress_does_not_discard_current_refresh_intent() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = manager(&root.0);
    let mut ui = Ui::new(Size::new(800.0, 550.0));
    let generation = pending(&mut manager, &mut ui);
    let task = manager.update(M::Local(Message::RuntimeDownloadProgress(
        generation.wrapping_sub(1),
        runtime_package::online::Progress {
            received: 1,
            total: 2,
            resumable: true,
        },
    )));
    ui.apply(&manager, task);
    let task = finish(&mut manager, generation, Ok(names()));
    ui.apply(&manager, task);
    assert_eq!(ui.focused(&manager).1, Some(manager.refresh_focus_target()));
}

#[test]
fn discovery_that_does_not_start_never_arms_a_focus_offer() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = manager(&root.0);
    let mut ui = Ui::new(Size::new(800.0, 550.0));
    ui.reveal(&mut manager, REFRESH);
    manager.local_state.endpoint = "invalid endpoint".into();
    let task = manager.update(M::Local(Message::Discover));
    ui.apply(&manager, task);
    assert!(!manager.local.busy());
    assert!(
        manager
            .refresh_focus
            .take(manager.local.generation)
            .is_none()
    );
}

#[test]
fn a_real_loopback_discovery_arms_and_restores_only_its_own_completed_request() {
    let root = crate::snippets::tests::Profile::new();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let mut config = Configuration::default();
    config.local.endpoint = listener.local_addr().unwrap().to_string();
    let mut manager = Manager::new(Arc::new(config), root.0.clone(), Vec::new(), true, None);
    let mut ui = Ui::new(Size::new(800.0, 550.0));
    ui.reveal(&mut manager, REFRESH);
    let deadline = Instant::now() + Duration::from_secs(30);
    let request = loop {
        let task = manager.update(M::Local(Message::Discover));
        if manager.local.busy() {
            break task;
        }
        assert!(
            Instant::now() < deadline,
            "shared AI workers did not become available"
        );
        std::thread::sleep(Duration::from_millis(10));
    };
    ui.probe(&manager);
    assert!(!focused(&mut ui, &manager, manager.refresh_focus_target()));
    let mut stream: TcpStream = loop {
        match listener.accept() {
            Ok((stream, _)) => break stream,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(error) => panic!("loopback accept failed: {error}"),
        }
    };
    stream.set_nonblocking(false).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let mut reader = BufReader::new(&mut stream);
    let mut first = String::new();
    reader.read_line(&mut first).unwrap();
    assert_eq!(first.trim_end(), "GET /v1/models HTTP/1.1");
    loop {
        let mut line = String::new();
        assert!(
            reader.read_line(&mut line).unwrap() > 0,
            "unexpected HTTP EOF"
        );
        if line == "\r\n" {
            break;
        }
    }
    drop(reader);
    let body = r#"{"data":[{"id":"fixture-a"},{"id":"fixture-z"}]}"#;
    write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",body.len(),body).unwrap();
    drop(stream);
    let mut actions = iced_runtime::task::into_stream(request).unwrap();
    let Some(Action::Output(message @ M::Local(Message::Finished(_, Ok(Output::Models(_)))))) =
        block_on(actions.next())
    else {
        panic!("expected the discovery completion")
    };
    assert!(block_on(actions.next()).is_none());
    let task = manager.update(message);
    ui.apply(&manager, task);
    assert_eq!(manager.local.models, names());
    assert_eq!(ui.focused(&manager).1, Some(manager.refresh_focus_target()));
    assert!(!manager.local.busy() && !manager.dirty());
}

#[test]
fn a_focus_offer_cannot_target_another_manager_with_the_same_control_kind() {
    let root = crate::snippets::tests::Profile::new();
    let mut first = manager(&root.0);
    let mut second = manager(&root.0);
    let mut first_ui = Ui::new(Size::new(800.0, 550.0));
    let mut second_ui = Ui::new(Size::new(800.0, 550.0));
    let generation = pending(&mut first, &mut first_ui);
    let offer = finish(&mut first, generation, Ok(names()));
    second_ui.reveal(&mut second, REFRESH);
    second_ui.apply(&second, operation::focus(Id::unique()));
    second_ui.apply(&second, offer);
    assert!(second_ui.probe(&second).iter().all(|item| !item.focused));
}
