use super::*;
use crate::ai_manager::search::Target;
use crate::ai_manager::{Configuration, Dialog as Manager, Message as M};
use iced::advanced::{
    clipboard,
    widget::{Operation, operation},
};
use iced::futures::{StreamExt, executor::block_on};
use iced::keyboard::{Event, Key, Location, Modifiers, key, key::Named};
use iced::{Font, Rectangle, Renderer, Size, Vector};
use iced_runtime::{Action as Effect, UserInterface, user_interface::Cache};
use std::path::Path;

fn repository(id: &str) -> Repository {
    serde_json::from_value(id.into()).unwrap()
}

fn reviewed() -> Arc<Review> {
    let repository = repository("fixture/alpha");
    Arc::new(Review::from_test_metadata(
        repository.clone(),
        serde_json::json!({
            "id":repository.id(),"sha":"a".repeat(40),"siblings":[
                {"rfilename":"first.gguf","size":64,"lfs":{"size":64,"sha256":"b".repeat(64)}},
                {"rfilename":"last.gguf","size":128,"lfs":{"size":128,"sha256":"c".repeat(64)}}
            ]
        }),
    ))
}

fn mlx_review() -> Arc<MlxPackageReview> {
    let files = ["config.json", "tokenizer.json", "model.safetensors"]
        .map(|path| {
            serde_json::from_value(
                serde_json::json!({"path":path,"size":64,"digest":"d".repeat(64)}),
            )
            .unwrap()
        })
        .to_vec();
    Arc::new(MlxPackageReview {
        repository: repository("fixture/mlx"),
        revision: "e".repeat(40),
        published_at: None,
        files,
        bytes: 192,
    })
}

pub(in crate::ai_manager) fn install_fixture(manager: &mut Manager, kind: &str) {
    let hf = &mut manager.local.hf;
    hf.recommendations.memory = Some(16 * GIB);
    hf.query = "fixture".into();
    hf.repositories = [
        ("fixture/zulu", 1),
        ("fixture/alpha", 3),
        ("fixture/hidden", 64 * 1024),
    ]
    .map(|(id, mib)| {
        let mut model = ModelListing::for_test(repository(id));
        model.bytes = Some(mib * 1024 * 1024);
        model
    })
    .into();
    if kind == "results" {
        return;
    }
    hf.repository = Some(repository("fixture/alpha"));
    if kind == "selected" {
        return;
    }
    if kind == "filtered" {
        hf.repositories
            .retain(|model| model.repository.id() == "fixture/hidden");
        hf.repository = Some(repository("fixture/hidden"));
        return;
    }
    if kind == "paginated" {
        hf.next_pages = vec![Continuation::for_test("next-page")];
        return;
    }
    if matches!(kind, "mlx" | "mlx-paused") {
        let review = mlx_review();
        let mut model = ModelListing::for_test(review.repository.clone());
        model.format = Format::Mlx;
        model.bytes = Some(192);
        hf.repositories = vec![model];
        hf.repository = Some(review.repository.clone());
        if kind == "mlx" {
            hf.mlx_review = Some((review, None));
        } else {
            hf.mlx_paused = Some(review);
        }
        return;
    }
    let review = reviewed();
    hf.file = review.files.first().cloned();
    hf.review = Some(review);
    match kind {
        "unverified" => {
            hf.review = Some(Arc::new(Review::from_test_metadata(
                repository("fixture/alpha"),
                serde_json::json!({"id":"fixture/alpha","sha":"a".repeat(40),"siblings":[{"rfilename":"unsigned.gguf","size":64}]}),
            )));
            hf.file = None;
        }
        "recommended" => hf.reviewed_role = Some(RecommendationRole::Embedding),
        "paused" | "downloads-denied" => hf.paused = Some(hf.install_plan().unwrap()),
        "discard" => hf.discard_confirmed = true,
        "mlx-discard" => hf.mlx_discard_confirmed = true,
        "locked" => hf.token = Some("unavailable-vault-reference".into()),
        "progress" => {
            hf.progress = Some(Progress {
                received: 12,
                total: 48,
                resumable: true,
            });
            hf.pause = Some(Pause::for_test());
        }
        "reviewed" => {}
        _ => panic!("unknown Hub fixture"),
    }
    if kind == "downloads-denied" {
        manager.local.set_model_downloads_allowed(false);
    }
}

