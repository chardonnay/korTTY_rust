//! Apply installation startup requirements before constructing the workspace.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use iced::widget::{button, column, scrollable, text};
use iced::{Element, Event, Size, Subscription, Task, Theme, event, keyboard, window};
use kortty_vault::{StartupUnlockState, Vault};

use crate::clipboard_policy::ClipboardPolicy;
use crate::local_ai::policy_models::{StartupPreparation, prepare_on_startup};
use crate::profile;
use crate::vault_window::{Message as VaultMessage, StartupPassword, StartupResult, VaultWindow};
use crate::workspace::{Message, Workspace};

pub(crate) struct Application(State);

enum State {
    Locked(Box<Locked>),
    Running(Box<Running>),
    Failed { window: window::Id, error: String },
    Stopped,
}

struct Locked {
    root: PathBuf,
    window: window::Id,
    prompt: StartupPassword,
}

struct Running {
    workspace: Workspace,
    _model_preparation: Option<StartupPreparation>,
    runtime_exit: RuntimeExit,
}

#[derive(Default)]
struct RuntimeExit(Option<Arc<AtomicBool>>);

impl RuntimeExit {
    fn ready(&self) -> bool {
        self.0
            .as_ref()
            .is_some_and(|completed| completed.load(Ordering::Acquire))
    }

    fn prepare(&mut self, cleanup: impl Future<Output = ()> + Send + 'static) -> Task<Message> {
        if self.0.is_some() {
            return Task::none();
        }
        let completed = Arc::new(AtomicBool::new(false));
        self.0 = Some(Arc::clone(&completed));
        Task::perform(
            async move {
                cleanup.await;
                completed.store(true, Ordering::Release);
            },
            |()| Message::ExitReady,
        )
    }
}

struct UnlockedVault {
    vault: VaultWindow,
    remembered: bool,
    recovery_key_changed: bool,
}

enum Permission<'a> {
    Ready,
    PasswordRequired { managed: bool },
    PolicyUnavailable(&'a str),
}

fn permission(policy: &ClipboardPolicy, personal: bool, unlocked: bool) -> Permission<'_> {
    if let Some(problem) = &policy.problem {
        Permission::PolicyUnavailable(problem)
    } else if (policy.require_master_password || personal) && !unlocked {
        Permission::PasswordRequired {
            managed: policy.require_master_password,
        }
    } else {
        Permission::Ready
    }
}

impl Application {
    pub(crate) fn boot(root: PathBuf) -> (Self, Task<Message>) {
        Self::start(root, ClipboardPolicy::load(), None, None)
    }

    fn start(
        root: PathBuf,
        policy: ClipboardPolicy,
        previous_window: Option<window::Id>,
        unlocked: Option<UnlockedVault>,
    ) -> (Self, Task<Message>) {
        let personal = Workspace::startup_password_requested(&root);
        let vault_path = profile::vault_path_at(&root);
        let password_required = policy.require_master_password || personal;
        let unlocked = unlocked.filter(|result| !result.remembered || !password_required);
        let remembered = unlocked.is_none()
            && policy.problem.is_none()
            && !password_required
            && Vault::exists(&vault_path).unwrap_or(false)
            && matches!(
                Vault::startup_unlock_state(&vault_path),
                Ok(StartupUnlockState::Enabled)
            );
        match permission(
            &policy,
            personal || remembered,
            unlocked
                .as_ref()
                .is_some_and(|result| result.vault.is_unlocked()),
        ) {
            Permission::PolicyUnavailable(problem) => Self::failed(
                previous_window,
                format!("Could not apply the installed policy ({problem})."),
            ),
            Permission::PasswordRequired { managed } => {
                match StartupPassword::open(vault_path, managed) {
                    Ok(mut prompt) => {
                        let login = prompt.is_login();
                        let (window, opened) = previous_window
                            .map_or_else(|| startup_window(login), |id| (id, Task::done(id)));
                        let opened = opened.map(|id| Message::Vault(id, VaultMessage::FocusUnlock));
                        let task = if remembered {
                            opened.chain(
                                prompt
                                    .try_remembered()
                                    .map(move |message| Message::Vault(window, message)),
                            )
                        } else {
                            opened
                        };
                        (
                            Self(State::Locked(Box::new(Locked {
                                root,
                                window,
                                prompt,
                            }))),
                            task,
                        )
                    }
                    Err(error) => Self::failed(
                        previous_window,
                        format!("Could not open the required vault ({error})."),
                    ),
                }
            }
            Permission::Ready => {
                if unlocked
                    .as_ref()
                    .is_some_and(|result| result.recovery_key_changed)
                    && let Err(error) = profile::session::Store::purge_saved_output(&root)
                {
                    eprintln!("kortty: could not clear output from the previous vault ({error})");
                }
                #[cfg(target_os = "macos")]
                kortty_macos::initialize_desktop_notifications();
                let model_preparation = prepare_on_startup(root, &policy);
                let (workspace, task) =
                    Workspace::boot(policy, unlocked.map(|result| result.vault));
                let task = match previous_window {
                    Some(window) => Task::batch([task, window::close(window)]),
                    None => task,
                };
                (
                    Self(State::Running(Box::new(Running {
                        workspace,
                        _model_preparation: model_preparation,
                        runtime_exit: RuntimeExit::default(),
                    }))),
                    task,
                )
            }
        }
    }

