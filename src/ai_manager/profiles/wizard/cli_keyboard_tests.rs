use super::*;
use crate::ai_manager::profiles::{CliAction, ConnectionMode};

fn cli(root: &Path) -> Manager {
    let mut manager = fixture(root);
    let _ = manager.update(M::Profiles(Message::ConnectionMode(ConnectionMode::Cli)));
    manager
}

fn action(manager: &Manager, ui: &mut Ui, matches: impl Fn(&Message) -> bool) -> M {
    let count = ui.probe(manager).len();
    for _ in 0..=count {
        ui.tab(manager, false);
        let messages = ui.press(manager, Named::Enter, false).0;
        if let [M::Profiles(message)] = messages.as_slice()
            && matches(message)
        {
            assert!(
                ui.press_event(manager, Named::Enter, false, true)
                    .0
                    .is_empty()
            );
            return messages.into_iter().next().unwrap();
        }
    }
    panic!("conditional CLI action was not reachable by keyboard");
}

fn apply(manager: &mut Manager, ui: &mut Ui, message: M) {
    let task = manager.update(message);
    settle(manager, ui, task);
}

#[test]
fn cli_presets_and_argument_actions_cycle_visibly_without_implicit_work() {
    let root = crate::snippets::tests::Profile::new();
    for size in [Size::new(760.0, 480.0), Size::new(1120.0, 800.0)] {
        for preset in [
            CliAction::LiteralArguments,
            CliAction::LmStudioPreset {
                loaded_model: false,
            },
            CliAction::LmStudioPreset { loaded_model: true },
            CliAction::CodexPreset,
            CliAction::MiniMaxPreset,
        ] {
            let mut manager = cli(&root.0);
            let mut ui = Ui::new(size);
            send(&mut manager, &mut ui, Message::Cli(preset));
            let count = ui.probe(&manager).len();
            assert!(
                count >= 14,
                "all CLI buttons and the provider picker need a focus stop"
            );
            for backwards in [false, true] {
                ui.tab(&manager, false);
                assert_eq!(ui.cycle(&manager, backwards).len(), count);
            }
            assert!(manager.request.is_none());
            assert!(manager.profiles.selected().unwrap().cli_program().is_err());
            assert!(manager.profiles.catalog() == &manager.saved.profiles);
        }
    }
}

#[test]
fn keyboard_presets_add_remove_arguments_and_region_changes_need_explicit_actions() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = cli(&root.0);
    let mut ui = Ui::new(Size::new(760.0, 480.0));
    let preset = action(&manager, &mut ui, |m| {
        matches!(
            m,
            Message::Cli(CliAction::LmStudioPreset { loaded_model: true })
        )
    });
    apply(&mut manager, &mut ui, preset);
    assert!(manager.profiles.selected().unwrap().model.is_empty());
    let add = action(&manager, &mut ui, |m| {
        matches!(m, Message::Cli(CliAction::AddArgument))
    });
    apply(&mut manager, &mut ui, add);
    let remove = action(&manager, &mut ui, |m| {
        matches!(m, Message::Cli(CliAction::RemoveArgument(_)))
    });
    apply(&mut manager, &mut ui, remove);
    let minimax = action(&manager, &mut ui, |m| {
        matches!(m, Message::Cli(CliAction::MiniMaxPreset))
    });
    apply(&mut manager, &mut ui, minimax);
    let region = action(&manager, &mut ui, |m| {
        matches!(m, Message::Cli(CliAction::MiniMaxRegion(_)))
    });
    apply(&mut manager, &mut ui, region);
    let literal = action(&manager, &mut ui, |m| {
        matches!(m, Message::Cli(CliAction::LiteralArguments))
    });
    apply(&mut manager, &mut ui, literal);
    assert!(
        manager.request.is_none() && manager.profiles.selected().unwrap().cli_program().is_err()
    );
}

