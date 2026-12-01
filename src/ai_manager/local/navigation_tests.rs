use super::*;
use crate::ai_manager::search::{
    Control, HubSetting, LocalPreference, ManagedSetting, MlxSetting, Setting,
};
use crate::ai_manager::{Configuration, Dialog as Manager, Message as M, Page};
use iced::advanced::{
    clipboard,
    widget::{Operation, operation},
};
use iced::futures::{StreamExt, executor::block_on};
use iced::keyboard::{Event, Key, Location, Modifiers, key, key::Named};
use iced::widget::Id;
use iced::{Font, Rectangle, Renderer, Size, Vector};
use iced_runtime::{Action as Effect, UserInterface, user_interface::Cache};

pub(in crate::ai_manager) struct Ui {
    renderer: Renderer,
    cache: Cache,
    size: Size,
    child: bool,
}
pub(in crate::ai_manager) struct Focus {
    pub(in crate::ai_manager) id: Option<iced::widget::Id>,
    pub(in crate::ai_manager) focused: bool,
    pub(in crate::ai_manager) visible: bool,
    bounds: Rectangle,
    clip: Rectangle,
}
struct Probe {
    items: Vec<Focus>,
    translation: Vector,
    clip: Rectangle,
    next_scroll: Option<(Rectangle, Vector)>,
}
impl Operation for Probe {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        let previous = (self.translation, self.clip);
        if let Some((bounds, offset)) = self.next_scroll.take() {
            let actual = Rectangle {
                x: bounds.x - self.translation.x,
                y: bounds.y - self.translation.y,
                ..bounds
            };
            self.clip = self.clip.intersection(&actual).unwrap_or_default();
            self.translation += offset;
        }
        operate(self);
        (self.translation, self.clip) = previous;
    }
    fn focusable(
        &mut self,
        id: Option<&iced::widget::Id>,
        bounds: Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        let actual = Rectangle {
            x: bounds.x - self.translation.x,
            y: bounds.y - self.translation.y,
            ..bounds
        };
        self.items.push(Focus {
            id: id.cloned(),
            focused: state.is_focused(),
            bounds: actual,
            clip: self.clip,
            visible: actual.x >= self.clip.x - 0.5
                && actual.y >= self.clip.y - 0.5
                && actual.x + actual.width <= self.clip.x + self.clip.width + 0.5
                && actual.y + actual.height <= self.clip.y + self.clip.height + 0.5,
        });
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
impl Ui {
    pub(in crate::ai_manager) fn new(size: Size) -> Self {
        Self {
            renderer: Renderer::new(Font::DEFAULT, 16.0.into()),
            cache: Cache::default(),
            size,
            child: false,
        }
    }
    pub(in crate::ai_manager) fn child(size: Size) -> Self {
        Self {
            child: true,
            ..Self::new(size)
        }
    }
    fn view<'a>(&self, manager: &'a Manager) -> Element<'a, M> {
        if self.child {
            manager
                .runtime_review_view()
                .or_else(|| manager.model_configuration_view())
                .or_else(|| manager.model_review_view())
                .or_else(|| manager.knowledge_settings_view(Vec::new()))
                .expect("native child view")
        } else {
            manager.view(Vec::new(), Vec::new())
        }
    }
    pub(in crate::ai_manager) fn apply(&mut self, manager: &Manager, task: Task<M>) {
        assert!(
            self.collect(manager, task).is_empty(),
            "focus traversal must not start work"
        );
    }
    pub(in crate::ai_manager) fn collect(&mut self, manager: &Manager, task: Task<M>) -> Vec<M> {
        let mut messages = Vec::new();
        let Some(mut stream) = iced_runtime::task::into_stream(task) else {
            return messages;
        };
        while let Some(effect) = block_on(stream.next()) {
            let mut operation = match effect {
                Effect::Widget(operation) => operation,
                Effect::Output(message) => {
                    messages.push(message);
                    continue;
                }
                _ => panic!("unexpected inventory effect"),
            };
            let mut ui = UserInterface::build(
                self.view(manager),
                self.size,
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
        messages
    }
    pub(in crate::ai_manager) fn press(
        &mut self,
        manager: &Manager,
        key: Named,
        backwards: bool,
    ) -> (Vec<M>, Vec<iced::event::Status>) {
        self.press_event(manager, key, backwards, false)
    }
    pub(in crate::ai_manager) fn press_event(
        &mut self,
        manager: &Manager,
        key: Named,
        backwards: bool,
        repeat: bool,
    ) -> (Vec<M>, Vec<iced::event::Status>) {
        self.press_key(
            manager,
            Key::Named(key),
            if backwards {
                Modifiers::SHIFT
            } else {
                Modifiers::empty()
            },
            repeat,
        )
    }
    pub(in crate::ai_manager) fn press_key(
        &mut self,
        manager: &Manager,
        key: Key,
        modifiers: Modifiers,
        repeat: bool,
    ) -> (Vec<M>, Vec<iced::event::Status>) {
        let mut ui = UserInterface::build(
            self.view(manager),
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let mut messages = Vec::new();
        let (_, statuses) = ui.update(
            &[iced::Event::Keyboard(Event::KeyPressed {
                key: key.clone(),
                modified_key: key.clone(),
                physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
                location: Location::Standard,
                modifiers,
                text: (key == Key::Named(Named::Tab)).then(|| "\t".into()),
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
    pub(in crate::ai_manager) fn reveal(&mut self, manager: &mut Manager, setting: Setting) {
        let task = manager.update(M::Search(setting.title().into()));
        self.apply(manager, task);
        let task = manager.update(M::SearchChoose);
        self.apply(manager, task);
        assert_eq!(manager.revealed.setting, Some(setting));
    }
    pub(in crate::ai_manager) fn tab(&mut self, manager: &Manager, backwards: bool) {
        let (messages, statuses) = self.press(manager, Named::Tab, backwards);
        assert!(
            messages.is_empty(),
            "Tab must not select or approve anything: {messages:?}"
        );
        assert_eq!(statuses, [iced::event::Status::Ignored]);
        let task = if self.child {
            manager.focus_child_next(backwards)
        } else {
            manager.focus_next(backwards)
        }
        .unwrap();
        self.apply(manager, task);
    }
    pub(in crate::ai_manager) fn click_control(&mut self, manager: &Manager, target: Id) -> Vec<M> {
        let bounds = self
            .probe(manager)
            .into_iter()
            .find(|item| item.id == Some(target.clone()) && item.visible)
            .expect("visible pointer target")
            .bounds;
        let mut ui = UserInterface::build(
            self.view(manager),
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let mut messages = Vec::new();
        ui.update(
            &[
                iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left)),
                iced::Event::Mouse(iced::mouse::Event::ButtonReleased(
                    iced::mouse::Button::Left,
                )),
            ],
            iced::mouse::Cursor::Available(bounds.center()),
            &mut self.renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        self.cache = ui.into_cache();
        messages
    }
    pub(in crate::ai_manager) fn probe(&mut self, manager: &Manager) -> Vec<Focus> {
        let mut probe = Probe {
            items: Vec::new(),
            translation: Vector::ZERO,
            clip: Rectangle::with_size(self.size),
            next_scroll: None,
        };
        let mut ui = UserInterface::build(
            self.view(manager),
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        ui.operate(&self.renderer, &mut probe);
        self.cache = ui.into_cache();
        probe.items
    }
    pub(in crate::ai_manager) fn focused(
        &mut self,
        manager: &Manager,
    ) -> (usize, Option<iced::widget::Id>) {
        let items = self.probe(manager);
        let selected: Vec<_> = items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.focused)
            .collect();
        assert_eq!(selected.len(), 1, "exactly one control must retain focus");
        let (index, focused) = selected[0];
        assert!(
            focused.visible,
            "focused control {index} {:?} must be completely visible: bounds {:?}, clip {:?}",
            focused.id, focused.bounds, focused.clip
        );
        (index, focused.id.clone())
    }
    pub(in crate::ai_manager) fn cycle(
        &mut self,
        manager: &Manager,
        backwards: bool,
    ) -> Vec<Option<iced::widget::Id>> {
        let count = self.probe(manager).len();
        let start = self.focused(manager).0;
        let mut visited = Vec::new();
        for step in 1..=count {
            self.tab(manager, backwards);
            let (index, id) = self.focused(manager);
            let expected = if backwards {
                (start + count - step) % count
            } else {
                (start + step) % count
            };
            assert_eq!(
                index, expected,
                "must visit every enabled control exactly once"
            );
            visited.push(id);
        }
        visited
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
    huggingface::keyboard_tests::install_fixture(&mut manager, kind);
    manager
}

#[test]
fn tab_from_an_open_role_menu_cancels_it_and_moves_to_the_recommended_model() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = manager(&root.0, "selected", true);
    let mut ui = Ui::new(Size::new(800.0, 550.0));
    ui.reveal(&mut manager, Setting::Hub(HubSetting::RecommendationRole));
    assert!(ui.press(&manager, Named::Space, false).0.is_empty());
    assert!(ui.press(&manager, Named::End, false).0.is_empty());
    ui.tab(&manager, false);
    assert_eq!(
        ui.focused(&manager).1,
        Some(
            manager
                .revealed
                .control_id(Setting::Hub(HubSetting::RecommendedModel))
        )
    );
    assert!(ui.press(&manager, Named::Space, false).0.is_empty());
    let (messages, _) = ui.press(&manager, Named::Enter, false);
    assert!(matches!(
        messages.as_slice(),
        [M::Local(Message::HuggingFace(
            huggingface::Action::Recommendation(_)
        ))]
    ));
    ui.tab(&manager, true);
    assert_eq!(
        ui.focused(&manager).1,
        Some(
            manager
                .revealed
                .control_id(Setting::Hub(HubSetting::RecommendationRole))
        )
    );
    assert!(!manager.local.busy() && !manager.dirty());
}

#[test]
fn local_models_tab_cycles_every_enabled_control_and_scrolls_at_both_sizes() {
    let root = crate::snippets::tests::Profile::new();
    for size in [Size::new(800.0, 550.0), Size::new(1120.0, 800.0)] {
        for kind in [
            "selected",
            "reviewed",
            "paused",
            "discard",
            "mlx",
            "mlx-paused",
            "mlx-discard",
            "filtered",
        ] {
            let mut manager = manager(&root.0, kind, true);
            manager.local.offline_runtime_open = true;
            let mut ui = Ui::new(size);
            ui.reveal(&mut manager, Setting::Hub(HubSetting::RecommendationRole));
            for backwards in [false, true] {
                let visited = ui.cycle(&manager, backwards);
                for setting in [
                    Setting::Control(Control::InstallStableRuntime),
                    Setting::Control(Control::RuntimeVersionsEntry),
                    Setting::Control(Control::HideSignedPackage),
                    Setting::Managed(ManagedSetting::OpenImport),
                    Setting::Managed(ManagedSetting::Refresh),
                    Setting::Hub(HubSetting::Access),
                    Setting::Hub(HubSetting::RecommendationRole),
                    Setting::Hub(HubSetting::RecommendedModel),
                    Setting::Hub(HubSetting::Search),
                ] {
                    assert!(
                        visited.contains(&Some(manager.revealed.control_id(setting))),
                        "missing {setting:?}"
                    );
                }
            }
            if kind == "selected" && crate::local_ai::mlx_runtime::supported() {
                let check = Setting::Mlx(MlxSetting::CheckOnline);
                ui.reveal(&mut manager, check);
                assert_eq!(manager.local.runtime_selection, super::RuntimeKind::Mlx);
                for backwards in [false, true] {
                    let visited = ui.cycle(&manager, backwards);
                    for setting in [
                        check,
                        Setting::Control(Control::InstallStableRuntime),
                        Setting::Control(Control::OpenSignedPackage),
                    ] {
                        assert!(
                            visited.contains(&Some(manager.revealed.control_id(setting))),
                            "missing {setting:?}"
                        );
                    }
                }
            }
            assert!(!manager.local.busy() && !manager.dirty());
        }
    }
}

#[test]
fn local_preferences_tab_cycles_roles_runtime_and_hub_without_starting_an_inventory() {
    let root = crate::snippets::tests::Profile::new();
    for (section, setting) in [
        (LocalSection::Roles, Setting::Role(Role::Coding)),
        (
            LocalSection::Runtime,
            Setting::LocalPreference(LocalPreference::RuntimeUpdatePolicy),
        ),
        (
            LocalSection::HuggingFace,
            Setting::LocalPreference(LocalPreference::HubAccess),
        ),
    ] {
        let mut manager = manager(&root.0, "selected", true);
        manager.page = Page::LocalPreferences;
        manager.local_section = section;
        let mut ui = Ui::new(Size::new(800.0, 550.0));
        ui.reveal(&mut manager, setting);
        ui.cycle(&manager, false);
        ui.cycle(&manager, true);
        assert!(!manager.local.busy() && !manager.dirty());
    }
}

#[test]
fn disabled_controls_are_skipped_and_an_owned_worker_can_be_cancelled_without_new_work() {
    let root = crate::snippets::tests::Profile::new();
    for guard in ["readonly", "features", "worker"] {
        let mut manager = manager(&root.0, "reviewed", guard != "readonly");
        manager.page = Page::LocalModels;
        if guard == "features" {
            manager.general.features_enabled = false
        }
        if guard == "worker" {
            manager.local.request = Some(Request::Runtime {
                cancel: runtime_package::Cancel::test_token().0,
                requires_ai: true,
            });
        }
        let mut ui = Ui::new(Size::new(800.0, 550.0));
        ui.apply(
            &manager,
            iced::widget::operation::focus(manager.search_id.clone()),
        );
        let visited = ui.cycle(&manager, false);
        assert!(
            !visited.contains(&Some(
                manager
                    .revealed
                    .control_id(Setting::Hub(HubSetting::Search))
            ))
        );
        assert!(
            !visited.contains(&Some(
                manager
                    .revealed
                    .control_id(Setting::Control(Control::InstallStableRuntime))
            ))
        );
        if guard == "worker" {
            let task = manager.update(M::Search("Cancel runtime request".into()));
            ui.apply(&manager, task);
            let task = manager.update(M::SearchChoose);
            ui.apply(&manager, task);
            assert_eq!(
                ui.focused(&manager).1,
                Some(
                    manager
                        .revealed
                        .control_id(Setting::Control(Control::CancelRuntimeRequest))
                )
            );
            let (messages, _) = ui.press(&manager, Named::Enter, false);
            assert!(matches!(messages.as_slice(), [M::Local(Message::Cancel)]));
            assert!(manager.local.busy());
        }
    }
}

#[test]
fn close_review_traps_tab_and_search_or_child_forms_do_not_cycle_the_parent() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = manager(&root.0, "selected", true);
    manager.page = Page::LocalModels;
    manager.search = "unsubmitted search".into();
    assert!(manager.focus_next(false).is_none());
    manager.prompt_close(Some(1));
    let mut ui = Ui::new(Size::new(800.0, 550.0));
    let task = manager.focus_next(false).unwrap();
    ui.apply(&manager, task);
    assert_eq!(ui.probe(&manager).iter().filter(|f| f.focused).count(), 1);
    let (messages, _) = ui.press(&manager, Named::Space, false);
    assert!(matches!(messages.as_slice(), [M::CloseAnswer(false)]));
    ui.tab(&manager, false);
    let (messages, _) = ui.press(&manager, Named::Space, false);
    assert!(matches!(messages.as_slice(), [M::CloseAnswer(true)]));
    ui.tab(&manager, false);
    let (messages, _) = ui.press(&manager, Named::Space, false);
    assert!(matches!(messages.as_slice(), [M::CloseAnswer(false)]));
    manager.close_token = None;
    manager.search.clear();
    manager.local.online.review = Some(online::Review::Versions);
    assert!(manager.focus_next(false).is_none());
}

#[test]
fn runtime_and_managed_actions_emit_only_their_explicit_messages_without_repeat() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = manager(&root.0, "selected", true);
    for setting in [
        Setting::Control(Control::InstallStableRuntime),
        Setting::Control(Control::RuntimeVersionsEntry),
        Setting::Control(Control::OpenSignedPackage),
        Setting::Control(Control::DiscardRuntimeDownload),
        Setting::Managed(ManagedSetting::OpenImport),
        Setting::Managed(ManagedSetting::Refresh),
        Setting::Mlx(MlxSetting::CheckOnline),
    ] {
        if matches!(setting, Setting::Mlx(_)) && !crate::local_ai::mlx_runtime::supported() {
            continue;
        }
        let mut ui = Ui::new(Size::new(800.0, 550.0));
        ui.reveal(&mut manager, setting);
        let (messages, status) = ui.press(&manager, Named::Enter, false);
        assert_eq!(status, [iced::event::Status::Captured]);
        assert!(
            matches!(
                (setting, messages.as_slice()),
                (
                    Setting::Control(Control::InstallStableRuntime),
                    [M::Local(Message::RuntimeAction(
                        super::RuntimeKind::Llama,
                        Control::InstallStableRuntime
                    ))]
                ) | (
                    Setting::Control(Control::RuntimeVersionsEntry),
                    [M::Local(Message::RuntimeAction(
                        super::RuntimeKind::Llama,
                        Control::RuntimeVersionsEntry
                    ))]
                ) | (
                    Setting::Control(Control::OpenSignedPackage),
                    [M::Local(Message::RuntimeAction(
                        super::RuntimeKind::Llama,
                        Control::OpenSignedPackage
                    ))]
                ) | (
                    Setting::Control(Control::DiscardRuntimeDownload),
                    [M::Local(Message::ReviewRuntimeDownloadDiscard(true))]
                ) | (
                    Setting::Managed(ManagedSetting::OpenImport),
                    [M::Local(Message::Managed(managed::Message::Browse))]
                ) | (
                    Setting::Managed(ManagedSetting::Refresh),
                    [M::Local(Message::Managed(managed::Message::Refresh))]
                ) | (
                    Setting::Mlx(MlxSetting::CheckOnline),
                    [M::Local(Message::RuntimeAction(
                        super::RuntimeKind::Mlx,
                        Control::RuntimeVersionsEntry
                    ))]
                )
            ),
            "wrong action for {setting:?}: {messages:?}"
        );
        let (repeated, status) = ui.press_event(&manager, Named::Enter, false, true);
        assert!(repeated.is_empty());
        assert_eq!(status, [iced::event::Status::Captured]);
        assert!(!manager.local.busy());
    }
}

pub(in crate::ai_manager) fn install_service_models(manager: &mut Manager) {
    manager.local.models = vec!["fixture-a".into(), "fixture-z".into()];
    manager.local.model = Some("fixture-a".into());
}

#[test]
fn discovered_service_models_use_their_own_picker_without_starting_an_inventory() {
    let root = crate::snippets::tests::Profile::new();
    for editable in [true, false] {
        let mut manager = manager(&root.0, "selected", editable);
        install_service_models(&mut manager);
        let before = manager.local_state.clone();
        let mut ui = Ui::new(Size::new(800.0, 550.0));
        ui.reveal(&mut manager, Setting::Control(Control::InstalledModel));
        assert!(ui.press(&manager, Named::Space, false).0.is_empty());
        assert!(ui.press(&manager, Named::End, false).0.is_empty());
        let (messages, _) = ui.press(&manager, Named::Enter, false);
        if editable {
            assert!(
                matches!(messages.as_slice(),[M::Local(Message::Model(model))] if model=="fixture-z")
            );
            let task = manager.update(messages.into_iter().next().unwrap());
            ui.apply(&manager, task);
            assert_eq!(manager.local.model.as_deref(), Some("fixture-z"));
            ui.tab(&manager, true);
            assert_eq!(
                ui.focused(&manager).1,
                Some(
                    manager
                        .revealed
                        .control_id(Setting::Control(Control::RefreshModels))
                )
            );
        } else {
            assert!(
                !messages
                    .iter()
                    .any(|message| matches!(message, M::Local(_)))
            );
        }
        assert_eq!(manager.local_state, before);
        assert!(!manager.local.busy() && !manager.dirty());
    }
}