    fn failed(previous_window: Option<window::Id>, error: String) -> (Self, Task<Message>) {
        eprintln!("kortty: {error}");
        let (window, opened) =
            previous_window.map_or_else(|| startup_window(false), |id| (id, Task::none()));
        (
            Self(State::Failed { window, error }),
            opened.map(|_| Message::Noop),
        )
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        let (id, result) = match &mut self.0 {
            State::Running(running) => {
                if matches!(message, Message::ExitReady) && !running.runtime_exit.ready() {
                    // AppKit may terminate without returning from the event loop.
                    // Reap model children before the workspace acknowledges Quit.
                    return running.runtime_exit.prepare(async {
                        crate::local_ai::runtime_package::shutdown();
                    });
                }
                return running.workspace.update(message);
            }
            State::Locked(gate) => {
                let message = match message {
                    Message::Vault(id, VaultMessage::FocusUnlock) if id == gate.window => {
                        return gate
                            .prompt
                            .focus_password()
                            .map(move |message| Message::Vault(id, message));
                    }
                    Message::Vault(id, message) if id == gate.window => message,
                    Message::Window(id, window::Event::CloseRequested | window::Event::Closed)
                        if id == gate.window =>
                    {
                        VaultMessage::Close
                    }
                    Message::Quit => VaultMessage::Close,
                    _ => return Task::none(),
                };
                (gate.window, gate.prompt.update(message))
            }
            State::Failed { window, .. } => match message {
                Message::Quit => return self.exit(),
                Message::Window(id, window::Event::CloseRequested | window::Event::Closed)
                    if id == *window =>
                {
                    return self.exit();
                }
                _ => return Task::none(),
            },
            State::Stopped => return Task::none(),
        };
        match result {
            StartupResult::Wait(task) => task.map(move |message| Message::Vault(id, message)),
            StartupResult::Focus => {
                let State::Locked(gate) = &self.0 else {
                    unreachable!("the password prompt remains active")
                };
                gate.prompt
                    .focus_password()
                    .map(move |message| Message::Vault(id, message))
            }
            StartupResult::Ready => {
                let State::Locked(gate) = std::mem::replace(&mut self.0, State::Stopped) else {
                    unreachable!("only the password prompt can finish authentication")
                };
                let remembered = gate.prompt.used_remembered();
                let (vault, recovery_key_changed) = gate.prompt.into_unlocked();
                let (ready, task) = Self::start(
                    gate.root,
                    ClipboardPolicy::load(),
                    Some(id),
                    Some(UnlockedVault {
                        vault,
                        remembered,
                        recovery_key_changed,
                    }),
                );
                *self = ready;
                task
            }
            StartupResult::Exit => self.exit(),
        }
    }

    fn exit(&mut self) -> Task<Message> {
        self.0 = State::Stopped;
        iced::exit()
    }

