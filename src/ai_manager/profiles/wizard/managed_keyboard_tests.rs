use super::*;
use crate::ai_manager::profiles::{ConnectionMode, ManagedChoice, ManagedModels, Vision};
use crate::local_ai::mlx_models::ReasoningControls;

fn managed(
    root: &Path,
    mode: ConnectionMode,
    loading: bool,
    vision: bool,
    reasoning: ReasoningControls,
) -> Manager {
    let mut manager = fixture(root);
    manager.profiles.select_connection_mode(mode);
    let catalog = ManagedModels {
        choices: (1..=8)
            .map(|n| ManagedChoice {
                id: format!("{n:032x}"),
                name: format!("Managed keyboard fixture {n}"),
                vision,
                mlx_reasoning: reasoning,
            })
            .collect(),
        loading,
        ..ManagedModels::default()
    };
    if mode == ConnectionMode::ManagedMlx {
        manager.profiles.mlx_models = catalog;
    } else {
        manager.profiles.managed_models = catalog;
    }
    manager
}
fn modes() -> impl Iterator<Item = ConnectionMode> {
    [ConnectionMode::Managed, ConnectionMode::ManagedMlx]
        .into_iter()
        .filter(|mode| {
            *mode != ConnectionMode::ManagedMlx || crate::local_ai::mlx_runtime::supported()
        })
}

#[test]
fn managed_vision_pointer_escape_reopens_with_keyboard_and_releases_focus_to_search() {
    let root = crate::snippets::tests::Profile::new();
    for size in [Size::new(760.0, 480.0), Size::new(1120.0, 800.0)] {
        for search_focused in [false, true] {
            let mut manager = managed(
                &root.0,
                ConnectionMode::Managed,
                false,
                true,
                ReasoningControls::DefaultOnly,
            );
            manager.profiles.select_managed_model(format!("{:032x}", 1));
            manager.profiles.selected_mut().unwrap().vision = Vision::Disabled;
            manager.profiles.set_wizard_step(Step::Model);
            let before = manager.profiles.selected().unwrap().clone();
            let mut ui = Ui::new(size);
            let setting = Setting::Profile(ProfileSetting::Vision);
            let target = manager.revealed.control_id(setting);
            focus_setting(&mut ui, &manager, setting);
            // Keep the compact viewport positioned, but remove the picker's prior focus.
            ui.apply(
                &manager,
                iced::widget::operation::focus(if search_focused {
                    manager.search_id.clone()
                } else {
                    iced::widget::Id::unique()
                }),
            );
            assert!(ui.click_control(&manager, target.clone()).is_empty());
            assert_eq!(ui.focused(&manager).1, Some(target.clone()));
            assert!(ui.press(&manager, Named::End, false).0.is_empty());
            let (messages, statuses) = ui.press(&manager, Named::Escape, false);
            assert!(messages.is_empty());
            assert_eq!(statuses, [iced::event::Status::Captured]);
            assert_eq!(ui.focused(&manager).1, Some(target.clone()));
            assert!(manager.profiles.selected() == Some(&before));
            let (messages, statuses) = ui.press(&manager, Named::Space, false);
            assert!(messages.is_empty());
            assert_eq!(statuses, [iced::event::Status::Captured]);
            assert!(ui.press(&manager, Named::End, false).0.is_empty());
            let (messages, _) = ui.press(&manager, Named::Enter, false);
            assert!(matches!(
                messages.as_slice(),
                [M::Profiles(Message::Vision(Vision::Enabled))]
            ));
            assert!(manager.profiles.selected() == Some(&before));
            let task = manager.update(messages.into_iter().next().unwrap());
            settle(&mut manager, &mut ui, task);
            assert!(manager.profiles.selected().unwrap().vision == Vision::Enabled);
            assert_eq!(ui.focused(&manager).1, Some(target));
            assert!(
                ui.click_control(&manager, manager.search_id.clone())
                    .is_empty()
            );
            assert_eq!(ui.focused(&manager).1, Some(manager.search_id.clone()));
            assert!(ui.press(&manager, Named::Space, false).0.is_empty());
            send(&mut manager, &mut ui, Message::Wizard(Action::Cancel));
            assert!(!manager.profile_wizard_open());
            assert!(
                manager.request.is_none() && manager.profiles.catalog() == &manager.saved.profiles
            );
            assert!(!root.0.join("ai-manager.json").exists());
            assert!(!root.0.join("llama-runtime").exists());
        }
    }
}

#[test]
fn managed_wizard_steps_cycle_through_conditional_controls_without_starting_a_model() {
    let root = crate::snippets::tests::Profile::new();
    for size in [Size::new(760.0, 480.0), Size::new(1120.0, 800.0)] {
        for mode in modes() {
            for variant in 0..5 {
                for step in [Step::Connection, Step::Model, Step::Name, Step::Test] {
                    let reasoning = match variant {
                        3 => ReasoningControls::QwenThinking,
                        4 => ReasoningControls::GptOssEffort,
                        _ => ReasoningControls::DefaultOnly,
                    };
                    let mut manager = managed(
                        &root.0,
                        mode,
                        variant == 0,
                        mode == ConnectionMode::Managed && variant == 2,
                        reasoning,
                    );
                    if variant > 1 {
                        manager.profiles.select_managed_model(format!("{:032x}", 1));
                        manager.profiles.selected_mut().unwrap().vision = Vision::Disabled;
                    }
                    manager.profiles.set_wizard_step(step);
                    assert!(
                        manager
                            .profiles
                            .wizard_search_settings(true)
                            .all(|setting| setting != Setting::WizardScan)
                    );
                    let mut ui = Ui::new(size);
                    let count = ui.probe(&manager).len();
                    assert!(count >= 5);
                    for backwards in [false, true] {
                        ui.tab(&manager, false);
                        assert_eq!(ui.cycle(&manager, backwards).len(), count);
                    }
                    assert!(
                        manager.request.is_none()
                            && manager.profiles.catalog() == &manager.saved.profiles
                    );
                    assert!(!root.0.join("llama-runtime").exists());
                }
            }
        }
    }
}

