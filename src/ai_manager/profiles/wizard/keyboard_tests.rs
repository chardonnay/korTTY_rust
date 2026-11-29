use super::*;
use crate::ai_manager::local::navigation_tests::Ui;
use crate::ai_manager::{Configuration, Dialog as Manager, Message as M};
use iced::{Size, keyboard::key::Named};
use std::path::Path;

fn fixture(root: &Path) -> Manager {
    let mut manager = Manager::new(
        Arc::new(Configuration::default()),
        root.into(),
        Vec::new(),
        true,
        None,
    );
    manager.open_profile_wizard_for_test();
    assert!(manager.profile_wizard_open());
    manager
}
fn settle(manager: &mut Manager, ui: &mut Ui, task: Task<M>) {
    let mut tasks = vec![task];
    for _ in 0..8 {
        let Some(task) = tasks.pop() else {
            return;
        };
        for message in ui.collect(manager, task) {
            assert!(
                matches!(message, M::Profiles(Message::UsageLoaded(_))),
                "wizard navigation must only load passive usage metadata"
            );
            tasks.push(manager.update(message));
        }
    }
    assert!(tasks.is_empty());
}
fn send(manager: &mut Manager, ui: &mut Ui, message: Message) {
    let task = manager.update(M::Profiles(message));
    settle(manager, ui, task);
}
fn focus_index(ui: &mut Ui, manager: &Manager, index: usize) {
    let count = ui.probe(manager).len();
    assert!(index < count);
    for _ in 0..=count {
        ui.tab(manager, false);
        if ui.focused(manager).0 == index {
            return;
        }
    }
    panic!("wizard control was not reached");
}
fn focus_setting(ui: &mut Ui, manager: &Manager, setting: Setting) {
    let target = manager.revealed.control_id(setting);
    let count = ui.probe(manager).len();
    for _ in 0..=count {
        ui.tab(manager, false);
        if ui.focused(manager).1 == Some(target.clone()) {
            return;
        }
    }
    panic!("wizard setting was not reached");
}
fn footer(manager: &mut Manager, ui: &mut Ui, action: Action, offset: usize) {
    let count = ui.probe(manager).len();
    focus_index(ui, manager, count - offset);
    assert!(
        ui.press_event(manager, Named::Enter, false, true)
            .0
            .is_empty()
    );
    let messages = ui.press(manager, Named::Enter, false).0;
    assert!(
        matches!(messages.as_slice(),[M::Profiles(Message::Wizard(actual))] if std::mem::discriminant(actual)==std::mem::discriminant(&action))
    );
    let task = manager.update(messages.into_iter().next().unwrap());
    settle(manager, ui, task);
}

#[test]
fn every_wizard_step_cycles_and_reveals_controls_at_compact_and_normal_sizes() {
    let root = crate::snippets::tests::Profile::new();
    for size in [
        Size::new(640.0, 400.0),
        Size::new(800.0, 550.0),
        Size::new(1120.0, 800.0),
    ] {
        for step in [Step::Connection, Step::Model, Step::Name, Step::Test] {
            let mut manager = fixture(&root.0);
            manager.profiles.wizard.as_mut().unwrap().profile.model = "fixture-model".into();
            manager.profiles.set_wizard_step(step);
            let mut ui = Ui::new(size);
            let count = ui.probe(&manager).len();
            assert!(count >= 5);
            ui.tab(&manager, false);
            assert_eq!(ui.focused(&manager).1, Some(manager.search_id.clone()));
            for backwards in [false, true] {
                assert_eq!(ui.cycle(&manager, backwards).len(), count);
            }
            assert!(
                manager.request.is_none() && manager.profiles.catalog() == &manager.saved.profiles
            );
        }
    }
}

