use super::*;
use crate::settings_search::test_input;
use iced::advanced::{clipboard, widget::Operation, widget::operation};
use iced::keyboard::{self, Key, Location, Modifiers, key, key::Named};
use iced::{Event, Font, Rectangle, Renderer, Size, Vector, event, mouse};
use iced_runtime::{UserInterface, user_interface::Cache};

struct Ui {
    renderer: Renderer,
    cache: Cache,
    size: Size,
    sftp: bool,
    keys: Vec<KeyChoice>,
    logging_allowed: bool,
    vault: Option<VaultWindow>,
}

#[derive(Default)]
struct Probe {
    focused: Vec<(Option<widget::Id>, Rectangle)>,
    viewport: Option<(Rectangle, Vector)>,
    scroll: Option<widget::Id>,
}

impl Operation for Probe {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn focusable(
        &mut self,
        id: Option<&widget::Id>,
        bounds: Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        if state.is_focused() {
            self.focused.push((id.cloned(), bounds));
        }
    }

    fn scrollable(
        &mut self,
        id: Option<&widget::Id>,
        bounds: Rectangle,
        _: Rectangle,
        translation: Vector,
        _: &mut dyn operation::Scrollable,
    ) {
        if id == self.scroll.as_ref() {
            self.viewport = Some((bounds, translation));
        }
    }
}

impl Ui {
    fn new(size: Size, sftp: bool) -> Self {
        Self {
            renderer: Renderer::new(Font::DEFAULT, 16.0.into()),
            cache: Cache::default(),
            size,
            sftp,
            logging_allowed: true,
            vault: None,
            keys: vec![
                KeyChoice {
                    id: 101,
                    name: "First fixture key".into(),
                },
                KeyChoice {
                    id: 202,
                    name: "Second fixture key".into(),
                },
            ],
        }
    }