    pub(crate) fn view(&self, id: window::Id) -> Element<'_, Message> {
        match &self.0 {
            State::Running(running) => running.workspace.view(id),
            State::Locked(gate) if gate.window == id => gate
                .prompt
                .view()
                .map(move |message| Message::Vault(id, message)),
            State::Failed { window, error } if *window == id => scrollable(
                column![
                    text("Could not start kortty").size(21),
                    text(error).wrapping(text::Wrapping::WordOrGlyph),
                    button("Close").on_press(Message::Quit),
                ]
                .spacing(12)
                .padding(16),
            )
            .into(),
            _ => text("").into(),
        }
    }

    pub(crate) fn subscription(&self) -> Subscription<Message> {
        match &self.0 {
            State::Running(running) => running.workspace.subscription(),
            State::Locked(_) | State::Failed { .. } => {
                let events = event::listen_with(|event, status, id| match event {
                    Event::Window(
                        event @ (window::Event::CloseRequested | window::Event::Closed),
                    ) => Some(Message::Window(id, event)),
                    Event::Keyboard(keyboard::Event::KeyPressed {
                        physical_key: keyboard::key::Physical::Code(keyboard::key::Code::Escape),
                        ..
                    }) => Some(Message::Window(id, window::Event::CloseRequested)),
                    Event::Keyboard(keyboard::Event::KeyPressed {
                        physical_key:
                            keyboard::key::Physical::Code(
                                keyboard::key::Code::Enter | keyboard::key::Code::NumpadEnter,
                            ),
                        ..
                    }) if status == iced::event::Status::Ignored => {
                        Some(Message::Vault(id, VaultMessage::Unlock))
                    }
                    _ => None,
                });
                if let State::Locked(gate) = &self.0
                    && gate.prompt.is_animating()
                {
                    Subscription::batch([
                        events,
                        window::frames()
                            .with(gate.window)
                            .map(|(id, now)| Message::Vault(id, VaultMessage::LoginFrame(now))),
                    ])
                } else {
                    events
                }
            }
            State::Stopped => Subscription::none(),
        }
    }

    pub(crate) fn title(&self, id: window::Id) -> String {
        match &self.0 {
            State::Running(running) => running.workspace.title(id),
            State::Locked(_) => "Master Password".into(),
            _ => "kortty · Startup".into(),
        }
    }

    pub(crate) fn window_theme(&self, id: window::Id) -> Theme {
        match &self.0 {
            State::Running(running) => running.workspace.window_theme(id),
            _ => Theme::Dark,
        }
    }

    pub(crate) fn window_style(&self, theme: &Theme) -> iced::theme::Style {
        match &self.0 {
            State::Running(running) => running.workspace.window_style(theme),
            _ => iced::theme::default(theme),
        }
    }
}