fn manager(root: &Path, kind: &str, editable: bool) -> Manager {
    let mut manager = Manager::new(
        Arc::new(Configuration::default()),
        root.into(),
        Vec::new(),
        editable,
        None,
    );
    install_fixture(&mut manager, kind);
    manager
}

struct Ui {
    renderer: Renderer,
    cache: Cache,
}
impl Ui {
    fn new() -> Self {
        Self {
            renderer: Renderer::new(Font::DEFAULT, 16.0.into()),
            cache: Cache::default(),
        }
    }
    fn apply(&mut self, manager: &Manager, task: Task<M>) {
        let Some(mut stream) = iced_runtime::task::into_stream(task) else {
            return;
        };
        while let Some(effect) = block_on(stream.next()) {
            let Effect::Widget(mut operation) = effect else {
                panic!("metadata selection must not start provider work")
            };
            let mut ui = UserInterface::build(
                manager.view(Vec::new(), Vec::new()),
                Size::new(800.0, 550.0),
                std::mem::take(&mut self.cache),
                &mut self.renderer,
            );
            loop {
                ui.operate(&self.renderer, operation.as_mut());
                let operation::Outcome::Chain(next) = operation.finish() else {
                    break;
                };
                operation = next;
            }
            self.cache = ui.into_cache();
        }
    }
    fn reveal(&mut self, manager: &mut Manager, setting: HubSetting) {
        let before = manager.local_state.clone();
        let selected = manager.local.hf.repository.clone();
        let task = manager.update(M::Search(Setting::Hub(setting).title().into()));
        self.apply(manager, task);
        let task = manager.update(M::SearchChoose);
        self.apply(manager, task);
        assert_eq!(manager.revealed.setting, Some(Setting::Hub(setting)));
        assert_eq!(manager.local_state, before);
        assert_eq!(manager.local.hf.repository, selected);
    }
    fn press(
        &mut self,
        manager: &Manager,
        key: Key,
        repeat: bool,
        modifiers: Modifiers,
        payload: Option<&str>,
    ) -> (Vec<M>, Vec<iced::event::Status>) {
        let mut ui = UserInterface::build(
            manager.view(Vec::new(), Vec::new()),
            Size::new(800.0, 550.0),
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let mut messages = Vec::new();
        let (_, statuses) = ui.update(
            &[iced::Event::Keyboard(Event::KeyPressed {
                modified_key: key.clone(),
                key,
                physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
                location: Location::Standard,
                modifiers,
                text: payload.map(Into::into),
                repeat,
            })],
            iced::mouse::Cursor::Unavailable,
            &mut self.renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        self.cache = ui.into_cache();
        (messages, statuses)
    }
    fn keys(&mut self, manager: &Manager, keys: &[Named]) -> Vec<M> {
        let mut messages = Vec::new();
        for key in keys {
            messages.extend(
                self.press(manager, Key::Named(*key), false, Modifiers::empty(), None)
                    .0,
            );
        }
        messages
    }
    fn dispatch(&mut self, manager: &mut Manager, message: M) {
        let task = manager.update(message);
        self.apply(manager, task);
    }
    fn selected_visible(&mut self, manager: &Manager) -> bool {
        struct Probe {
            target: iced::widget::Id,
            translation: Vector,
            clip: Rectangle,
            visible: bool,
            next_scroll: Option<(Rectangle, Vector)>,
        }
        impl Operation for Probe {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                let translation = self.translation;
                let clip = self.clip;
                if let Some((bounds, offset)) = self.next_scroll.take() {
                    let viewport = Rectangle {
                        x: bounds.x - self.translation.x,
                        y: bounds.y - self.translation.y,
                        ..bounds
                    };
                    self.clip = self.clip.intersection(&viewport).unwrap_or_default();
                    self.translation += offset;
                }
                operate(self);
                self.translation = translation;
                self.clip = clip;
            }
            fn container(&mut self, id: Option<&iced::widget::Id>, bounds: Rectangle) {
                if id == Some(&self.target) {
                    let bounds = Rectangle {
                        x: bounds.x - self.translation.x,
                        y: bounds.y - self.translation.y,
                        ..bounds
                    };
                    self.visible = bounds.x >= self.clip.x - 0.5
                        && bounds.y >= self.clip.y - 0.5
                        && bounds.x + bounds.width <= self.clip.x + self.clip.width + 0.5
                        && bounds.y + bounds.height <= self.clip.y + self.clip.height + 0.5;
                }
            }
            fn scrollable(
                &mut self,
                _: Option<&iced::widget::Id>,
                bounds: Rectangle,
                _: Rectangle,
                translation: Vector,
                _: &mut dyn operation::Scrollable,
            ) {
                self.next_scroll = Some((bounds, translation));
            }
        }
        let mut probe = Probe {
            target: manager.local.hf.browser_ids.selected_row.clone(),
            translation: Vector::ZERO,
            clip: Rectangle::with_size(Size::new(800.0, 550.0)),
            visible: false,
            next_scroll: None,
        };
        let mut ui = UserInterface::build(
            manager.view(Vec::new(), Vec::new()),
            Size::new(800.0, 550.0),
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        ui.operate(&self.renderer, &mut probe);
        self.cache = ui.into_cache();
        probe.visible
    }
}

fn expect_action(messages: &[M], check: impl Fn(&Action) -> bool) {
    assert!(
        matches!(messages,[M::Local(Message::HuggingFace(action))] if check(action)),
        "expected exactly one scoped Hub action"
    );
}

#[test]
fn repository_keyboard_uses_visible_sorted_rows_and_keeps_selection_separate_from_review() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = manager(&root.0, "results", true);
    let mut ui = Ui::new();
    ui.reveal(&mut manager, HubSetting::Repository);
    assert!(manager.local.hf.repository.is_none());
    let messages = ui.keys(&manager, &[Named::Home]);
    expect_action(
        &messages,
        |action| matches!(action,Action::Repository(repo) if repo.id()=="fixture/zulu"),
    );
    ui.dispatch(&mut manager, messages.into_iter().next().unwrap());
    assert!(ui.selected_visible(&manager));
    ui.dispatch(
        &mut manager,
        M::Local(Message::HuggingFace(Action::Sort(SortColumn::Model))),
    );
    let messages = ui.keys(&manager, &[Named::Home]);
    expect_action(
        &messages,
        |action| matches!(action,Action::Repository(repo) if repo.id()=="fixture/alpha"),
    );
    ui.dispatch(&mut manager, messages.into_iter().next().unwrap());
    for key in [Named::End, Named::PageDown, Named::ArrowDown] {
        let messages = ui.keys(&manager, &[key]);
        expect_action(
            &messages,
            |action| matches!(action,Action::Repository(repo) if repo.id()=="fixture/zulu"),
        );
        ui.dispatch(&mut manager, messages.into_iter().next().unwrap());
    }
    for key in [Named::Home, Named::PageUp, Named::ArrowUp] {
        let messages = ui.keys(&manager, &[key]);
        expect_action(
            &messages,
            |action| matches!(action,Action::Repository(repo) if repo.id()=="fixture/alpha"),
        );
        ui.dispatch(&mut manager, messages.into_iter().next().unwrap());
    }
    for key in [Named::Enter, Named::Space] {
        let messages = ui.keys(&manager, &[key]);
        expect_action(&messages, |action| matches!(action, Action::Repository(_)));
    }
    assert!(manager.local.hf.review.is_none());
    assert!(!manager.search_target_available(Target::Setting(Setting::Hub(HubSetting::Download))));
    assert!(!manager.dirty());
}

#[test]
fn repository_navigation_scrolls_the_last_row_and_returns_to_the_first() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = manager(&root.0, "results", true);
    let mut ui = Ui::new();
    manager.local.hf.repositories = (0..30)
        .map(|index| {
            let mut model =
                ModelListing::for_test(repository(&format!("fixture/model-{index:02}")));
            model.bytes = Some(1024);
            model
        })
        .collect();
    ui.reveal(&mut manager, HubSetting::Repository);
    for (key, expected) in [
        (Named::End, "fixture/model-29"),
        (Named::Home, "fixture/model-00"),
    ] {
        let messages = ui.keys(&manager, &[key]);
        expect_action(
            &messages,
            |action| matches!(action,Action::Repository(repo) if repo.id()==expected),
        );
        ui.dispatch(&mut manager, messages.into_iter().next().unwrap());
        assert!(
            ui.selected_visible(&manager),
            "the selected model name must be visible"
        );
        if key == Named::End {
            ui.apply(
                &manager,
                iced::widget::operation::snap_to(
                    manager.local.hf.browser_ids.viewport.clone(),
                    iced::widget::operation::RelativeOffset::START,
                ),
            );
            assert!(!ui.selected_visible(&manager));
            let messages = ui.keys(&manager, &[Named::End]);
            ui.dispatch(&mut manager, messages.into_iter().next().unwrap());
            assert!(
                ui.selected_visible(&manager),
                "reselecting must reveal the same row"
            );
        }
    }
}

