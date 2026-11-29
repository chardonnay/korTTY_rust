use super::*;
use crate::ai_manager::search::LocalPreference;
use crate::ai_manager::{Dialog as Manager, Message as M, Page as ManagerPage};
use iced::advanced::{
    clipboard,
    widget::{Operation, operation},
};
use iced::futures::{StreamExt, executor::block_on};
use iced::keyboard::{Event, Key, Location, Modifiers, key, key::Named};
use iced::{Font, Renderer, Size};
use iced_runtime::{Action, UserInterface, user_interface::Cache as UiCache};

const SOURCE: Setting = Setting::LocalPreference(LocalPreference::EmbeddingSource);

fn manager(root: &Path, editable: bool, selected: Option<&str>) -> Manager {
    let mut configuration = Configuration::default();
    configuration.local.managed_embedding = selected.map(str::to_owned);
    Manager::new(
        Arc::new(configuration),
        root.into(),
        Vec::new(),
        editable,
        None,
    )
}

struct Ui {
    renderer: Renderer,
    cache: UiCache,
}

impl Ui {
    fn new() -> Self {
        Self {
            renderer: Renderer::new(Font::DEFAULT, 16.0.into()),
            cache: UiCache::default(),
        }
    }

    fn operate(&mut self, manager: &Manager, mut operation: Box<dyn Operation>) {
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

    fn collect(&mut self, manager: &Manager, task: Task<M>) -> Vec<M> {
        let Some(mut stream) = iced_runtime::task::into_stream(task) else {
            return Vec::new();
        };
        let mut messages = Vec::new();
        while let Some(action) = block_on(stream.next()) {
            match action {
                Action::Widget(operation) => self.operate(manager, operation),
                Action::Output(message) => messages.push(message),
                _ => panic!("unexpected inventory effect"),
            }
        }
        messages
    }

    fn run(&mut self, manager: &mut Manager, task: Task<M>) -> Vec<M> {
        let mut queue = std::collections::VecDeque::from([task]);
        let mut observed = Vec::new();
        while let Some(task) = queue.pop_front() {
            for message in self.collect(manager, task) {
                assert!(observed.len() < 32, "unexpected repeated inventory task");
                observed.push(message.clone());
                queue.push_back(manager.update(message));
            }
        }
        observed
    }

    fn begin_once(&mut self, manager: &mut Manager) -> Vec<M> {
        let task = manager.update(M::Search(SOURCE.title().into()));
        self.run(manager, task);
        self.operate(
            manager,
            Box::new(operation::focusable::focus(manager.search_id.clone())),
        );
        let task = manager.update(M::SearchChoose);
        assert_eq!(manager.revealed.setting, Some(SOURCE));
        self.collect(manager, task)
    }

    fn begin(&mut self, manager: &mut Manager) -> Vec<M> {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            let messages = self.begin_once(manager);
            if messages.len() != 1 {
                return messages;
            }
            assert!(matches!(
                messages.as_slice(),
                [M::Local(Message::PolicyEmbeddingsLoaded(_))]
            ));
            assert_eq!(
                manager.local.status.as_deref(),
                Some("A managed local model operation is already running")
            );
            for message in messages {
                deliver(self, manager, message);
            }
            assert!(!manager.local.embedding_inventory_ready());
            assert!(!self.focused(manager, manager.revealed.control_id(SOURCE)));
            assert!(
                Instant::now() < deadline,
                "the shared runtime worker did not finish"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn focused(&mut self, manager: &Manager, id: iced::widget::Id) -> bool {
        struct Probe {
            id: iced::widget::Id,
            focused: bool,
        }
        impl Operation for Probe {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                operate(self);
            }
            fn focusable(
                &mut self,
                id: Option<&iced::widget::Id>,
                _: iced::Rectangle,
                state: &mut dyn operation::Focusable,
            ) {
                if id == Some(&self.id) {
                    self.focused = state.is_focused();
                }
            }
        }
        let mut probe = Probe { id, focused: false };
        let mut ui = UserInterface::build(
            manager.view(Vec::new(), Vec::new()),
            Size::new(800.0, 550.0),
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        ui.operate(&self.renderer, &mut probe);
        self.cache = ui.into_cache();
        probe.focused
    }

    fn press(&mut self, manager: &Manager, keys: &[Named]) -> Vec<M> {
        let mut ui = UserInterface::build(
            manager.view(Vec::new(), Vec::new()),
            Size::new(800.0, 550.0),
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let mut messages = Vec::new();
        for named in keys {
            let key = Key::Named(*named);
            let (_, statuses) = ui.update(
                &[iced::Event::Keyboard(Event::KeyPressed {
                    modified_key: key.clone(),
                    key,
                    physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
                    location: Location::Standard,
                    modifiers: Modifiers::empty(),
                    text: None,
                    repeat: false,
                })],
                iced::mouse::Cursor::Unavailable,
                &mut self.renderer,
                &mut clipboard::Null,
                &mut messages,
            );
            assert_eq!(statuses, [iced::event::Status::Captured]);
        }
        self.cache = ui.into_cache();
        messages
    }
}

fn completions(messages: Vec<M>) -> (M, M) {
    assert_eq!(messages.len(), 2);
    let mut managed = None;
    let mut policy = None;
    for message in messages {
        match message {
            M::Local(Message::Finished(..)) => managed = Some(message),
            M::Local(Message::PolicyEmbeddingsLoaded(..)) => policy = Some(message),
            _ => panic!("unexpected initial inventory completion"),
        }
    }
    (managed.unwrap(), policy.unwrap())
}

fn deliver(ui: &mut Ui, manager: &mut Manager, message: M) -> Vec<M> {
    let task = manager.update(message);
    ui.run(manager, task)
}

#[test]
fn source_search_waits_for_both_real_inventory_completions_in_either_order() {
    for managed_first in [false, true] {
        let root = crate::snippets::tests::Profile::new();
        let mut manager = manager(&root.0, true, None);
        let before = manager.local_state.clone();
        let mut ui = Ui::new();
        let (managed, policy) = completions(ui.begin(&mut manager));
        assert!(manager.pending_local_search_focus.is_some());
        assert!(!ui.focused(&manager, manager.revealed.control_id(SOURCE)));
        let (first, second) = if managed_first {
            (managed, policy)
        } else {
            (policy, managed)
        };
        deliver(&mut ui, &mut manager, first);
        assert!(!manager.local.embedding_inventory_ready());
        assert!(!ui.focused(&manager, manager.revealed.control_id(SOURCE)));
        let observed = deliver(&mut ui, &mut manager, second);
        assert!(
            observed
                .iter()
                .any(|message| matches!(message, M::LocalSearchFocusReady(_, true)))
        );
        assert!(manager.pending_local_search_focus.is_none());
        assert!(ui.focused(&manager, manager.revealed.control_id(SOURCE)));
        assert_eq!(manager.local_state, before);
        let cancelled = ui.press(&manager, &[Named::Space, Named::End, Named::Escape]);
        assert!(cancelled.is_empty());
        let selected = ui.press(&manager, &[Named::Space, Named::Home, Named::Enter]);
        assert!(matches!(
            selected.as_slice(),
            [M::Local(Message::EmbeddingSource(
                EmbeddingScope::Default,
                None
            ))]
        ));
    }
}

#[test]
fn completion_does_not_take_focus_from_another_preference() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = manager(&root.0, true, None);
    let mut ui = Ui::new();
    let (managed, policy) = completions(ui.begin(&mut manager));
    deliver(&mut ui, &mut manager, managed);
    let backend = manager
        .revealed
        .control_id(Setting::LocalPreference(LocalPreference::RuntimeBackend));
    ui.operate(
        &manager,
        Box::new(operation::focusable::focus(backend.clone())),
    );
    assert!(ui.focused(&manager, backend.clone()));
    let observed = deliver(&mut ui, &mut manager, policy);
    assert!(
        observed
            .iter()
            .any(|message| matches!(message, M::LocalSearchFocusReady(_, false)))
    );
    assert!(ui.focused(&manager, backend));
    assert!(!ui.focused(&manager, manager.revealed.control_id(SOURCE)));
}

#[test]
fn navigation_search_and_cancellation_invalidate_the_pending_reveal() {
    for action in [
        M::Page(ManagerPage::General),
        M::Search("runtime".into()),
        M::Find,
        M::Close,
        M::Local(Message::Cancel),
    ] {
        let root = crate::snippets::tests::Profile::new();
        let mut manager = manager(&root.0, true, None);
        let before = manager.local_state.clone();
        let mut ui = Ui::new();
        let (managed, policy) = completions(ui.begin(&mut manager));
        let task = if matches!(action, M::Close) {
            manager.prompt_close(Some(7));
            Task::none()
        } else {
            manager.update(action)
        };
        ui.run(&mut manager, task);
        assert!(manager.pending_local_search_focus.is_none());
        for completion in [managed, policy] {
            assert!(
                !deliver(&mut ui, &mut manager, completion)
                    .iter()
                    .any(|message| matches!(message, M::LocalSearchFocusReady(..)))
            );
        }
        assert_eq!(manager.local_state, before);
    }
}

#[test]
fn an_older_focus_reply_cannot_consume_a_renewed_search() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = manager(&root.0, true, None);
    let mut ui = Ui::new();
    let (managed, policy) = completions(ui.begin(&mut manager));
    let old_ticket = manager.pending_local_search_focus.clone().unwrap();
    deliver(&mut ui, &mut manager, managed);
    let query = manager.update(policy);
    let late = ui.collect(&manager, query);
    assert!(matches!(
        late.as_slice(),
        [M::LocalSearchFocusReady(_, true)]
    ));
    let (managed, policy) = completions(ui.begin(&mut manager));
    let current = manager.pending_local_search_focus.clone().unwrap();
    assert_ne!(current, old_ticket);
    for message in late {
        deliver(&mut ui, &mut manager, message);
    }
    assert_eq!(manager.pending_local_search_focus, Some(current));
    for message in [managed, policy] {
        deliver(&mut ui, &mut manager, message);
    }
    assert!(ui.focused(&manager, manager.revealed.control_id(SOURCE)));
}

#[test]
fn unavailable_saved_source_survives_loading_and_cancel_until_explicit_replacement() {
    let root = crate::snippets::tests::Profile::new();
    let saved = "0123456789abcdef0123456789abcdef";
    let mut manager = manager(&root.0, true, Some(saved));
    let before = manager.local_state.clone();
    let mut ui = Ui::new();
    for message in ui.begin(&mut manager) {
        deliver(&mut ui, &mut manager, message);
    }
    assert_eq!(manager.local_state, before);
    assert!(
        ui.press(&manager, &[Named::Space, Named::Home, Named::Escape])
            .is_empty()
    );
    assert_eq!(
        manager.local_state.managed_embedding.as_deref(),
        Some(saved)
    );
    let messages = ui.press(&manager, &[Named::Space, Named::Home, Named::Enter]);
    assert!(matches!(
        messages.as_slice(),
        [M::Local(Message::EmbeddingSource(
            EmbeddingScope::Default,
            None
        ))]
    ));
    for message in messages {
        deliver(&mut ui, &mut manager, message);
    }
    assert!(manager.local_state.managed_embedding.is_none());
    assert_eq!(
        manager.saved.local.managed_embedding.as_deref(),
        Some(saved)
    );
}

#[test]
fn policy_inventory_choices_support_keyboard_selection_and_reject_unknown_ids() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = manager(&root.0, true, None);
    let mut ui = Ui::new();
    let (managed, policy) = completions(ui.begin(&mut manager));
    assert!(matches!(
        policy,
        M::Local(Message::PolicyEmbeddingsLoaded(_))
    ));
    deliver(&mut ui, &mut manager, managed);
    deliver(
        &mut ui,
        &mut manager,
        M::Local(Message::PolicyEmbeddingsLoaded(PolicyEmbeddings {
            user_allowed: false,
            choices: vec![PolicyEmbedding {
                id: "policy-office-embedding".into(),
                name: "Office embeddings".into(),
                fingerprint: [1; 32],
            }],
            unavailable: false,
        })),
    );
    let messages = ui.press(&manager, &[Named::Space, Named::End, Named::Enter]);
    assert!(
        matches!(messages.as_slice(), [M::Local(Message::EmbeddingSource(EmbeddingScope::Default, Some(id)))] if id == "policy-office-embedding")
    );
    for message in messages {
        deliver(&mut ui, &mut manager, message);
    }
    assert_eq!(
        manager.local_state.managed_embedding.as_deref(),
        Some("policy-office-embedding")
    );
    deliver(
        &mut ui,
        &mut manager,
        M::Local(Message::EmbeddingSource(
            EmbeddingScope::Default,
            Some("unknown".into()),
        )),
    );
    assert_eq!(
        manager.local_state.managed_embedding.as_deref(),
        Some("policy-office-embedding")
    );
    assert!(manager.saved.local.managed_embedding.is_none());
}

#[test]
fn read_only_source_search_never_starts_an_inventory_or_emits_an_edit() {
    let root = crate::snippets::tests::Profile::new();
    let saved = "0123456789abcdef0123456789abcdef";
    let mut manager = manager(&root.0, false, Some(saved));
    let before = manager.local_state.clone();
    let mut ui = Ui::new();
    assert!(ui.begin(&mut manager).is_empty());
    assert!(!manager.local.embedding_inventory_loading());
    assert!(manager.pending_local_search_focus.is_none());
    assert!(!ui.focused(&manager, manager.revealed.control_id(SOURCE)));
    deliver(
        &mut ui,
        &mut manager,
        M::Local(Message::EmbeddingSource(EmbeddingScope::Default, None)),
    );
    assert_eq!(manager.local_state, before);
}

#[test]
fn shared_store_picker_keeps_its_scope_and_read_only_guard() {
    for editable in [false, true] {
        let root = crate::snippets::tests::Profile::new();
        let mut manager = manager(&root.0, editable, None);
        manager.page = ManagerPage::Knowledge;
        manager
            .local
            .open_knowledge_settings(&manager.local_state, true, false);
        let setting =
            Setting::Knowledge(crate::ai_manager::search::KnowledgeSetting::EmbeddingSource);
        manager.revealed.setting = Some(setting);
        let before = manager.local_state.clone();
        let mut ui = Ui::new();
        let task = manager.revealed.apply();
        ui.run(&mut manager, task);
        assert_eq!(
            ui.focused(&manager, manager.revealed.control_id(setting)),
            editable
        );
        if editable {
            assert!(
                ui.press(&manager, &[Named::Space, Named::Home, Named::Escape])
                    .is_empty()
            );
            let messages = ui.press(&manager, &[Named::Space, Named::Home, Named::Enter]);
            assert!(matches!(
                messages.as_slice(),
                [M::Local(Message::EmbeddingSource(
                    EmbeddingScope::Store,
                    None
                ))]
            ));
            for message in messages {
                deliver(&mut ui, &mut manager, message);
            }
        }
        manager.local.close_knowledge_settings();
        assert_eq!(manager.local_state, before);
    }
}

#[test]
fn occupied_runtime_worker_keeps_source_read_only_until_a_renewed_search_loads_it() {
    let deadline = Instant::now() + Duration::from_secs(30);
    let (held, release) = loop {
        let (release, receive) = std::sync::mpsc::channel();
        match runtime_package::work(move |_| receive.recv().map_err(|error| error.to_string())) {
            Ok(pending) => break (pending, release),
            Err(error) => {
                assert_eq!(error, "A managed local model operation is already running");
                assert!(
                    Instant::now() < deadline,
                    "the shared runtime worker did not finish"
                );
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    };
    let root = crate::snippets::tests::Profile::new();
    let mut manager = manager(&root.0, true, Some("0123456789abcdef0123456789abcdef"));
    let before = manager.local_state.clone();
    let mut ui = Ui::new();
    let messages = ui.begin_once(&mut manager);
    assert!(matches!(
        messages.as_slice(),
        [M::Local(Message::PolicyEmbeddingsLoaded(_))]
    ));
    for message in messages {
        deliver(&mut ui, &mut manager, message);
    }
    assert!(!manager.local.embedding_inventory_ready());
    ui.operate(
        &manager,
        Box::new(operation::focusable::focus(
            manager.revealed.control_id(SOURCE),
        )),
    );
    assert!(!ui.focused(&manager, manager.revealed.control_id(SOURCE)));
    assert_eq!(manager.local_state, before);
    release.send(()).unwrap();
    block_on(held.reply.recv()).unwrap().unwrap();
    let messages = ui.begin(&mut manager);
    for message in messages {
        deliver(&mut ui, &mut manager, message);
    }
    assert!(ui.focused(&manager, manager.revealed.control_id(SOURCE)));
    assert_eq!(manager.local_state, before);
}

#[test]
fn opening_runtime_section_loads_choices_after_an_inventory_free_role_search() {
    let root = crate::snippets::tests::Profile::new();
    let mut manager = manager(&root.0, true, None);
    let mut ui = Ui::new();
    let task = manager.update(M::Reveal(crate::ai_manager::search::Target::Setting(
        Setting::Role(Role::Text),
    )));
    ui.run(&mut manager, task);
    assert!(!manager.local.embedding_inventory_ready());
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let task = manager.update(M::LocalSection(LocalSection::Runtime));
        ui.run(&mut manager, task);
        if manager.local.embedding_inventory_ready() {
            break;
        }
        assert_eq!(
            manager.local.status.as_deref(),
            Some("A managed local model operation is already running")
        );
        assert!(
            Instant::now() < deadline,
            "the shared runtime worker did not finish"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let target = manager.revealed.control_id(SOURCE);
    ui.operate(
        &manager,
        Box::new(operation::focusable::focus(target.clone())),
    );
    assert!(ui.focused(&manager, target));
    assert!(matches!(
        ui.press(&manager, &[Named::Space, Named::Home, Named::Enter])
            .as_slice(),
        [M::Local(Message::EmbeddingSource(
            EmbeddingScope::Default,
            None
        ))]
    ));
}