#[test]
fn cli_provider_picker_tab_cancels_pending_selection_and_search_targets_are_focusable() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = cli(&root.0);
    let mut ui = Ui::new(Size::new(760.0, 480.0));
    for setting in [
        ProfileSetting::CliProvider,
        ProfileSetting::CliPresets,
        ProfileSetting::CliAddArgument,
        ProfileSetting::CliReview,
    ] {
        let task = manager.update(M::Search(setting.title().into()));
        settle(&mut manager, &mut ui, task);
        let task = manager.open_page(crate::ai_manager::search::Target::Setting(
            Setting::Profile(setting),
        ));
        settle(&mut manager, &mut ui, task);
        assert_eq!(
            ui.focused(&manager).1,
            Some(manager.revealed.control_id(Setting::Profile(setting)))
        );
        if setting == ProfileSetting::CliProvider {
            let before = manager.profiles.selected().unwrap().clone();
            assert!(ui.press(&manager, Named::Space, false).0.is_empty());
            assert!(ui.press(&manager, Named::End, false).0.is_empty());
            ui.tab(&manager, false);
            assert!(manager.profiles.selected() == Some(&before));
        }
    }
    assert!(manager.request.is_none());
}

#[test]
fn executable_review_back_approval_and_fixed_test_remain_separate_in_the_wizard() {
    let root = crate::snippets::tests::Profile::new();
    let executable = crate::local_ai::cli::fixture_executable(&root.0);
    let mut manager = cli(&root.0);
    let mut ui = Ui::new(Size::new(760.0, 480.0));
    send(
        &mut manager,
        &mut ui,
        Message::Cli(CliAction::LmStudioPreset { loaded_model: true }),
    );
    send(
        &mut manager,
        &mut ui,
        Message::Cli(CliAction::Path(executable.to_str().unwrap().into())),
    );
    footer(&mut manager, &mut ui, Action::Next, 1);
    assert!(manager.profiles.wizard_step() == Some(Step::Connection));
    for approve in [false, true] {
        let inspect = action(&manager, &mut ui, |m| {
            matches!(m, Message::Cli(CliAction::Inspect))
        });
        let task = manager.update(inspect);
        for message in ui.collect(&manager, task) {
            assert!(matches!(
                message,
                M::Profiles(Message::Cli(CliAction::Inspected(_)))
            ));
            let task = manager.update(message);
            settle(&mut manager, &mut ui, task);
        }
        assert!(!root.0.join("fixture-stdin").exists());
        assert_eq!(
            manager.profiles.status.as_deref(),
            Some("Review the executable and arguments, then approve or go back.")
        );
        assert!(manager.profiles.selected().unwrap().cli_program().is_err());
        for backwards in [false, true] {
            ui.tab(&manager, false);
            ui.cycle(&manager, backwards);
        }
        if approve {
            let approval = action(&manager, &mut ui, |m| {
                matches!(m, Message::Cli(CliAction::Approve))
            });
            apply(&mut manager, &mut ui, approval);
            assert!(manager.profiles.selected().unwrap().cli_program().is_ok());
        } else {
            let back = action(&manager, &mut ui, |m| {
                matches!(m, Message::Cli(CliAction::Back))
            });
            apply(&mut manager, &mut ui, back);
            assert!(manager.profiles.selected().unwrap().cli_program().is_err());
        }
    }
    footer(&mut manager, &mut ui, Action::Next, 1);
    footer(&mut manager, &mut ui, Action::Next, 1);
    footer(&mut manager, &mut ui, Action::Next, 1);
    assert!(manager.profiles.wizard_step() == Some(Step::Test));
    focus_setting(&mut ui, &manager, Setting::WizardTest);
    assert!(matches!(
        ui.press(&manager, Named::Space, false).0.as_slice(),
        [M::Profiles(Message::Test)]
    ));
    assert!(!root.0.join("fixture-stdin").exists());
    footer(&mut manager, &mut ui, Action::Finish, 1);
    assert!(manager.dirty() && manager.saved.profiles.entries().count() == 0);
    assert!(manager.profiles.catalog().entries().count() == 1);
    assert!(!root.0.join("fixture-stdin").exists());
}

