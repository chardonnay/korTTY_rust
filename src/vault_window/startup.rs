//! Vault authentication for the startup gate.

use super::*;
use iced::widget::{image, stack};
use iced::{Color, ContentFit, border, padding};

mod animation;

use animation::Animation;

pub(crate) struct StartupPassword {
    vault: VaultWindow,
    input: iced::widget::Id,
    managed: bool,
    cancelled: bool,
    remembered: bool,
    recovery_key_changed: bool,
    animation: Option<Animation>,
}

pub(crate) enum StartupResult {
    Wait(Task<Message>),
    Focus,
    Ready,
    Exit,
}

impl StartupPassword {
    pub(crate) fn open(path: PathBuf, managed: bool) -> Result<Self, String> {
        let vault = VaultWindow::open(path)?;
        let animation = vault.exists.then(Animation::new);
        Ok(Self {
            vault,
            input: iced::widget::Id::unique(),
            managed,
            cancelled: false,
            remembered: false,
            recovery_key_changed: false,
            animation,
        })
    }

    pub(crate) fn input(&self) -> iced::widget::Id {
        self.input.clone()
    }

    pub(crate) fn is_login(&self) -> bool {
        self.animation.is_some()
    }

    pub(crate) fn is_animating(&self) -> bool {
        !self.cancelled && self.animation.as_ref().is_some_and(Animation::playing)
    }

    pub(crate) fn try_remembered(&mut self) -> Task<Message> {
        self.remembered = true;
        self.vault.try_remembered()
    }

    pub(crate) fn used_remembered(&self) -> bool {
        self.remembered
    }

    pub(crate) fn update(&mut self, message: Message) -> StartupResult {
        match message {
            Message::LoginFrame(now) => {
                if let Some(animation) = &mut self.animation {
                    animation.tick(now);
                }
                StartupResult::Wait(Task::none())
            }
            Message::Close => {
                self.cancelled = true;
                if self.vault.busy() {
                    StartupResult::Wait(Task::none())
                } else {
                    StartupResult::Exit
                }
            }
            Message::Completed(reply) if self.vault.busy() => {
                self.recovery_key_changed |= reply.recovery_key_changed();
                let task = self.vault.update(Message::Completed(reply));
                if self.vault.busy() {
                    StartupResult::Wait(task)
                } else if self.cancelled {
                    StartupResult::Exit
                } else if self.vault.is_unlocked() {
                    StartupResult::Ready
                } else {
                    if self.remembered {
                        self.remembered = false;
                        self.vault.status = Some(
                            "Automatic unlock was unavailable. Enter your master password.".into(),
                        );
                    }
                    StartupResult::Focus
                }
            }
            Message::Unlock
                if self.is_login()
                    && !self.cancelled
                    && !self.vault.busy()
                    && !self.vault.can_open() =>
            {
                self.vault.status = Some("Enter your master password.".into());
                StartupResult::Focus
            }
            message @ (Message::Primary(_) | Message::Confirm(_) | Message::Unlock)
                if !self.cancelled =>
            {
                StartupResult::Wait(self.vault.update(message))
            }
            _ => StartupResult::Wait(Task::none()),
        }
    }

    pub(crate) fn into_unlocked(self) -> (VaultWindow, bool) {
        (self.vault, self.recovery_key_changed)
    }

    pub(crate) fn view(&self) -> Element<'_, Message> {
        if let Some(animation) = &self.animation {
            return self.login_view(animation);
        }
        let vault = &self.vault;
        let submit =
            (!vault.busy() && !self.cancelled && vault.can_open()).then_some(Message::Unlock);
        let mut contents = iced::widget::column![
            text("Create a vault to start kortty").size(21),
            text(if self.managed {
                "Your organization requires a master password at startup."
            } else {
                "kortty needs access to your credential vault."
            })
            .wrapping(text::Wrapping::WordOrGlyph),
        ]
        .spacing(10)
        .padding(16);