#[test]
fn filtering_preserves_a_hidden_selection_and_space_restores_the_table() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = manager(&root.0, "filtered", true);
    let mut ui = Ui::new();
    ui.reveal(&mut manager, HubSetting::Repository);
    assert!(!ui.selected_visible(&manager));
    assert!(ui.keys(&manager, &[Named::ArrowDown]).is_empty());
    ui.reveal(&mut manager, HubSetting::ShowAllModels);
    let messages = ui.keys(&manager, &[Named::Space]);
    expect_action(&messages, |action| {
        matches!(action, Action::ShowAllModels(true))
    });
    ui.dispatch(&mut manager, messages.into_iter().next().unwrap());
    assert_eq!(
        manager.local.hf.repository.as_ref().unwrap().id(),
        "fixture/hidden"
    );
    ui.reveal(&mut manager, HubSetting::Repository);
    assert!(ui.selected_visible(&manager));
}

#[test]
fn selecting_another_repository_clears_the_old_review_and_download_authority() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = manager(&root.0, "reviewed", true);
    let mut ui = Ui::new();
    ui.reveal(&mut manager, HubSetting::Repository);
    assert!(manager.local.hf.install_plan().is_ok());
    let retained = manager.local.hf.install_plan().unwrap();
    let messages = ui.keys(&manager, &[Named::End]);
    ui.dispatch(&mut manager, messages.into_iter().next().unwrap());
    assert_eq!(manager.local.hf.install_plan().unwrap(), retained);
    assert!(ui.selected_visible(&manager));
    let messages = ui.keys(&manager, &[Named::Home]);
    ui.dispatch(&mut manager, messages.into_iter().next().unwrap());
    assert!(manager.local.hf.review.is_none());
    assert!(manager.local.hf.file.is_none());
    assert!(manager.local.hf.install_plan().is_err());
    assert!(!manager.dirty());
}

