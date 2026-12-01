use super::*;
use crate::ai_manager::local::navigation_tests::Ui;
use crate::ai_manager::profiles::{ConnectionMode, wizard};
use crate::ai_manager::{Configuration, Dialog as Manager, Message as M};
use iced::{Size, keyboard::key::Named};

fn focus(manager: &Manager, ui: &mut Ui, id: iced::widget::Id) {
    for _ in 0..=ui.probe(manager).len() {
        ui.tab(manager, false);
        if ui.focused(manager).1 == Some(id.clone()) {
            return;
        }
    }
    panic!("discovery picker was not reachable");
}
fn action(manager: &Manager, ui: &mut Ui, matches: impl Fn(&Action) -> bool) -> Message {
    for _ in 0..=ui.probe(manager).len() {
        ui.tab(manager, false);
        let messages = ui.press(manager, Named::Enter, false).0;
        if let [M::Profiles(Message::Cli(CliAction::Discovery(action)))] = messages.as_slice()
            && matches(action)
        {
            assert!(
                ui.press_event(manager, Named::Enter, false, true)
                    .0
                    .is_empty()
            );
            let M::Profiles(message) = messages.into_iter().next().unwrap() else {
                unreachable!()
            };
            return message;
        }
    }
    panic!("discovery action was not reachable");
}

#[test]
fn discovery_choices_and_load_review_have_separate_visible_keyboard_actions() {
    let root = crate::snippets::tests::Profile::new();
    for size in [Size::new(760.0, 480.0), Size::new(1120.0, 800.0)] {
        for list in [ModelList::Loaded, ModelList::Downloaded] {
            let mut manager = Manager::new(
                Arc::new(Configuration::default()),
                root.0.clone(),
                Vec::new(),
                true,
                None,
            );
            manager.open_profile_wizard_for_test();
            manager.profiles.select_connection_mode(ConnectionMode::Cli);
            let _ = manager.profiles.update_cli(
                CliAction::LmStudioPreset { loaded_model: true },
                true,
                None,
            );
            let path = root.0.join(format!(
                "native-lms-fixture{}",
                std::env::consts::EXE_SUFFIX
            ));
            manager
                .profiles
                .selected_mut()
                .unwrap()
                .cli
                .as_mut()
                .unwrap()
                .path = path.to_str().unwrap().into();
            let ticket = Arc::new(Ticket {
                profile_id: manager.profiles.selected().unwrap().id,
                path: path.to_str().unwrap().into(),
                list,
                root: root.0.clone(),
                model_choice: iced::widget::Id::unique(),
                load_choice: iced::widget::Id::unique(),
            });
            manager.profiles.cli_discovery = Some(State {
                ticket: ticket.clone(),
                phase: Phase::Choices(Choices {
                    models: Arc::new(cli::Discovered::fixture(
                        vec!["openai/gpt-oss-20b".into()],
                        path,
                        root.0.clone(),
                        list,
                    )),
                    load_selection: None,
                }),
            });
            let mut ui = Ui::new(size);
            for backwards in [false, true] {
                ui.tab(&manager, false);
                ui.cycle(&manager, backwards);
            }
            focus(&manager, &mut ui, ticket.model_choice.clone());
            let before = manager.profiles.selected().unwrap().clone();
            assert!(ui.press(&manager, Named::Space, false).0.is_empty());
            assert!(ui.press(&manager, Named::End, false).0.is_empty());
            ui.tab(&manager, false);
            assert!(manager.profiles.selected() == Some(&before));
            if list == ModelList::Downloaded {
                focus(&manager, &mut ui, ticket.load_choice.clone());
                ui.press(&manager, Named::Space, false);
                ui.press(&manager, Named::End, false);
                let messages = ui.press(&manager, Named::Enter, false).0;
                assert!(matches!(
                    messages.as_slice(),
                    [M::Profiles(Message::Cli(CliAction::Discovery(
                        Action::SelectLoad(_, _)
                    )))]
                ));
                let task = manager.update(messages.into_iter().next().unwrap());
                assert!(ui.collect(&manager, task).is_empty());
                let review = action(&manager, &mut ui, |a| matches!(a, Action::ReviewLoad(..)));
                let task = manager.update(M::Profiles(review));
                assert!(ui.collect(&manager, task).is_empty());
                for backwards in [false, true] {
                    ui.tab(&manager, false);
                    ui.cycle(&manager, backwards);
                }
                // Inspect the load command message, then use the distinct Back action instead.
                assert!(matches!(
                    action(&manager, &mut ui, |a| matches!(a, Action::Load(_))),
                    Message::Cli(CliAction::Discovery(Action::Load(_)))
                ));
                let back = action(&manager, &mut ui, |a| matches!(a, Action::BackFromLoad(_)));
                let task = manager.update(M::Profiles(back));
                assert!(ui.collect(&manager, task).is_empty());
                assert!(matches!(
                    manager.profiles.cli_discovery.as_ref().unwrap().phase,
                    Phase::Choices(_)
                ));
            }
            assert!(
                manager.request.is_none()
                    && manager.profiles.wizard_step() == Some(wizard::Step::Connection)
            );
            assert!(!root.0.join("fixture-loaded-model").exists());
        }
    }
}