        if self.cancelled {
            contents = contents.push(text("Cancelling…"));
        } else if vault.busy() {
            contents = contents.push(text("Creating vault…"));
        } else {
            contents = contents.push(
                text_input("Master password", &vault.primary)
                    .id(self.input.clone())
                    .secure(true)
                    .on_input(|value| Message::Primary(SecretEdit::new(value)))
                    .on_submit_maybe(submit.clone()),
            );
            contents = contents
                .push(
                    text_input("Repeat master password", &vault.confirm)
                        .secure(true)
                        .on_input(|value| Message::Confirm(SecretEdit::new(value)))
                        .on_submit_maybe(submit.clone()),
                )
                .push(
                    text(format!(
                        "Use at least {MIN_MASTER_PASSWORD_BYTES} UTF-8 bytes."
                    ))
                    .size(13),
                );
            if let Some(status) = &vault.status {
                contents =
                    contents.push(text(status).size(13).wrapping(text::Wrapping::WordOrGlyph));
            }
        }

        let scope = iced::widget::Id::from("startup-vault-creation");
        let viewport = iced::widget::Id::from("startup-vault-creation-viewport");
        let form = scrollable(
            contents.push(
                row![
                    space::horizontal(),
                    button("Create vault").on_press_maybe(submit),
                    button("Cancel").on_press_maybe((!self.cancelled).then_some(Message::Close)),
                ]
                .spacing(8)
                .wrap(),
            ),
        )
        .id(viewport.clone());
        crate::workspace::dialog_design::focus::on_tab_cycle(
            container(form).id(scope.clone()).into(),
            scope.clone(),
            scope,
            viewport,
        )
    }

    fn login_view(&self, animation: &Animation) -> Element<'_, Message> {
        let vault = &self.vault;
        let editable = !self.cancelled && !vault.busy();
        let submit = editable.then_some(Message::Unlock);
        let mut password = text_input("Password", &vault.primary)
            .id(self.input.clone())
            .secure(true)
            .padding([7, 12])
            .size(14)
            .width(278)
            .style(|theme, status| {
                let mut style = text_input::default(theme, status);
                let focused = matches!(status, text_input::Status::Focused { .. });
                style.background = Color::from_rgb8(16, 21, 28).into();
                style.border = border::rounded(6)
                    .color(if focused {
                        Color::from_rgb8(47, 130, 255)
                    } else {
                        Color::from_rgb8(56, 67, 82)
                    })
                    .width(1);
                style.placeholder = Color::from_rgb8(151, 164, 180);
                style.value = Color::from_rgb8(231, 238, 248);
                style.selection = Color::from_rgb8(46, 83, 128);
                style
            });
        if editable {
            password = password.on_input(|value| Message::Primary(SecretEdit::new(value)));
        }
        password = password.on_submit_maybe(submit.clone());

        let status = if self.cancelled {
            "Cancelling…"
        } else if vault.busy() && self.remembered {
            "Checking the device credential store…"
        } else if vault.busy() {
            "Unlocking…"
        } else {
            vault.status.as_deref().unwrap_or("")
        };
        let mut form = iced::widget::column![
            text("Enter Master Password")
                .size(16)
                .color(Color::from_rgb8(162, 175, 190))
                .font(iced::Font {
                    weight: iced::font::Weight::Bold,
                    ..iced::Font::DEFAULT
                }),
            password,
            text(status)
                .size(13)
                .wrapping(text::Wrapping::WordOrGlyph)
                .color(if editable {
                    Color::from_rgb8(255, 107, 107)
                } else {
                    Color::WHITE
                }),
            row![
                button(text("Login").center().size(13))
                    .width(100)
                    .padding([8, 12])
                    .style(|theme, status| login_button(theme, status, true))
                    .on_press_maybe(submit),
                button(text("Cancel").center().size(13))
                    .width(100)
                    .padding([8, 12])
                    .style(|theme, status| login_button(theme, status, false))
                    .on_press_maybe((!self.cancelled).then_some(Message::Close)),
            ]
            .spacing(10),
        ]
        .spacing(15)
        .align_x(Alignment::Center);
        if self.managed {
            form = form.push(
                text("Your organization requires a master password at startup.")
                    .size(13)
                    .center()
                    .wrapping(text::Wrapping::WordOrGlyph),
            );
        }
        let card = container(form)
            .width(Length::Fill)
            .max_width(360)
            .align_x(Alignment::Center)
            .padding(padding::top(34).bottom(30).left(20).right(20))
            .style(|_| container::Style {
                text_color: Some(Color::from_rgb8(216, 227, 240)),
                background: Some(Color::from_rgba8(3, 12, 14, 0.62).into()),
                border: border::rounded(16)
                    .color(Color::from_rgba8(120, 220, 220, 0.18))
                    .width(1),
                ..container::Style::default()
            });
        stack![
            container(
                image(animation.image())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Cover)
            )
            .clip(true)
            .style(|_| container::background(Color::BLACK)),
            container(card)
                .center_y(Length::Fill)
                .padding(padding::left(56).right(12)),
            container(
                text(concat!("Version ", env!("CARGO_PKG_VERSION")))
                    .size(12)
                    .color(Color::from_rgb8(216, 227, 240))
            )
            .padding(padding::top(14).left(18)),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .clip(true)
        .into()
    }
}