#[test]
fn selectors_cancel_reopen_and_emit_only_their_own_metadata_action() {
    for setting in [
        HubSetting::RecommendationRole,
        HubSetting::RecommendedModel,
        HubSetting::Format,
        HubSetting::Artifact,
        HubSetting::Purpose,
    ] {
        if setting == HubSetting::Format && !crate::local_ai::mlx_runtime::supported() {
            continue;
        }
        let root = crate::snippets::tests::Profile::new();
        let mut manager = manager(&root.0, "reviewed", true);
        let mut ui = Ui::new();
        ui.reveal(&mut manager, setting);
        assert!(
            ui.keys(&manager, &[Named::Space, Named::End, Named::Escape])
                .is_empty()
        );
        let messages = ui.keys(&manager, &[Named::Space, Named::End, Named::Enter]);
        expect_action(&messages, |action| {
            matches!(
                (setting, action),
                (
                    HubSetting::RecommendationRole,
                    Action::RecommendationRole(RecommendationRole::Embedding)
                ) | (HubSetting::RecommendedModel, Action::Recommendation(_))
                    | (HubSetting::Format, Action::Format(FormatFilter::Mlx))
                    | (HubSetting::Artifact, Action::Artifact(_))
                    | (HubSetting::Purpose, Action::Purpose(Purpose::Embedding))
            )
        });
        assert!(!manager.local.busy());
        assert!(!manager.dirty());
    }
}