#[test]
fn explicit_next_back_and_finish_preserve_fields_and_never_test_or_save_implicitly() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = fixture(&root.0);
    let mut ui = Ui::new(Size::new(800.0, 550.0));
    footer(&mut manager, &mut ui, Action::Next, 1);
    assert!(manager.profiles.wizard_step() == Some(Step::Model));
    footer(&mut manager, &mut ui, Action::Next, 1);
    assert!(manager.profiles.wizard_step() == Some(Step::Model));
    assert!(
        manager
            .profiles
            .status
            .as_deref()
            .unwrap()
            .contains("model identifier")
    );
    send(
        &mut manager,
        &mut ui,
        Message::Edit(Field::Model, "retained-model".into()),
    );
    footer(&mut manager, &mut ui, Action::Next, 1);
    send(
        &mut manager,
        &mut ui,
        Message::Edit(Field::Name, "Retained wizard profile".into()),
    );
    footer(&mut manager, &mut ui, Action::Back, 2);
    assert!(manager.profiles.wizard_step() == Some(Step::Model));
    assert_eq!(manager.profiles.selected().unwrap().model, "retained-model");
    assert_eq!(
        manager.profiles.selected().unwrap().name,
        "Retained wizard profile"
    );
    footer(&mut manager, &mut ui, Action::Next, 1);
    footer(&mut manager, &mut ui, Action::Next, 1);
    assert!(manager.profiles.wizard_step() == Some(Step::Test));
    assert!(manager.request.is_none() && manager.profiles.catalog() == &manager.saved.profiles);
    focus_setting(&mut ui, &manager, Setting::WizardTest);
    assert!(
        ui.press_event(&manager, Named::Space, false, true)
            .0
            .is_empty()
    );
    let messages = ui.press(&manager, Named::Space, false).0;
    assert!(matches!(messages.as_slice(), [M::Profiles(Message::Test)]));
    // Inspect the explicit test action without dispatching a model request.
    assert!(manager.request.is_none());
    footer(&mut manager, &mut ui, Action::Finish, 1);
    assert!(!manager.profile_wizard_open() && manager.dirty());
    assert_eq!(manager.profiles.catalog().entries().count(), 1);
    assert_eq!(manager.saved.profiles.entries().count(), 0);
    assert!(manager.request.is_none());
}

#[test]
fn cancelling_each_wizard_step_preserves_earlier_parent_edits() {
    let root = crate::snippets::tests::Profile::new();
    for step in [Step::Connection, Step::Model, Step::Name, Step::Test] {
        let mut manager = fixture(&root.0);
        let _ = manager.update(M::Timeout("12".into()));
        manager.profiles.wizard.as_mut().unwrap().profile.model = "discarded-model".into();
        manager.profiles.set_wizard_step(step);
        let mut ui = Ui::new(Size::new(800.0, 550.0));
        footer(
            &mut manager,
            &mut ui,
            Action::Cancel,
            if step == Step::Connection { 2 } else { 3 },
        );
        assert!(!manager.profile_wizard_open() && manager.dirty());
        assert_eq!(manager.timeout, "12");
        assert_eq!(manager.profiles.catalog().entries().count(), 0);
        assert!(manager.request.is_none());
    }
}

#[test]
fn wizard_picker_tab_discards_highlighted_choices_and_preserves_the_candidate() {
    let root = crate::snippets::tests::Profile::new();
    for (step, setting) in [
        (Step::Connection, ProfileSetting::CloudProvider),
        (Step::Connection, ProfileSetting::Connection),
        (Step::Model, ProfileSetting::ModelMode),
        (Step::Model, ProfileSetting::Vision),
        (Step::Model, ProfileSetting::PromptPreset),
    ] {
        let mut manager = fixture(&root.0);
        manager.profiles.set_wizard_step(step);
        let before = manager.profiles.selected().unwrap().clone();
        let mut ui = Ui::new(Size::new(800.0, 550.0));
        focus_setting(&mut ui, &manager, Setting::Profile(setting));
        assert!(ui.press(&manager, Named::Space, false).0.is_empty());
        assert!(ui.press(&manager, Named::End, false).0.is_empty());
        ui.tab(&manager, false);
        assert!(manager.profiles.selected() == Some(&before));
        assert!(manager.request.is_none() && manager.profiles.catalog() == &manager.saved.profiles);
    }
}

#[test]
fn completed_scan_rows_are_reachable_and_only_an_explicit_action_adopts_an_endpoint() {
    let root = crate::snippets::tests::Profile::new();
    for size in [Size::new(640.0, 400.0), Size::new(1120.0, 800.0)] {
        let mut manager = fixture(&root.0);
        let servers: Vec<_> = (0..8)
            .map(|n| LocalModelServer {
                endpoint: format!("127.0.0.1:{}", 12400 + n).parse().unwrap(),
                models: Ok(vec![format!("fixture-model-{n}")]),
            })
            .collect();
        let expected = servers[0].endpoint;
        manager.profiles.wizard.as_mut().unwrap().scan = Some(Scan::Complete(Arc::new(servers)));
        let before = manager.profiles.selected().unwrap().clone();
        let mut ui = Ui::new(size);
        ui.tab(&manager, false);
        let count = ui.probe(&manager).len();
        assert!(count >= 16);
        for backwards in [false, true] {
            assert_eq!(ui.cycle(&manager, backwards).len(), count);
        }
        assert!(manager.profiles.selected() == Some(&before));
        focus_setting(&mut ui, &manager, Setting::WizardScan);
        ui.tab(&manager, false);
        assert!(
            ui.press_event(&manager, Named::Space, false, true)
                .0
                .is_empty()
        );
        let messages = ui.press(&manager, Named::Space, false).0;
        assert!(
            matches!(messages.as_slice(),[M::Profiles(Message::Wizard(Action::UseServer(endpoint)))] if *endpoint==expected)
        );
        let task = manager.update(messages.into_iter().next().unwrap());
        settle(&mut manager, &mut ui, task);
        assert_eq!(
            manager.profiles.selected().unwrap().endpoint,
            expected.to_string()
        );
        assert!(manager.profiles.wizard_step() == Some(Step::Connection));
        assert!(manager.request.is_none() && manager.profiles.catalog() == &manager.saved.profiles);
    }
}