#[test]
fn non_http_candidates_cancel_scan_and_reject_stale_discovery_actions() {
    let root = crate::snippets::tests::Profile::new();
    for mode in [
        ConnectionMode::Cli,
        ConnectionMode::Managed,
        ConnectionMode::ManagedMlx,
        ConnectionMode::RemoteOpenAi,
        ConnectionMode::RemoteOpenAiExact,
        ConnectionMode::MiniMaxNative,
        ConnectionMode::Anthropic,
        ConnectionMode::AnthropicExact,
        ConnectionMode::LoopbackAnthropic,
    ] {
        if mode == ConnectionMode::ManagedMlx && !crate::local_ai::mlx_runtime::supported() {
            continue;
        }
        let mut manager = fixture(&root.0);
        let ticket = Arc::new(());
        manager.profiles.wizard.as_mut().unwrap().scan = Some(Scan::Pending {
            ticket: ticket.clone(),
            _cancel: local_ai::Cancel::test_handle(),
        });
        manager.profiles.select_connection_mode(mode);
        let wizard = manager.profiles.wizard.as_ref().unwrap();
        assert!(!wizard.can_scan() && wizard.scan.is_none());
        assert!(
            manager
                .profiles
                .wizard_search_settings(true)
                .all(|s| s != Setting::WizardScan)
        );
        assert!(iced_runtime::task::into_stream(manager.profiles.scan_wizard_servers()).is_none());
        let servers = Arc::new(vec![LocalModelServer {
            endpoint: "127.0.0.1:12400".parse().unwrap(),
            models: Ok(vec!["stale-model".into()]),
        }]);
        manager.profiles.finish_wizard_scan(
            ScanResult {
                ticket,
                result: Ok(servers.clone()),
            },
            true,
        );
        assert!(manager.profiles.wizard.as_ref().unwrap().scan.is_none());
        let before = manager.profiles.selected().unwrap().clone();
        manager.profiles.wizard.as_mut().unwrap().scan = Some(Scan::Complete(servers));
        manager
            .profiles
            .update_wizard(Action::UseServer("127.0.0.1:12400".parse().unwrap()));
        assert!(manager.profiles.selected() == Some(&before));
        assert!(manager.request.is_none());
    }
    for mode in [
        ConnectionMode::External,
        ConnectionMode::LmStudio,
        ConnectionMode::LmStudioCompatible,
    ] {
        let mut manager = fixture(&root.0);
        manager.profiles.select_connection_mode(mode);
        assert!(manager.profiles.wizard.as_ref().unwrap().can_scan());
        assert!(
            manager
                .profiles
                .wizard_search_settings(true)
                .any(|s| s == Setting::WizardScan)
        );
    }
}

#[test]
fn clearing_validation_status_after_adding_an_argument_retains_the_action_focus() {
    let root = crate::snippets::tests::Profile::new();
    for size in [Size::new(760.0, 480.0), Size::new(1120.0, 800.0)] {
        let mut manager = cli(&root.0);
        let mut ui = Ui::new(size);
        send(
            &mut manager,
            &mut ui,
            Message::Cli(CliAction::LmStudioPreset { loaded_model: true }),
        );
        manager.profiles.status = Some("Review and approve the CLI executable first.".into());
        let setting = Setting::Profile(ProfileSetting::CliAddArgument);
        let task = manager.open_page(crate::ai_manager::search::Target::Setting(setting));
        settle(&mut manager, &mut ui, task);
        assert_eq!(
            ui.focused(&manager).1,
            Some(manager.revealed.control_id(setting))
        );
        let messages = ui.press(&manager, Named::Space, false).0;
        assert!(matches!(
            messages.as_slice(),
            [M::Profiles(Message::Cli(CliAction::AddArgument))]
        ));
        apply(&mut manager, &mut ui, messages.into_iter().next().unwrap());
        assert!(manager.profiles.status.is_none());
        assert_eq!(
            ui.focused(&manager).1,
            Some(manager.revealed.control_id(setting))
        );
        ui.tab(&manager, true);
        assert!(matches!(
            ui.press(&manager, Named::Space, false).0.as_slice(),
            [M::Profiles(Message::Cli(CliAction::RemoveArgument(4)))]
        ));
        assert!(manager.request.is_none());
        send(
            &mut manager,
            &mut ui,
            Message::Cli(CliAction::LmStudioPreset { loaded_model: true }),
        );
        let setting = Setting::Profile(ProfileSetting::CliArguments);
        let task = manager.open_page(crate::ai_manager::search::Target::Setting(setting));
        settle(&mut manager, &mut ui, task);
        assert_eq!(
            ui.focused(&manager).1,
            Some(manager.revealed.control_id(setting))
        );
        send(
            &mut manager,
            &mut ui,
            Message::Cli(CliAction::Argument(0, "edited-command".into())),
        );
        assert_eq!(
            ui.focused(&manager).1,
            Some(manager.revealed.control_id(setting))
        );
        assert!(manager.request.is_none());
    }
}