#[test]
fn artifact_and_purpose_selection_bind_the_original_commit_and_file_digest() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = manager(&root.0, "reviewed", true);
    let mut ui = Ui::new();
    ui.reveal(&mut manager, HubSetting::Artifact);
    let messages = ui.keys(&manager, &[Named::Space, Named::End, Named::Enter]);
    ui.dispatch(&mut manager, messages.into_iter().next().unwrap());
    ui.reveal(&mut manager, HubSetting::Purpose);
    let messages = ui.keys(&manager, &[Named::Space, Named::End, Named::Enter]);
    ui.dispatch(&mut manager, messages.into_iter().next().unwrap());
    let plan = manager.local.hf.install_plan().unwrap();
    assert_eq!(plan.revision, "a".repeat(40));
    assert_eq!(plan.file.path(), "last.gguf");
    assert_eq!(plan.file.digest(), "c".repeat(64));
    assert_eq!(plan.purpose, Purpose::Embedding);
    ui.reveal(&mut manager, HubSetting::Download);
    expect_action(&ui.keys(&manager, &[Named::Enter]), |action| {
        matches!(action, Action::Download)
    });
    assert!(!manager.local.busy());
}

#[test]
fn action_buttons_emit_exactly_one_action_without_implicit_network_or_repeat_activation() {
    for (kind, setting) in [
        ("selected", HubSetting::Search),
        ("selected", HubSetting::ReviewRepository),
        ("selected", HubSetting::ReviewRecommendation),
        ("paginated", HubSetting::LoadMore),
        ("reviewed", HubSetting::Download),
        ("paused", HubSetting::Resume),
        ("selected", HubSetting::FindPaused),
        ("selected", HubSetting::DiscardPaused),
        ("mlx", HubSetting::ReviewMlx),
        ("mlx", HubSetting::DownloadMlx),
        ("mlx-paused", HubSetting::ResumeMlx),
        ("mlx", HubSetting::FindPausedMlx),
        ("mlx", HubSetting::DiscardPausedMlx),
    ] {
        if matches!(
            setting,
            HubSetting::ReviewMlx
                | HubSetting::DownloadMlx
                | HubSetting::ResumeMlx
                | HubSetting::FindPausedMlx
                | HubSetting::DiscardPausedMlx
        ) && !crate::local_ai::mlx_runtime::supported()
        {
            continue;
        }
        let root = crate::snippets::tests::Profile::new();
        let mut manager = manager(&root.0, kind, true);
        let mut ui = Ui::new();
        ui.reveal(&mut manager, setting);
        let messages = ui.keys(&manager, &[Named::Enter]);
        expect_action(&messages, |action| {
            matches!(
                (setting, action),
                (HubSetting::Search, Action::Search)
                    | (
                        HubSetting::ReviewRepository | HubSetting::ReviewMlx,
                        Action::Review
                    )
                    | (
                        HubSetting::ReviewRecommendation,
                        Action::ReviewRecommendation
                    )
                    | (HubSetting::LoadMore, Action::LoadMore(_))
                    | (HubSetting::Download, Action::Download)
                    | (HubSetting::Resume, Action::Resume)
                    | (HubSetting::FindPaused, Action::ReadPaused)
                    | (HubSetting::DiscardPaused, Action::DiscardPaused)
                    | (HubSetting::DownloadMlx, Action::DownloadMlx)
                    | (HubSetting::ResumeMlx, Action::ResumeMlx)
                    | (HubSetting::FindPausedMlx, Action::ReadPausedMlx)
                    | (HubSetting::DiscardPausedMlx, Action::DiscardPausedMlx)
            )
        });
        let (repeated, status) = ui.press(
            &manager,
            Key::Named(Named::Enter),
            true,
            Modifiers::empty(),
            None,
        );
        assert!(repeated.is_empty());
        assert_eq!(status, [iced::event::Status::Captured]);
        assert!(!manager.local.busy());
        assert!(!manager.dirty());
    }
}