    fn apply(&mut self, form: &SshDialog, task: Task<Message>) {
        let mut ui = UserInterface::build(
            form.view_for(
                self.sftp,
                self.logging_allowed,
                &self.keys,
                self.vault.as_ref(),
            ),
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        test_input::apply(&mut ui, &self.renderer, task);
        self.cache = ui.into_cache();
    }

    fn probe(&mut self, form: &SshDialog) -> Probe {
        let mut ui = UserInterface::build(
            form.view_for(
                self.sftp,
                self.logging_allowed,
                &self.keys,
                self.vault.as_ref(),
            ),
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let mut probe = Probe {
            scroll: Some(form.navigation.viewport.clone()),
            ..Probe::default()
        };
        ui.operate(&self.renderer, &mut probe);
        self.cache = ui.into_cache();
        probe
    }

    fn focus(&mut self, form: &SshDialog, id: &widget::Id) {
        self.apply(
            form,
            widget::operation::focus(id.clone()).chain(
                crate::workspace::dialog_design::scroll::reveal_focused(
                    form.navigation.scope.clone(),
                    form.navigation.viewport.clone(),
                ),
            ),
        );
    }

    fn press(&mut self, form: &SshDialog, named: Named) -> Vec<Message> {
        self.key(form, Key::Named(named), None)
    }

    fn key(&mut self, form: &SshDialog, key: Key, text: Option<&str>) -> Vec<Message> {
        let mut ui = UserInterface::build(
            form.view_for(
                self.sftp,
                self.logging_allowed,
                &self.keys,
                self.vault.as_ref(),
            ),
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let messages = test_input::press(&mut ui, &mut self.renderer, key, text);
        self.cache = ui.into_cache();
        messages
    }

    fn tab(&mut self, form: &SshDialog, backwards: bool) {
        let mut ui = UserInterface::build(
            form.view_for(
                self.sftp,
                self.logging_allowed,
                &self.keys,
                self.vault.as_ref(),
            ),
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let mut messages = Vec::new();
        let (_, status) = ui.update(
            &[Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(Named::Tab),
                modified_key: Key::Named(Named::Tab),
                physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
                location: Location::Standard,
                modifiers: if backwards {
                    Modifiers::SHIFT
                } else {
                    Modifiers::empty()
                },
                text: Some("\t".into()),
                repeat: false,
            })],
            mouse::Cursor::Unavailable,
            &mut self.renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        assert_eq!(status, [event::Status::Ignored]);
        assert!(messages.is_empty());
        self.cache = ui.into_cache();
        self.apply(form, form.focus_next(backwards));
    }

    fn assert_focus(&mut self, form: &SshDialog, id: &widget::Id) {
        let probe = self.probe(form);
        assert_eq!(probe.focused.len(), 1);
        assert_eq!(probe.focused[0].0.as_ref(), Some(id));
        self.assert_visible(&probe);
    }

    fn assert_visible(&self, probe: &Probe) {
        assert_eq!(probe.focused.len(), 1);
        let row = probe.focused[0].1;
        let (viewport, translation) = probe.viewport.unwrap();
        assert!(
            row.y >= viewport.y + translation.y - 1.0,
            "{row:?} {viewport:?} {translation:?}"
        );
        assert!(
            row.y + row.height <= viewport.y + viewport.height + translation.y + 1.0,
            "{row:?} {viewport:?} {translation:?}"
        );
    }
}

#[test]
fn logging_keyboard_edits_reveal_dynamic_fields_and_keep_connect_separate() {
    use crate::terminal_logging::{Edit, Format};
    let log_folder = std::env::temp_dir().join("kortty-log-fixture");
    let log_folder = log_folder.to_str().unwrap();
    for size in [Size::new(1000.0, 640.0), Size::new(640.0, 400.0)] {
        let mut form = dialog();
        let mut ui = Ui::new(size, false);
        ui.focus(&form, &form.navigation.isolation);
        ui.tab(&form, false);
        let enabled = ui.probe(&form).focused[0].0.clone().unwrap();
        assert_ne!(enabled, form.navigation.connect);
        let messages = ui.press(&form, Named::Space);
        assert!(matches!(
            messages.as_slice(),
            [Message::Logging(Edit::Enabled(true))]
        ));
        for message in messages {
            form.update(message);
        }
        ui.assert_focus(&form, &enabled);
        ui.tab(&form, false);
        let folder = ui.probe(&form).focused[0].0.clone().unwrap();
        let messages = ui.key(&form, Key::Character("r".into()), Some("r"));
        assert!(
            matches!(messages.as_slice(), [Message::Logging(Edit::Folder(value))] if value == "r")
        );
        for message in messages {
            form.update(message);
        }
        assert!(form.logging_config().is_err());
        assert!(!form.can_connect());
        form.update(Message::Logging(Edit::Folder(log_folder.into())));
        ui.tab(&form, false);
        let format = ui.probe(&form).focused[0].0.clone().unwrap();
        assert!(ui.press(&form, Named::Space).is_empty());
        assert!(ui.press(&form, Named::End).is_empty());
        assert!(ui.press(&form, Named::Escape).is_empty());
        ui.assert_focus(&form, &format);
        assert!(ui.press(&form, Named::Space).is_empty());
        assert!(ui.press(&form, Named::End).is_empty());
        let messages = ui.press(&form, Named::Enter);
        assert!(matches!(
            messages.as_slice(),
            [Message::Logging(Edit::Format(Format::Json))]
        ));
        for message in messages {
            form.update(message);
        }
        ui.tab(&form, false);
        let compress = ui.probe(&form).focused[0].0.clone().unwrap();
        let messages = ui.press(&form, Named::Enter);
        assert!(matches!(
            messages.as_slice(),
            [Message::Logging(Edit::Compress(false))]
        ));
        for message in messages {
            form.update(message);
        }
        ui.tab(&form, true);
        ui.assert_focus(&form, &format);
        ui.tab(&form, true);
        ui.assert_focus(&form, &folder);
        ui.tab(&form, true);
        ui.assert_focus(&form, &enabled);
        let messages = ui.press(&form, Named::Enter);
        assert!(matches!(
            messages.as_slice(),
            [Message::Logging(Edit::Enabled(false))]
        ));
        for message in messages {
            form.update(message);
        }
        ui.tab(&form, false);
        ui.assert_focus(&form, &form.navigation.connect);
        ui.tab(&form, true);
        ui.assert_focus(&form, &enabled);
        let messages = ui.press(&form, Named::Space);
        for message in messages {
            form.update(message);
        }
        ui.tab(&form, false);
        ui.assert_focus(&form, &folder);
        ui.tab(&form, false);
        ui.assert_focus(&form, &format);
        ui.tab(&form, false);
        ui.assert_focus(&form, &compress);
        assert!(form.can_connect());
        let saved = serde_json::to_value(form.logging_config().unwrap()).unwrap();
        assert_eq!(saved["folder"], log_folder);
        assert_eq!(saved["format"], "json");
        assert_eq!(saved["compress"], false);
        assert_eq!(form.target.password.as_str(), "target-draft");
        assert_eq!(form.jump.as_ref().unwrap().password.as_str(), "jump-draft");
        ui.tab(&form, false);
        ui.assert_focus(&form, &form.navigation.connect);
        assert!(matches!(
            ui.press(&form, Named::Enter).as_slice(),
            [Message::Connect]
        ));
    }
}

#[test]
fn ineligible_and_sftp_logging_controls_never_enter_the_focus_cycle() {
    use crate::terminal_logging::Edit;
    for size in [Size::new(1000.0, 640.0), Size::new(640.0, 400.0)] {
        for (sftp, allowed) in [(false, false), (true, false), (true, true)] {
            let mut form = dialog();
            form.update(Message::Logging(Edit::Enabled(true)));
            let config = serde_json::to_value(form.logging_config().unwrap()).unwrap();
            let mut ui = Ui::new(size, sftp);
            ui.logging_allowed = allowed;
            ui.focus(&form, &form.navigation.isolation);
            ui.tab(&form, false);
            ui.assert_focus(&form, &form.navigation.connect);
            ui.tab(&form, true);
            ui.assert_focus(&form, &form.navigation.isolation);
            assert_eq!(
                serde_json::to_value(form.logging_config().unwrap()).unwrap(),
                config
            );
        }
    }
}

fn dialog() -> SshDialog {
    let target = LoginTarget {
        host: "target.fixture.invalid".into(),
        port: 2222,
        username: "target-user".into(),
    };
    let jump = LoginTarget {
        host: "jump.fixture.invalid".into(),
        port: 2223,
        username: "jump-user".into(),
    };
    let mut form = SshDialog::with_target(TerminalProfile::Xterm, &target, Some(&jump))
        .with_isolation(IsolationLevel::Process, IsolationLevel::None);
    form.update(Message::Target(LoginMessage::Password(Password::new(
        "target-draft".into(),
    ))));
    form.update(Message::Jump(LoginMessage::Password(Password::new(
        "jump-draft".into(),
    ))));
    assert!(form.can_connect());
    form
}

#[test]
fn temporary_key_and_vault_actions_keep_target_and_jump_separate() {
    use kortty_vault::{TemporarySshKeyOptions, Vault};
    for size in [Size::new(1000.0, 640.0), Size::new(640.0, 400.0)] {
        for sftp in [false, true] {
            let scratch = tempfile::tempdir().unwrap();
            let path = scratch.path().join("vault.bin");
            let mut vault =
                Vault::create(&path, &crate::vault_window::test_vault_password()[..]).unwrap();
            let mut form = dialog();
            let mut ids = Vec::new();
            for login in std::iter::once(&mut form.target).chain(form.jump.iter_mut()) {
                let endpoint = login.endpoint().unwrap();
                let id=vault.save_temporary_ssh_key("Fixture".into(),(&endpoint.host,endpoint.port,&endpoint.username),TemporarySshKeyOptions { minutes:60,automatic:false },Secret::new("-----BEGIN OPENSSH PRIVATE KEY-----\nfixture-only\n-----END OPENSSH PRIVATE KEY-----".into())).unwrap();
                login.temporary_key = Some(temporary_key::Form::with_minutes(60));
                login.saved_temporary_key = Some(id.clone());
                login.update(LoginMessage::Authentication(Method::TemporaryKey));
                ids.push(id);
            }
            let mut ui = Ui::new(size, sftp);
            ui.vault = Some(VaultWindow::with_unlocked_fixture(path, vault));
            for jump in [false, true] {
                let login = if jump {
                    form.jump.as_ref().unwrap()
                } else {
                    &form.target
                };
                let (credential, paste, saved) = (
                    login.credential_field.clone(),
                    login.paste_key_field.clone(),
                    login.saved_key_field.clone(),
                );
                ui.focus(&form, &credential);
                ui.tab(&form, false);
                ui.assert_focus(&form, &paste);
                let messages = ui.press(&form, Named::Enter);
                assert!(
                    matches!(messages.as_slice(),[Message::PasteJumpTemporaryKey] if jump)
                        || matches!(messages.as_slice(),[Message::PasteTemporaryKey] if !jump)
                );
                ui.tab(&form, false);
                ui.assert_focus(&form, &saved);
                let messages = ui.press(&form, Named::Space);
                assert!(
                    matches!(messages.as_slice(),[Message::Jump(LoginMessage::UseSavedTemporaryKey)] if jump)
                        || matches!(messages.as_slice(),[Message::Target(LoginMessage::UseSavedTemporaryKey)] if !jump)
                );
                for message in messages {
                    form.update(message);
                }
                ui.assert_focus(&form, &saved);
                ui.tab(&form, true);
                ui.assert_focus(&form, &paste);
            }
            let [target, jump] = form.saved_temporary_key_statuses(ui.vault.as_ref());
            assert!(form.can_connect_with_saved_temporary_keys(target, jump));
            ui.focus(&form, &form.navigation.cancel);
            ui.tab(&form, false);
            ui.assert_focus(&form, &form.navigation.vault);
            assert!(matches!(
                ui.press(&form, Named::Enter).as_slice(),
                [Message::OpenVault]
            ));
            ui.tab(&form, false);
            ui.assert_focus(&form, &form.target.host_field);
            let request = form.take_request().unwrap();
            assert!(
                matches!(request.target.auth,Authentication::VaultTemporaryKey {id,automatic:false} if id==ids[0])
            );
            assert!(
                matches!(request.jump.unwrap().auth,Authentication::VaultTemporaryKey {id,automatic:false} if id==ids[1])
            );
        }
    }
}

#[test]
fn fixed_route_authentication_without_an_input_receives_method_focus() {
    for size in [Size::new(1000.0, 640.0), Size::new(640.0, 400.0)] {
        for method in [Method::KeyboardInteractive, Method::VaultPassword] {
            let mut form = dialog().with_fixed_route();
            form.target.stored_password = Some("fixture-reference".into());
            form.update(Message::Target(LoginMessage::Authentication(method)));
            let mut ui = Ui::new(size, false);
            ui.apply(&form, form.focus());
            ui.assert_focus(&form, &form.target.method_field);
            assert!(ui.press(&form, Named::Space).is_empty());
            assert!(ui.press(&form, Named::Escape).is_empty());
            ui.assert_focus(&form, &form.target.method_field);
        }
    }
}

#[test]
fn isolation_tab_reveals_both_directions_and_menu_escape_preserves_the_draft() {
    for size in [Size::new(1000.0, 640.0), Size::new(640.0, 400.0)] {
        for sftp in [false, true] {
            let form = dialog();
            let mut ui = Ui::new(size, sftp);
            ui.apply(&form, form.focus());
            ui.assert_focus(&form, &form.target.host_field);
            for step in 0..64 {
                ui.tab(&form, false);
                let probe = ui.probe(&form);
                ui.assert_visible(&probe);
                if probe.focused[0].0.as_ref() == Some(&form.navigation.isolation) {
                    if size.height <= 400.0 {
                        assert!(probe.viewport.unwrap().1.y > 0.0);
                    }
                    break;
                }
                assert!(step < 63, "Tab must reach isolation");
            }
            assert!(ui.press(&form, Named::Space).is_empty());
            assert!(ui.press(&form, Named::ArrowUp).is_empty());
            assert!(ui.press(&form, Named::Escape).is_empty());
            ui.assert_focus(&form, &form.navigation.isolation);
            assert_eq!(form.target.host, "target.fixture.invalid");
            assert_eq!(form.target.password.as_str(), "target-draft");
            assert_eq!(form.jump.as_ref().unwrap().password.as_str(), "jump-draft");

            ui.tab(&form, false);
            if !sftp {
                ui.tab(&form, false);
            }
            ui.assert_focus(&form, &form.navigation.connect);
            ui.tab(&form, true);
            if !sftp {
                ui.tab(&form, true);
            }
            ui.assert_focus(&form, &form.navigation.isolation);
            ui.focus(&form, &form.navigation.cancel);
            ui.tab(&form, false);
            ui.assert_focus(&form, &form.target.host_field);
            ui.tab(&form, true);
            ui.assert_focus(&form, &form.navigation.cancel);
        }
    }
}

#[test]
fn isolation_menu_commit_keeps_connect_separate_and_skips_unavailable_choices() {
    for sftp in [false, true] {
        let mut form = dialog();
        let mut ui = Ui::new(Size::new(640.0, 400.0), sftp);
        ui.focus(&form, &form.navigation.isolation);
        assert!(ui.press(&form, Named::Space).is_empty());
        assert!(ui.press(&form, Named::Home).is_empty());
        let messages = ui.press(&form, Named::Enter);
        assert!(matches!(
            messages.as_slice(),
            [Message::Isolation(IsolationLevel::None)]
        ));
        for message in messages {
            form.update(message);
        }
        assert_eq!(form.isolation, IsolationLevel::None);
        assert!(form.require_minimum_isolation(IsolationLevel::Process));
        assert!(ui.press(&form, Named::Space).is_empty());
        assert!(ui.press(&form, Named::End).is_empty());
        let messages = ui.press(&form, Named::Enter);
        assert!(
            matches!(messages.as_slice(), [Message::Isolation(level)] if *level >= IsolationLevel::Process && supported_isolation(*level))
        );
        for message in messages {
            form.update(message);
        }
        ui.tab(&form, false);
        if !sftp {
            ui.tab(&form, false);
        }
        ui.assert_focus(&form, &form.navigation.connect);
        assert!(matches!(
            ui.press(&form, Named::Enter).as_slice(),
            [Message::Connect]
        ));

        if !supported_isolation(IsolationLevel::Sandbox) {
            form.require_minimum_isolation(IsolationLevel::Sandbox);
            ui.focus(&form, &form.navigation.isolation);
            assert!(ui.press(&form, Named::Space).is_empty());
            assert!(ui.press(&form, Named::ArrowDown).is_empty());
            assert!(ui.press(&form, Named::Enter).is_empty());
            assert!(ui.press(&form, Named::Escape).is_empty());
            assert!(!form.can_connect());
            ui.tab(&form, false);
            if !sftp {
                ui.tab(&form, false);
            }
            ui.assert_focus(&form, &form.navigation.cancel);
            assert!(matches!(
                ui.press(&form, Named::Enter).as_slice(),
                [Message::Cancel]
            ));
        }
    }
}

#[test]
fn authentication_menus_are_separate_and_escape_retains_both_credentials() {
    for size in [Size::new(1000.0, 640.0), Size::new(640.0, 400.0)] {
        for sftp in [false, true] {
            let mut form = dialog();
            let mut ui = Ui::new(size, sftp);
            for jump in [false, true] {
                let login = if jump {
                    form.jump.as_ref().unwrap()
                } else {
                    &form.target
                };
                let method = login.method_field.clone();
                ui.focus(&form, &method);
                assert!(ui.press(&form, Named::Space).is_empty());
                assert!(ui.press(&form, Named::End).is_empty());
                assert!(ui.press(&form, Named::Escape).is_empty());
                ui.assert_focus(&form, &method);
                assert_eq!(form.target.password.as_str(), "target-draft");
                assert_eq!(form.jump.as_ref().unwrap().password.as_str(), "jump-draft");
            }
            ui.focus(&form, &form.target.method_field);
            assert!(ui.press(&form, Named::Space).is_empty());
            assert!(ui.press(&form, Named::End).is_empty());
            let messages = ui.press(&form, Named::Enter);
            assert!(matches!(
                messages.as_slice(),
                [Message::Target(LoginMessage::Authentication(
                    Method::KeyboardInteractive
                ))]
            ));
            for message in messages {
                form.update(message);
            }
            assert!(form.target.password.as_str().is_empty());
            assert_eq!(form.jump.as_ref().unwrap().password.as_str(), "jump-draft");
            assert_eq!(form.jump.as_ref().unwrap().method, Method::Password);
            ui.tab(&form, false);
            if sftp {
                assert_ne!(
                    ui.probe(&form).focused[0].0.as_ref(),
                    Some(&form.target.follow_up_field)
                );
            } else {
                ui.assert_focus(&form, &form.navigation.profile);
            }
        }
    }
}

#[test]
fn registered_key_menus_commit_only_the_selected_login_and_keep_connect_separate() {
    for sftp in [false, true] {
        let mut form = dialog();
        let mut ui = Ui::new(Size::new(640.0, 400.0), sftp);
        for jump in [false, true] {
            let method = if jump {
                &form.jump.as_ref().unwrap().method_field
            } else {
                &form.target.method_field
            }
            .clone();
            ui.focus(&form, &method);
            assert!(ui.press(&form, Named::Space).is_empty());
            assert!(ui.press(&form, Named::Home).is_empty());
            assert!(ui.press(&form, Named::ArrowDown).is_empty());
            assert!(ui.press(&form, Named::ArrowDown).is_empty());
            let messages = ui.press(&form, Named::Enter);
            assert!(matches!(
                messages.as_slice(),
                [Message::Target(LoginMessage::Authentication(
                    Method::StoredKey
                ))] | [Message::Jump(LoginMessage::Authentication(
                    Method::StoredKey
                ))]
            ));
            for message in messages {
                form.update(message);
            }
            ui.tab(&form, false);
            let credential = if jump {
                &form.jump.as_ref().unwrap().credential_field
            } else {
                &form.target.credential_field
            }
            .clone();
            ui.assert_focus(&form, &credential);
            assert!(ui.press(&form, Named::Space).is_empty());
            assert!(ui.press(&form, Named::End).is_empty());
            assert!(ui.press(&form, Named::Escape).is_empty());
            assert!(
                if jump {
                    form.jump.as_ref().unwrap().stored_key
                } else {
                    form.target.stored_key
                }
                .is_none()
            );
            assert!(ui.press(&form, Named::Space).is_empty());
            assert!(ui.press(&form, Named::End).is_empty());
            let messages = ui.press(&form, Named::Enter);
            assert!(
                matches!(messages.as_slice(), [Message::Target(LoginMessage::StoredKey(key))] | [Message::Jump(LoginMessage::StoredKey(key))] if key.id == 202)
            );
            for message in messages {
                form.update(message);
            }
            if !jump {
                assert_eq!(form.jump.as_ref().unwrap().method, Method::Password);
                assert_eq!(form.jump.as_ref().unwrap().password.as_str(), "jump-draft");
            }
            ui.tab(&form, false);
            let follow_up = if jump {
                &form.jump.as_ref().unwrap().follow_up_field
            } else {
                &form.target.follow_up_field
            }
            .clone();
            ui.assert_focus(&form, &follow_up);
        }
        assert_eq!(form.target.stored_key, Some(202));
        assert_eq!(form.jump.as_ref().unwrap().stored_key, Some(202));
        assert!(form.can_connect());
        ui.focus(&form, &form.navigation.connect);
        assert!(matches!(
            ui.press(&form, Named::Enter).as_slice(),
            [Message::Connect]
        ));
    }
}

#[test]
fn emulation_and_switches_are_reachable_without_submitting_or_unlocking_the_route() {
    for size in [Size::new(1000.0, 640.0), Size::new(640.0, 400.0)] {
        for sftp in [false, true] {
            let mut form = dialog();
            let mut ui = Ui::new(size, sftp);
            let mut seen = Vec::new();
            ui.apply(&form, form.focus());
            for step in 0..64 {
                ui.tab(&form, false);
                let probe = ui.probe(&form);
                ui.assert_visible(&probe);
                seen.push(probe.focused[0].0.clone());
                if probe.focused[0].0.as_ref() == Some(&form.target.host_field) {
                    break;
                }
                assert!(step < 63, "Tab must wrap within the SSH form");
            }
            for id in [
                &form.target.method_field,
                &form.target.follow_up_field,
                &form.navigation.use_jump,
                &form.jump.as_ref().unwrap().method_field,
                &form.jump.as_ref().unwrap().follow_up_field,
            ] {
                assert_eq!(
                    seen.iter()
                        .filter(|focused| focused.as_ref() == Some(id))
                        .count(),
                    1
                );
            }
            assert_eq!(seen.contains(&Some(form.navigation.profile.clone())), !sftp);
            if !sftp {
                ui.focus(&form, &form.navigation.profile);
                assert!(ui.press(&form, Named::Space).is_empty());
                assert!(ui.press(&form, Named::End).is_empty());
                assert!(ui.press(&form, Named::Escape).is_empty());
                assert_eq!(form.profile, TerminalProfile::Xterm);
                assert!(ui.press(&form, Named::Space).is_empty());
                assert!(ui.press(&form, Named::End).is_empty());
                let messages = ui.press(&form, Named::Enter);
                assert!(
                    matches!(messages.as_slice(), [Message::Profile(profile)] if *profile == *TerminalProfile::ALL.last().unwrap())
                );
                for message in messages {
                    form.update(message);
                }
                ui.tab(&form, true);
                ui.assert_focus(&form, &form.target.follow_up_field);
            }
            for jump in [false, true] {
                let id = if jump {
                    &form.jump.as_ref().unwrap().follow_up_field
                } else {
                    &form.target.follow_up_field
                }
                .clone();
                ui.focus(&form, &id);
                let messages = ui.press(&form, Named::Space);
                assert!(matches!(
                    messages.as_slice(),
                    [Message::Target(LoginMessage::KeyboardFollowUp(true))]
                        | [Message::Jump(LoginMessage::KeyboardFollowUp(true))]
                ));
                for message in messages {
                    form.update(message);
                }
            }
            assert!(form.target.keyboard_interactive);
            assert!(form.jump.as_ref().unwrap().keyboard_interactive);
            ui.focus(&form, &form.navigation.use_jump);
            assert!(matches!(
                ui.press(&form, Named::Enter).as_slice(),
                [Message::UseJump(false)]
            ));
            form.target.identity_locked = true;
            ui.focus(&form, &form.navigation.isolation);
            for _ in 0..32 {
                ui.tab(&form, false);
                let focused = ui.probe(&form).focused;
                assert_eq!(focused.len(), 1);
                assert_ne!(focused[0].0.as_ref(), Some(&form.navigation.use_jump));
            }
        }
    }
}