fn login_button(theme: &iced::Theme, status: button::Status, primary: bool) -> button::Style {
    let style = button::secondary(theme, status);
    let (background, outline) = if primary {
        (
            Color::from_rgb8(31, 108, 230),
            Color::from_rgb8(31, 108, 230),
        )
    } else {
        (Color::from_rgb8(22, 28, 36), Color::from_rgb8(48, 57, 70))
    };
    button::Style {
        text_color: Color::from_rgb8(231, 238, 248),
        background: Some(
            background
                .scale_alpha(if status == button::Status::Disabled {
                    0.5
                } else {
                    1.0
                })
                .into(),
        ),
        border: border::rounded(6)
            .width(1)
            .color(if status == button::Status::Hovered {
                Color::WHITE
            } else {
                outline
            }),
        ..style
    }
}

#[cfg(test)]
mod tests {
    use iced::futures::{StreamExt as _, executor::block_on};

    use super::*;

    const MASTER: &str = "native startup fixture";

    fn submit(prompt: &mut StartupPassword) -> Task<Message> {
        let StartupResult::Wait(task) = prompt.update(Message::Unlock) else {
            panic!("authentication should run before the startup decision");
        };
        task
    }

    fn complete(task: Task<Message>) -> Message {
        let mut stream =
            iced_runtime::task::into_stream(task).expect("vault operation is scheduled");
        match block_on(stream.next()) {
            Some(iced_runtime::Action::Output(message @ Message::Completed(_))) => message,
            _ => panic!("the vault operation did not complete"),
        }
    }

    fn primary(prompt: &mut StartupPassword, password: &str) {
        assert!(matches!(
            prompt.update(Message::Primary(SecretEdit::new(password.into()))),
            StartupResult::Wait(_)
        ));
    }

