//! Vault authentication for the startup gate.

use super::*;
use iced::widget::{column, image, progress_bar, responsive, stack};
use iced::{Color, ContentFit, border, padding};

mod animation;

use animation::Animation;

const LOGIN_SCOPE: &str = "startup-vault-login";
const LOGIN_VIEWPORT: &str = "startup-vault-login-viewport";
const CREATION_SCOPE: &str = "startup-vault-creation";
const CREATION_VIEWPORT: &str = "startup-vault-creation-viewport";
const LOGIN_CARD_WIDTH: f32 = 360.0;
const LOGIN_INSET: f32 = 56.0;
const LOGIN_MARGIN: f32 = 12.0;
const LOGIN_HEADER: f32 = 36.0;
pub(crate) const STARTUP_HEADING_FONT_BYTES: &[u8] =
    include_bytes!("../session_journal/export/pdf/fonts/NotoSans-Bold.ttf");
const HEADING_FONT: iced::Font = iced::Font {
    weight: iced::font::Weight::Bold,
    ..iced::Font::with_name("Noto Sans")
};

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

    pub(crate) fn focus_password(&self) -> Task<Message> {
        let (scope, viewport) = if self.is_login() {
            (LOGIN_SCOPE, LOGIN_VIEWPORT)
        } else {
            (CREATION_SCOPE, CREATION_VIEWPORT)
        };
        iced::widget::operation::focus(self.input.clone()).chain(
            crate::workspace::dialog_design::scroll::reveal_focused(
                iced::widget::Id::from(scope),
                iced::widget::Id::from(viewport),
            ),
        )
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
            return responsive(move |size| {
                self.login_view(
                    animation,
                    size.width < LOGIN_INSET + LOGIN_CARD_WIDTH + LOGIN_MARGIN,
                )
            })
            .into();
        }
        responsive(|size| self.setup_view(size.width >= 700.0)).into()
    }

    fn setup_view(&self, wide: bool) -> Element<'_, Message> {
        let vault = &self.vault;
        let submit =
            (!vault.busy() && !self.cancelled && vault.can_open()).then_some(Message::Unlock);
        let mut contents = iced::widget::column![
            text("Set Up Master Password").size(20).font(HEADING_FONT),
            text(if self.managed {
                "Your organization requires a master password at startup."
            } else {
                "kortty needs access to your credential vault."
            })
            .center()
            .wrapping(text::Wrapping::WordOrGlyph),
        ]
        .spacing(15)
        .align_x(Alignment::Center);

        if self.cancelled {
            contents = contents.push(text("Cancelling…"));
        } else if vault.busy() {
            contents = contents.push(text("Creating vault…"));
        } else {
            let password = text_input("Enter master password", &vault.primary)
                .id(self.input.clone())
                .secure(true)
                .on_input(|value| Message::Primary(SecretEdit::new(value)))
                .on_submit_maybe(submit.clone());
            let confirm = text_input("Repeat master password", &vault.confirm)
                .secure(true)
                .on_input(|value| Message::Confirm(SecretEdit::new(value)))
                .on_submit_maybe(submit.clone());
            let fields = if wide {
                column![
                    row![text("Master password").width(150), password.width(200)]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    row![text("Confirm password").width(150), confirm.width(200)]
                        .spacing(10)
                        .align_y(Alignment::Center),
                ]
            } else {
                column![
                    text("Master password"),
                    password,
                    text("Confirm password"),
                    confirm
                ]
            };
            contents = contents
                .push(fields.spacing(10))
                .push(
                    row![
                        text("Password length").size(13),
                        progress_bar(
                            0.0..=MIN_MASTER_PASSWORD_BYTES as f32,
                            vault.primary.len().min(MIN_MASTER_PASSWORD_BYTES) as f32,
                        )
                        .girth(8),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .push(
                    text(format!(
                        "Use at least {MIN_MASTER_PASSWORD_BYTES} UTF-8 bytes."
                    ))
                    .size(13)
                    .wrapping(text::Wrapping::WordOrGlyph),
                );
            if let Some(status) = &vault.status {
                contents =
                    contents.push(text(status).size(13).wrapping(text::Wrapping::WordOrGlyph));
            }
        }

        let contents = contents.push(
            row![
                startup_action("Create vault", submit, true),
                startup_action("Cancel", (!self.cancelled).then_some(Message::Close), false),
            ]
            .spacing(10)
            .wrap(),
        );
        let scope = iced::widget::Id::from(CREATION_SCOPE);
        let viewport = iced::widget::Id::from(CREATION_VIEWPORT);
        let version = text(concat!("Version ", env!("CARGO_PKG_VERSION"))).size(12);
        let form = if wide {
            let brand = column![image(animation::static_logo()).width(190), version,]
                .spacing(12)
                .align_x(Alignment::Center);
            row![
                container(contents)
                    .width(Length::Fill)
                    .center_x(Length::Fill),
                container(brand).center_x(220),
            ]
            .spacing(24)
            .align_y(Alignment::Center)
        } else {
            row![contents.push(version)]
        };
        let form = scrollable(container(form).padding(24)).id(viewport.clone());
        crate::workspace::dialog_design::focus::on_tab_cycle(
            container(form)
                .center(Length::Fill)
                .id(scope.clone())
                .into(),
            scope.clone(),
            scope,
            viewport,
        )
    }

    fn login_view(&self, animation: &Animation, compact: bool) -> Element<'_, Message> {
        let vault = &self.vault;
        let editable = !self.cancelled && !vault.busy();
        let submit = editable.then_some(Message::Unlock);
        let mut password = text_input("Password", &vault.primary)
            .id(self.input.clone())
            .secure(true)
            .padding([7, 12])
            .size(14)
            .width(Length::Fill)
            .style(|theme, status| {
                let mut style = text_input::default(theme, status);
                let focused = matches!(status, text_input::Status::Focused { .. });
                style.background = Color::from_rgb8(47, 156, 255).into();
                style.border = border::rounded(6)
                    .color(if focused {
                        Color::from_rgb8(121, 196, 255)
                    } else {
                        Color::from_rgb8(47, 156, 255)
                    })
                    .width(1.5);
                style.placeholder = Color::from_rgba8(0, 0, 0, 0.65);
                style.value = Color::BLACK;
                style.selection = Color::from_rgb8(121, 196, 255);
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
                .size(13)
                .color(Color::from_rgb8(241, 245, 251))
                .font(HEADING_FONT),
            container(password).width(Length::Fill).max_width(278),
            text(status)
                .size(13)
                .wrapping(text::Wrapping::WordOrGlyph)
                .color(if editable {
                    Color::from_rgb8(255, 107, 107)
                } else {
                    Color::WHITE
                }),
            row![
                startup_action("Login", submit, true),
                startup_action("Cancel", (!self.cancelled).then_some(Message::Close), false),
            ]
            .spacing(10)
            .wrap(),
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
            .max_width(LOGIN_CARD_WIDTH)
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
        let scope = iced::widget::Id::from(LOGIN_SCOPE);
        let viewport = iced::widget::Id::from(LOGIN_VIEWPORT);
        let form = container(scrollable(card).id(viewport.clone()))
            .center_y(Length::Fill)
            .padding(
                padding::top(LOGIN_HEADER)
                    .bottom(LOGIN_HEADER)
                    .left(if compact { LOGIN_MARGIN } else { LOGIN_INSET })
                    .right(LOGIN_MARGIN),
            );
        let form = if compact {
            form.center_x(Length::Fill)
        } else {
            form
        };
        let content = stack![
            container(
                image(animation.image())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Cover)
            )
            .clip(true)
            .style(|_| container::background(Color::BLACK)),
            form,
            container(
                text(concat!("Version ", env!("CARGO_PKG_VERSION")))
                    .size(12)
                    .color(Color::from_rgb8(216, 227, 240))
            )
            .padding(padding::top(14).left(18)),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .clip(true);
        crate::workspace::dialog_design::focus::on_tab_cycle(
            container(content).id(scope.clone()).into(),
            scope.clone(),
            scope,
            viewport,
        )
    }
}

fn startup_action(
    label: &'static str,
    message: Option<Message>,
    primary: bool,
) -> Element<'static, Message> {
    let label_text = text(label).center().size(13);
    let label_text = if primary {
        label_text.font(HEADING_FONT)
    } else {
        label_text
    };
    crate::workspace::dialog_design::keyboard_table::action_with_id(
        button(label_text)
            .width(100)
            .padding([8, 12])
            .style(move |theme, status| login_button(theme, status, primary))
            .on_press_maybe(message.clone())
            .into(),
        message,
        true,
        Some(iced::widget::Id::from(label)),
    )
}