#[test]
fn pending_scan_can_be_cancelled_after_read_only_revocation_and_late_results_are_ignored() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = fixture(&root.0);
    let ticket = Arc::new(());
    manager.profiles.wizard.as_mut().unwrap().scan = Some(Scan::Pending {
        ticket: Arc::clone(&ticket),
        _cancel: local_ai::Cancel::test_handle(),
    });
    manager.editable = false;
    let before = manager.profiles.selected().unwrap().clone();
    let mut ui = Ui::new(Size::new(800.0, 550.0));
    assert_eq!(ui.probe(&manager).len(), 3); // Search, Cancel scan and Cancel wizard.
    focus_setting(&mut ui, &manager, Setting::WizardScan);
    let messages = ui.press(&manager, Named::Space, false).0;
    assert!(matches!(
        messages.as_slice(),
        [M::Profiles(Message::Wizard(Action::CancelScan))]
    ));
    let task = manager.update(messages.into_iter().next().unwrap());
    settle(&mut manager, &mut ui, task);
    assert!(manager.profiles.wizard.as_ref().unwrap().scan.is_none());
    manager.profiles.finish_wizard_scan(
        ScanResult {
            ticket,
            result: Ok(Arc::new(vec![LocalModelServer {
                endpoint: "127.0.0.1:12400".parse().unwrap(),
                models: Ok(vec!["stale-model".into()]),
            }])),
        },
        true,
    );
    assert!(manager.profiles.wizard.as_ref().unwrap().scan.is_none());
    assert!(manager.profiles.selected() == Some(&before));
    assert!(manager.request.is_none() && manager.profiles.catalog() == &manager.saved.profiles);
    footer(&mut manager, &mut ui, Action::Cancel, 1);
    assert!(!manager.profile_wizard_open());
}

#[test]
fn scan_state_transitions_keep_current_focus_and_preserve_newer_focus() {
    let root = crate::snippets::tests::Profile::new();
    for size in [Size::new(760.0, 480.0), Size::new(1120.0, 800.0)] {
        for newer in [0, 1, 2] {
            let mut manager = fixture(&root.0);
            let mut ui = Ui::new(size);
            focus_setting(&mut ui, &manager, Setting::WizardScan);
            let target = manager.revealed.control_id(Setting::WizardScan);
            let ticket = Arc::new(());
            manager.profiles.wizard.as_mut().unwrap().scan = Some(Scan::Pending {
                ticket: Arc::clone(&ticket),
                _cancel: local_ai::Cancel::test_handle(),
            });
            assert_eq!(ui.focused(&manager).1, Some(target.clone()));
            if newer == 1 {
                ui.apply(
                    &manager,
                    iced::widget::operation::focus(manager.search_id.clone()),
                );
            } else if newer == 2 {
                let count = ui.probe(&manager).len();
                focus_index(&mut ui, &manager, count - 1);
            }
            let focused = ui.focused(&manager);
            manager.profiles.finish_wizard_scan(
                ScanResult {
                    ticket,
                    result: Ok(Arc::new(vec![LocalModelServer {
                        endpoint: "127.0.0.1:12400".parse().unwrap(),
                        models: Ok(vec!["scanned-model".into()]),
                    }])),
                },
                true,
            );
            if newer == 2 {
                // The inserted result changes the footer's index but retains its focus.
                assert_eq!(ui.focused(&manager).0, ui.probe(&manager).len() - 1);
            } else {
                assert_eq!(ui.focused(&manager).1, focused.1);
            }
            if newer == 0 {
                ui.tab(&manager, false);
                assert!(matches!(
                    ui.press(&manager, Named::Space, false).0.as_slice(),
                    [M::Profiles(Message::Wizard(Action::UseServer(_)))]
                ));
            }
            assert!(
                manager.request.is_none() && manager.profiles.catalog() == &manager.saved.profiles
            );
        }
    }
}

#[path = "cli_keyboard_tests.rs"]
mod cli_keyboard_tests;

#[path = "managed_keyboard_tests.rs"]
mod managed_keyboard_tests;