#[test]
fn managed_picker_tab_discards_choice_and_test_finish_and_parent_save_are_separate() {
    let root = crate::snippets::tests::Profile::new();
    for mode in modes() {
        let mut manager = managed(&root.0, mode, false, false, ReasoningControls::DefaultOnly);
        let mut ui = Ui::new(Size::new(760.0, 480.0));
        footer(&mut manager, &mut ui, Action::Next, 1);
        assert!(manager.profiles.wizard_step() == Some(Step::Model));
        footer(&mut manager, &mut ui, Action::Next, 1);
        assert!(manager.profiles.wizard_step() == Some(Step::Model));
        focus_setting(
            &mut ui,
            &manager,
            Setting::Profile(ProfileSetting::ManagedModel),
        );
        assert!(ui.press(&manager, Named::Space, false).0.is_empty());
        assert!(ui.press(&manager, Named::End, false).0.is_empty());
        ui.tab(&manager, false);
        assert!(manager.profiles.selected().unwrap().model.is_empty());
        focus_setting(
            &mut ui,
            &manager,
            Setting::Profile(ProfileSetting::ManagedModel),
        );
        ui.press(&manager, Named::Space, false);
        ui.press(&manager, Named::Home, false);
        let messages = ui.press(&manager, Named::Enter, false).0;
        assert!(matches!(
            messages.as_slice(),
            [M::Profiles(Message::ManagedModel(_))]
        ));
        let task = manager.update(messages.into_iter().next().unwrap());
        settle(&mut manager, &mut ui, task);
        assert_eq!(
            manager.profiles.selected().unwrap().model,
            format!("{:032x}", 1)
        );
        assert!(manager.profiles.selected().unwrap().vision == Vision::Disabled);
        footer(&mut manager, &mut ui, Action::Next, 1);
        send(
            &mut manager,
            &mut ui,
            Message::Edit(Field::Name, "Managed wizard fixture".into()),
        );
        footer(&mut manager, &mut ui, Action::Back, 2);
        assert_eq!(
            manager.profiles.selected().unwrap().model,
            format!("{:032x}", 1)
        );
        footer(&mut manager, &mut ui, Action::Next, 1);
        footer(&mut manager, &mut ui, Action::Next, 1);
        assert!(manager.profiles.wizard_step() == Some(Step::Test));
        focus_setting(&mut ui, &manager, Setting::WizardTest);
        assert!(
            ui.press_event(&manager, Named::Space, false, true)
                .0
                .is_empty()
        );
        assert!(matches!(
            ui.press(&manager, Named::Space, false).0.as_slice(),
            [M::Profiles(Message::Test)]
        ));
        assert!(manager.request.is_none()); // Inspect the explicit action without dispatching inference.
        footer(&mut manager, &mut ui, Action::Finish, 1);
        assert!(
            manager.dirty()
                && manager.saved.profiles.entries().count() == 0
                && manager.profiles.catalog().entries().count() == 1
        );
        assert!(!root.0.join("ai-manager.json").exists() && !root.0.join("llama-runtime").exists());
    }
}

#[test]
fn managed_loading_and_read_only_states_reject_selection_and_keep_cancel_reachable() {
    let root = crate::snippets::tests::Profile::new();
    for mode in modes() {
        let mut manager = managed(&root.0, mode, true, false, ReasoningControls::DefaultOnly);
        manager.profiles.set_wizard_step(Step::Model);
        let mut ui = Ui::new(Size::new(760.0, 480.0));
        let before = manager.profiles.selected().unwrap().clone();
        send(
            &mut manager,
            &mut ui,
            Message::ManagedModel(format!("{:032x}", 1)),
        );
        assert!(manager.profiles.selected() == Some(&before));
        let picker = manager
            .revealed
            .control_id(Setting::Profile(ProfileSetting::ManagedModel));
        assert!(
            ui.probe(&manager)
                .iter()
                .all(|item| item.id != Some(picker.clone()))
        );
        manager.editable = false;
        assert_eq!(ui.probe(&manager).len(), 2); // Search and Cancel wizard.
        send(
            &mut manager,
            &mut ui,
            Message::ManagedModel(format!("{:032x}", 2)),
        );
        assert!(manager.profiles.selected() == Some(&before));
        footer(&mut manager, &mut ui, Action::Cancel, 1);
        assert!(
            !manager.profile_wizard_open()
                && manager.profiles.catalog().entries().count() == 0
                && manager.request.is_none()
        );
    }
}