fn startup_window(login: bool) -> (window::Id, Task<window::Id>) {
    window::open(window::Settings {
        size: if login {
            Size::new(1080.0, 560.0)
        } else {
            Size::new(780.0, 600.0)
        },
        min_size: Some(if login {
            Size::new(420.0, 320.0)
        } else {
            Size::new(360.0, 170.0)
        }),
        position: window::Position::Centered,
        exit_on_close_request: false,
        ..window::Settings::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_exit_defers_quit_until_cleanup_and_ignores_duplicate_ready_events() {
        use iced::futures::{FutureExt as _, StreamExt as _, executor::block_on};
        use iced_runtime::{Action, task};
        use std::sync::atomic::AtomicUsize;

        let mut exit = RuntimeExit::default();
        let calls = Arc::new(AtomicUsize::new(0));
        let completed = Arc::clone(&calls);
        let (release, pending) = async_channel::bounded(1);
        assert!(!exit.ready());
        let cleanup = exit.prepare(async move {
            pending.recv().await.unwrap();
            completed.fetch_add(1, Ordering::Relaxed);
        });
        let mut effects = task::into_stream(cleanup).unwrap();
        assert!(effects.next().now_or_never().is_none());
        assert!(!exit.ready());
        let duplicate = Arc::clone(&calls);
        assert!(
            task::into_stream(exit.prepare(async move {
                duplicate.fetch_add(100, Ordering::Relaxed);
            }))
            .is_none()
        );
        assert_eq!(calls.load(Ordering::Relaxed), 0);
        release.try_send(()).unwrap();
        assert!(matches!(
            block_on(effects.next()),
            Some(Action::Output(Message::ExitReady))
        ));
        assert!(exit.ready());
        assert_eq!(calls.load(Ordering::Relaxed), 1);
        assert!(block_on(effects.next()).is_none());
        assert!(task::into_stream(exit.prepare(async {})).is_none());
    }

    #[test]
    fn startup_gates_the_workspace_and_fails_closed_when_policy_is_unavailable() {
        let profile = crate::snippets::tests::Profile::new();
        let required = || ClipboardPolicy {
            require_master_password: true,
            ..ClipboardPolicy::default()
        };
        assert!(matches!(
            permission(&ClipboardPolicy::default(), false, false),
            Permission::Ready
        ));
        assert!(matches!(
            permission(&required(), false, true),
            Permission::Ready
        ));
        let (mut application, _) = Application::start(profile.0.clone(), required(), None, None);
        let State::Locked(gate) = &application.0 else {
            panic!("managed startup must wait for the vault");
        };
        let id = gate.window;
        assert!(!profile::vault_path_at(&profile.0).exists());
        let _ = application.update(Message::OpenVault(id));
        assert!(matches!(application.0, State::Locked(_)));
        let _ = application.update(Message::Window(id, window::Event::CloseRequested));
        assert!(matches!(application.0, State::Stopped));
        assert!(!profile::vault_path_at(&profile.0).exists());

        let unavailable = ClipboardPolicy {
            problem: Some("test policy cannot be read".into()),
            ..ClipboardPolicy::default()
        };
        assert!(matches!(
            permission(&unavailable, false, true),
            Permission::PolicyUnavailable(_)
        ));
        let (application, _) = Application::start(profile.0.clone(), unavailable, None, None);
        assert!(matches!(application.0, State::Failed { .. }));

        profile::save_new_atomic(
            &profile.0.join("window-settings.json"),
            br#"{"startup":{"require_master_password":true}}"#,
        )
        .unwrap();
        let (application, _) =
            Application::start(profile.0.clone(), ClipboardPolicy::default(), None, None);
        assert!(matches!(application.0, State::Locked(_)));
    }

    #[test]
    fn automatic_unlock_respects_both_personal_and_managed_password_requirements() {
        let profile = crate::snippets::tests::Profile::new();
        let path = profile::vault_path_at(&profile.0);
        let master = crate::vault_window::test_vault_password();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        drop(Vault::create(&path, &master[..]).unwrap());
        std::fs::write(path.with_extension("bin.startup-unlock"), b"enabled-v1").unwrap();
        let start = |policy| Application::start(profile.0.clone(), policy, None, None).0;
        let mut automatic = start(ClipboardPolicy::default());
        let State::Locked(gate) = &automatic.0 else {
            panic!("the workspace must wait for automatic authentication");
        };
        assert!(gate.prompt.used_remembered());
        let existing_window = gate.window;
        let managed = start(ClipboardPolicy {
            require_master_password: true,
            ..ClipboardPolicy::default()
        });
        assert!(matches!(managed.0, State::Locked(gate) if !gate.prompt.used_remembered()));

        profile::save_new_atomic(
            &profile.0.join("window-settings.json"),
            br#"{"startup":{"require_master_password":true}}"#,
        )
        .unwrap();
        let personal = start(ClipboardPolicy::default());
        assert!(matches!(personal.0, State::Locked(gate) if !gate.prompt.used_remembered()));
        let completed = crate::vault_window::Completion::unlock_fixture(&path, &master[..], true);
        let _ = automatic.update(Message::Vault(
            existing_window,
            VaultMessage::Completed(completed),
        ));
        assert!(matches!(
            automatic.0,
            State::Locked(gate) if gate.window == existing_window && !gate.prompt.used_remembered()
        ));
    }

    #[test]
    fn invalid_required_vault_location_does_not_fall_back_to_workspace_boot() {
        let profile = crate::snippets::tests::Profile::new();
        std::fs::create_dir_all(profile::vault_path_at(&profile.0)).unwrap();
        let policy = ClipboardPolicy {
            require_master_password: true,
            ..ClipboardPolicy::default()
        };
        let (application, _) = Application::start(profile.0.clone(), policy, None, None);
        assert!(matches!(
            application.0,
            State::Failed { error, .. } if error.starts_with("Could not open the required vault")
        ));
    }
}