#[test]
fn gguf_and_mlx_discard_reviews_require_an_explicit_confirmation_and_can_be_kept() {
    for (discard, keep, mlx) in [
        (HubSetting::DiscardPaused, HubSetting::KeepPaused, false),
        (
            HubSetting::DiscardPausedMlx,
            HubSetting::KeepPausedMlx,
            true,
        ),
    ] {
        if mlx && !crate::local_ai::mlx_runtime::supported() {
            continue;
        }
        let root = crate::snippets::tests::Profile::new();
        let mut manager = manager(&root.0, "paused", true);
        let plan = manager.local.hf.paused.clone();
        let mut ui = Ui::new();
        ui.reveal(&mut manager, discard);
        let messages = ui.keys(&manager, &[Named::Space]);
        ui.dispatch(&mut manager, messages.into_iter().next().unwrap());
        assert_eq!(manager.local.hf.mlx_discard_confirmed, mlx);
        assert_eq!(manager.local.hf.discard_confirmed, !mlx);
        assert_eq!(manager.local.hf.paused, plan);
        assert!(!manager.local.busy());
        ui.reveal(&mut manager, discard);
        expect_action(&ui.keys(&manager, &[Named::Enter]), |action| {
            matches!(
                (mlx, action),
                (false, Action::DiscardPaused) | (true, Action::DiscardPausedMlx)
            )
        });
        ui.reveal(&mut manager, keep);
        let messages = ui.keys(&manager, &[Named::Enter]);
        expect_action(&messages, |action| matches!(action, Action::CancelDiscard));
        ui.dispatch(&mut manager, messages.into_iter().next().unwrap());
        assert!(!manager.local.hf.discard_confirmed && !manager.local.hf.mlx_discard_confirmed);
        assert_eq!(manager.local.hf.paused, plan);
    }
}

#[test]
fn unavailable_review_artifacts_and_fixed_recommendation_purpose_cannot_be_changed() {
    for (kind, setting) in [
        ("unverified", HubSetting::Artifact),
        ("unverified", HubSetting::Download),
        ("recommended", HubSetting::Purpose),
    ] {
        let root = crate::snippets::tests::Profile::new();
        let mut manager = manager(&root.0, kind, true);
        let mut ui = Ui::new();
        ui.reveal(&mut manager, setting);
        let messages = ui.keys(&manager, &[Named::Space, Named::End, Named::Enter]);
        assert!(
            !messages
                .iter()
                .any(|message| matches!(message, M::Local(Message::HuggingFace(_))))
        );
    }
}

#[test]
fn permission_guards_disable_requests_but_recovery_controls_remain_available() {
    for guard in ["readonly", "features", "worker", "locked"] {
        let root = crate::snippets::tests::Profile::new();
        let mut manager = manager(
            &root.0,
            if guard == "locked" {
                "locked"
            } else {
                "reviewed"
            },
            guard != "readonly",
        );
        if guard == "features" {
            manager.general.features_enabled = false;
        }
        if guard == "worker" {
            manager.local.request = Some(super::super::Request::Runtime {
                cancel: runtime_package::Cancel::test_token().0,
                requires_ai: true,
            });
        }
        for setting in [
            HubSetting::Search,
            HubSetting::ReviewRecommendation,
            HubSetting::ReviewRepository,
            HubSetting::Download,
        ] {
            let mut ui = Ui::new();
            ui.reveal(&mut manager, setting);
            assert!(
                !ui.keys(&manager, &[Named::Enter])
                    .iter()
                    .any(|message| matches!(message, M::Local(Message::HuggingFace(_))))
            );
        }
    }
    let root = crate::snippets::tests::Profile::new();
    let mut manager = manager(&root.0, "downloads-denied", true);
    let mut ui = Ui::new();
    assert!(!manager.search_target_available(Target::Setting(Setting::Hub(HubSetting::Download))));
    ui.reveal(&mut manager, HubSetting::DiscardPaused);
    expect_action(&ui.keys(&manager, &[Named::Space]), |action| {
        matches!(action, Action::DiscardPaused)
    });
}

#[test]
fn active_download_pause_remains_a_separate_cancellation_action() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = manager(&root.0, "progress", true);
    manager.local.request = Some(super::super::Request::Runtime {
        cancel: runtime_package::Cancel::test_token().0,
        requires_ai: true,
    });
    let mut ui = Ui::new();
    ui.reveal(&mut manager, HubSetting::Pause);
    let messages = ui.keys(&manager, &[Named::Space]);
    expect_action(&messages, |action| matches!(action, Action::Pause));
    ui.dispatch(&mut manager, messages.into_iter().next().unwrap());
    assert!(manager.local.hf.pause.is_none());
    assert!(!manager.dirty());
}