    #[test]
    fn vault_creation_tab_reaches_password_confirmation() {
        use crate::settings_search::test_input;
        use iced::keyboard::{Key, key::Named};
        use iced::{Font, Renderer, Size};
        use iced_runtime::{UserInterface, user_interface::Cache};

        let profile = crate::snippets::tests::Profile::new();
        let prompt = StartupPassword::open(profile.0.join("test-vault.bin"), true).unwrap();
        let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
        let mut ui = UserInterface::build(
            prompt.view(),
            Size::new(360.0, 170.0),
            Cache::default(),
            &mut renderer,
        );
        test_input::apply(
            &mut ui,
            &renderer,
            iced::widget::operation::focus(prompt.input()),
        );

        let typed = test_input::press(
            &mut ui,
            &mut renderer,
            Key::Character("x".into()),
            Some("x"),
        );
        assert!(matches!(typed.as_slice(), [Message::Primary(_)]));
        let tab = test_input::press(&mut ui, &mut renderer, Key::Named(Named::Tab), None);
        assert!(tab.is_empty());
        let typed = test_input::press(
            &mut ui,
            &mut renderer,
            Key::Character("x".into()),
            Some("x"),
        );
        assert!(matches!(typed.as_slice(), [Message::Confirm(_)]));
    }

    #[test]
    fn required_vault_setup_and_unlock_use_the_encrypted_profile_vault() {
        let profile = crate::snippets::tests::Profile::new();
        let path = crate::profile::vault_path_at(&profile.0);
        let mut prompt = StartupPassword::open(path.clone(), true).unwrap();
        primary(&mut prompt, MASTER);
        let _ = prompt.update(Message::Confirm(SecretEdit::new(
            "different password".into(),
        )));
        assert!(iced_runtime::task::into_stream(submit(&mut prompt)).is_none());
        assert!(!path.exists());
        let _ = prompt.update(Message::Confirm(SecretEdit::new(MASTER.into())));
        let task = submit(&mut prompt);
        assert!(!prompt.vault.is_unlocked());
        assert!(matches!(
            prompt.update(complete(task)),
            StartupResult::Ready
        ));
        let (vault, recovery_key_changed) = prompt.into_unlocked();
        assert!(vault.is_unlocked() && recovery_key_changed);
        drop(vault);

        let mut prompt = StartupPassword::open(path.clone(), true).unwrap();
        primary(&mut prompt, "wrong master password");
        let task = submit(&mut prompt);
        assert!(matches!(
            prompt.update(complete(task)),
            StartupResult::Focus
        ));
        assert!(!prompt.vault.is_unlocked());
        primary(&mut prompt, MASTER);
        let task = submit(&mut prompt);
        assert!(matches!(
            prompt.update(complete(task)),
            StartupResult::Ready
        ));
        let (vault, recovery_key_changed) = prompt.into_unlocked();
        assert!(vault.is_unlocked() && !recovery_key_changed);
    }

    #[test]
    fn failed_remembered_unlock_leaves_the_typed_password_gate_active() {
        let profile = crate::snippets::tests::Profile::new();
        let path = profile.0.join("test-vault.bin");
        drop(Vault::create(&path, MASTER.as_bytes()).unwrap());
        let mut prompt = StartupPassword::open(path.clone(), false).unwrap();
        let task = prompt.try_remembered();
        assert!(matches!(
            prompt.update(complete(task)),
            StartupResult::Focus
        ));
        assert!(!prompt.used_remembered());
        assert!(
            prompt
                .vault
                .status
                .as_deref()
                .is_some_and(|status| status.contains("Enter your master password"))
        );
        primary(&mut prompt, MASTER);
        let task = submit(&mut prompt);
        assert!(matches!(
            prompt.update(complete(task)),
            StartupResult::Ready
        ));
        assert!(!prompt.used_remembered());
    }

    #[test]
    fn cancelling_an_in_flight_unlock_prevents_startup_even_if_the_password_is_correct() {
        let profile = crate::snippets::tests::Profile::new();
        let path = profile.0.join("test-vault.bin");
        drop(Vault::create(&path, MASTER.as_bytes()).unwrap());
        let mut prompt = StartupPassword::open(path, true).unwrap();
        primary(&mut prompt, MASTER);
        let task = submit(&mut prompt);
        assert!(matches!(
            prompt.update(Message::Close),
            StartupResult::Wait(_)
        ));
        assert!(matches!(prompt.update(complete(task)), StartupResult::Exit));
    }
}