fn login_button(theme: &iced::Theme, status: button::Status, primary: bool) -> button::Style {
    let style = button::secondary(theme, status);
    let (background, outline) = if primary {
        (Color::from_rgb8(22, 50, 74), Color::from_rgb8(47, 156, 255))
    } else {
        (Color::from_rgb8(16, 16, 16), Color::from_rgb8(64, 72, 84))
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
    fn vault_creation_tab_reaches_confirmation_and_cancel_at_both_widths() {
        use crate::settings_search::test_input;
        use iced::keyboard::{Key, key::Named};
        use iced::{Font, Renderer, Size};
        use iced_runtime::{UserInterface, user_interface::Cache};

        let profile = crate::snippets::tests::Profile::new();
        let prompt = StartupPassword::open(profile.0.join("test-vault.bin"), true).unwrap();
        let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
        for size in [Size::new(780.0, 600.0), Size::new(360.0, 170.0)] {
            let mut ui = UserInterface::build(prompt.view(), size, Cache::default(), &mut renderer);
            test_input::apply(&mut ui, &renderer, prompt.focus_password());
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
            let tab = test_input::press(&mut ui, &mut renderer, Key::Named(Named::Tab), None);
            assert!(tab.is_empty());
            let cancel = test_input::press(&mut ui, &mut renderer, Key::Named(Named::Enter), None);
            assert!(matches!(cancel.as_slice(), [Message::Close]));
        }
    }

    #[test]
    fn vault_login_reveals_password_and_actions_at_compact_height() {
        use crate::settings_search::test_input;
        use iced::advanced::widget::{Id, Operation, operation};
        use iced::keyboard::{Key, key::Named};
        use iced::{Font, Rectangle, Renderer, Size, Vector};
        use iced_runtime::{UserInterface, user_interface::Cache};

        #[derive(Default)]
        struct VisibleFocus {
            control: Option<(Id, Rectangle)>,
            viewport: Option<Rectangle>,
        }

        impl Operation for VisibleFocus {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                operate(self);
            }

            fn focusable(
                &mut self,
                id: Option<&Id>,
                bounds: Rectangle,
                state: &mut dyn operation::Focusable,
            ) {
                if state.is_focused() {
                    self.control = id.cloned().map(|id| (id, bounds));
                }
            }

            fn scrollable(
                &mut self,
                id: Option<&Id>,
                bounds: Rectangle,
                _: Rectangle,
                translation: Vector,
                _: &mut dyn operation::Scrollable,
            ) {
                if id == Some(&Id::from(LOGIN_VIEWPORT)) {
                    self.viewport = Some(Rectangle {
                        x: bounds.x + translation.x,
                        y: bounds.y + translation.y,
                        ..bounds
                    });
                }
            }
        }

        let profile = crate::snippets::tests::Profile::new();
        let path = profile.0.join("test-vault.bin");
        drop(Vault::create(&path, MASTER.as_bytes()).unwrap());
        let mut prompt = StartupPassword::open(path, true).unwrap();
        primary(&mut prompt, MASTER);
        prompt.vault.status =
            Some("Automatic unlock was unavailable. Enter your master password.".into());
        let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
        for size in [
            Size::new(1080.0, 560.0),
            Size::new(420.0, 320.0),
            Size::new(360.0, 170.0),
        ] {
            let mut ui = UserInterface::build(prompt.view(), size, Cache::default(), &mut renderer);
            let visible = |ui: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
                           renderer: &Renderer,
                           expected: Id| {
                let mut focus = VisibleFocus::default();
                ui.operate(renderer, &mut focus);
                let (id, control) = focus.control.expect("focused startup control");
                let viewport = focus.viewport.expect("scrollable login card");
                assert_eq!(id, expected);
                assert!(control.x >= viewport.x - 1.0);
                assert!(control.x + control.width <= viewport.x + viewport.width + 1.0);
                assert!(control.y >= viewport.y - 1.0);
                assert!(control.y + control.height <= viewport.y + viewport.height + 1.0);
            };
            test_input::apply(&mut ui, &renderer, prompt.focus_password());
            visible(&mut ui, &renderer, prompt.input.clone());
            assert!(
                test_input::press(&mut ui, &mut renderer, Key::Named(Named::Tab), None).is_empty()
            );
            visible(&mut ui, &renderer, Id::from("Login"));
            let login = test_input::press(&mut ui, &mut renderer, Key::Named(Named::Enter), None);
            assert!(matches!(login.as_slice(), [Message::Unlock]));
            assert!(
                test_input::press(&mut ui, &mut renderer, Key::Named(Named::Tab), None).is_empty()
            );
            visible(&mut ui, &renderer, Id::from("Cancel"));
            let cancel = test_input::press(&mut ui, &mut renderer, Key::Named(Named::Enter), None);
            assert!(matches!(cancel.as_slice(), [Message::Close]));
            test_input::apply(&mut ui, &renderer, prompt.focus_password());
            visible(&mut ui, &renderer, prompt.input.clone());
        }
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