#[test]
fn native_command_payloads_do_not_change_the_hub_query() {
    for command in ["f", "s", "w"] {
        let root = crate::snippets::tests::Profile::new();
        let mut manager = manager(&root.0, "selected", true);
        let mut ui = Ui::new();
        ui.reveal(&mut manager, HubSetting::Query);
        let (messages, status) = ui.press(
            &manager,
            Key::Character(command.into()),
            false,
            Modifiers::COMMAND,
            Some(command),
        );
        assert_eq!(status, [iced::event::Status::Captured]);
        assert!(matches!(
            (command, messages.as_slice()),
            ("f", [M::Find]) | ("s", [M::Save]) | ("w", [M::Close])
        ));
        assert_eq!(manager.local.hf.query, "fixture");
        assert!(!manager.dirty());
    }
}

#[test]
fn sortable_headers_are_reachable_visible_and_preserve_repository_review_and_focus() {
    use crate::ai_manager::local::navigation_tests::Ui as HeaderUi;
    let root = crate::snippets::tests::Profile::new();
    for size in [Size::new(800.0, 550.0), Size::new(1120.0, 800.0)] {
        let mut manager = manager(&root.0, "selected", true);
        manager.page = crate::ai_manager::Page::LocalModels;
        let selected = manager.local.hf.repository.clone();
        let mut ui = HeaderUi::new(size);
        for column in browser::SortColumn::ALL {
            if column == SortColumn::Format && !crate::local_ai::mlx_runtime::supported() {
                continue;
            }
            let id = column.keyboard_id();
            for _ in 0..120 {
                if ui
                    .probe(&manager)
                    .iter()
                    .any(|item| item.focused && item.id == Some(id.clone()))
                {
                    break;
                }
                ui.tab(&manager, false);
            }
            assert_eq!(ui.focused(&manager).1, Some(id.clone()));
            for key in [Named::Space, Named::Enter] {
                assert!(ui.press_event(&manager, key, false, true).0.is_empty());
                let messages = ui.press(&manager, key, false).0;
                expect_action(
                    &messages,
                    |action| matches!(action, Action::Sort(actual) if *actual == column),
                );
                let task = manager.update(messages.into_iter().next().unwrap());
                ui.apply(&manager, task);
                assert_eq!(ui.focused(&manager).1, Some(id.clone()));
                assert_eq!(manager.local.hf.repository, selected);
                assert!(manager.local.hf.review.is_none() && manager.local.hf.file.is_none());
                assert!(!manager.local.busy() && !manager.dirty());
            }
        }
        for backwards in [true, false] {
            ui.cycle(&manager, backwards);
        }
    }
}

#[test]
fn pointer_header_then_enter_sorts_without_activating_the_repository_table() {
    use crate::ai_manager::local::navigation_tests::Ui as HeaderUi;
    let root = crate::snippets::tests::Profile::new();
    let mut manager = manager(&root.0, "selected", true);
    manager.page = crate::ai_manager::Page::LocalModels;
    let mut ui = HeaderUi::new(Size::new(800.0, 550.0));
    let id = SortColumn::Memory.keyboard_id();
    for _ in 0..120 {
        if ui
            .probe(&manager)
            .iter()
            .any(|item| item.focused && item.id == Some(id.clone()))
        {
            break;
        }
        ui.tab(&manager, false);
    }
    assert_eq!(ui.focused(&manager).1, Some(id.clone()));
    let messages = ui.click_control(&manager, id.clone());
    expect_action(&messages, |action| {
        matches!(action, Action::Sort(SortColumn::Memory))
    });
    let task = manager.update(messages.into_iter().next().unwrap());
    ui.apply(&manager, task);
    assert_eq!(ui.focused(&manager).1, Some(id));
    let messages = ui.press(&manager, Named::Enter, false).0;
    expect_action(&messages, |action| {
        matches!(action, Action::Sort(SortColumn::Memory))
    });
    assert!(manager.local.hf.review.is_none());
}

#[test]
fn readonly_hub_headers_offer_no_keyboard_sort_action() {
    use crate::ai_manager::local::navigation_tests::Ui as HeaderUi;
    let root = crate::snippets::tests::Profile::new();
    let mut manager = manager(&root.0, "selected", false);
    manager.page = crate::ai_manager::Page::LocalModels;
    let mut ui = HeaderUi::new(Size::new(800.0, 550.0));
    assert!(!ui.probe(&manager).iter().any(|item| {
        browser::SortColumn::ALL
            .iter()
            .any(|column| item.id == Some(column.keyboard_id()))
    }));
}
