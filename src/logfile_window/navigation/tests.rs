use super::*;
use crate::logfile_window::{catalog, style};
use crate::terminal_theme::Rgb;
use iced::advanced::{clipboard, widget::Operation, widget::operation};
use iced::futures::{StreamExt as _, executor::block_on};
use iced::keyboard::{Event, Location};
use iced::{Font, Rectangle, Renderer, Size};
use iced_runtime::{Action, UserInterface, task, user_interface::Cache};

struct Ui {
    renderer: Renderer,
    cache: Cache,
    size: Size,
}

#[derive(Default)]
struct Probe {
    controls: Vec<(Option<Id>, bool)>,
    bounds: Vec<Rectangle>,
    scroll_contents: Vec<(Id, Rectangle)>,
}

impl Operation for Probe {
    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
        visit(self);
    }
    fn focusable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        self.controls.push((id.cloned(), state.is_focused()));
        self.bounds.push(bounds);
    }
    fn scrollable(
        &mut self,
        id: Option<&Id>,
        _: Rectangle,
        content: Rectangle,
        _: iced::Vector,
        _: &mut dyn operation::Scrollable,
    ) {
        if let Some(id) = id {
            self.scroll_contents.push((id.clone(), content));
        }
    }
}

fn view(window: &Window) -> Element<'_, Message> {
    static PREFERENCES: std::sync::LazyLock<style::Preferences> =
        std::sync::LazyLock::new(style::Preferences::default);
    static OPTIONS: std::sync::LazyLock<Vec<(String, String)>> = std::sync::LazyLock::new(|| {
        vec![
            (style::DEFAULT_SET.into(), "Errors and warnings".into()),
            ("other".into(), "Other rules".into()),
        ]
    });
    window.view(
        Rgb::from_bytes([230, 230, 230]),
        style::Context {
            preferences: &PREFERENCES,
            options: &OPTIONS,
            rules: None,
            palette: Default::default(),
        },
    )
}

impl Ui {
    fn new(size: Size) -> Self {
        Self {
            renderer: Renderer::new(Font::DEFAULT, 16.0.into()),
            cache: Cache::default(),
            size,
        }
    }
    fn operate(&mut self, window: &Window, operation: &mut dyn Operation) {
        let mut interface = UserInterface::build(
            view(window),
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        interface.operate(&self.renderer, operation);
        self.cache = interface.into_cache();
    }
    fn apply(&mut self, window: &Window, task: Task<Message>) {
        let Some(mut stream) = task::into_stream(task) else {
            return;
        };
        while let Some(effect) = block_on(stream.next()) {
            let Action::Widget(mut operation) = effect else {
                panic!("navigation unexpectedly started work");
            };
            loop {
                self.operate(window, operation.as_mut());
                let operation::Outcome::Chain(next) = operation.finish() else {
                    break;
                };
                operation = next;
            }
        }
    }
    fn probe(&mut self, window: &Window) -> Probe {
        let mut result = Probe::default();
        self.operate(window, &mut result);
        result
    }
    fn focused(&mut self, window: &Window) -> Option<Id> {
        let controls = self.probe(window).controls;
        assert_eq!(controls.iter().filter(|(_, focused)| *focused).count(), 1);
        controls
            .into_iter()
            .find(|(_, focused)| *focused)
            .unwrap()
            .0
    }
    fn tab(&mut self, window: &Window, backwards: bool) {
        self.apply(
            window,
            window
                .keyboard(
                    &Key::Named(Named::Tab),
                    if backwards {
                        Modifiers::SHIFT
                    } else {
                        Modifiers::empty()
                    },
                )
                .unwrap(),
        );
    }
    fn focus(&mut self, window: &Window, id: Id) {
        let limit = self.probe(window).controls.len() + 1;
        for _ in 0..limit {
            if self
                .probe(window)
                .controls
                .iter()
                .any(|(candidate, focused)| candidate.as_ref() == Some(&id) && *focused)
            {
                return;
            }
            self.tab(window, false);
        }
        panic!("unreachable control {id:?}");
    }
    fn press(
        &mut self,
        window: &Window,
        key: Named,
        modifiers: Modifiers,
        repeat: bool,
    ) -> Vec<Message> {
        self.press_key(window, Key::Named(key), modifiers, repeat)
    }
    fn press_key(
        &mut self,
        window: &Window,
        key: Key,
        modifiers: Modifiers,
        repeat: bool,
    ) -> Vec<Message> {
        self.press_text(window, key, modifiers, repeat, None)
    }
    fn press_text(
        &mut self,
        window: &Window,
        key: Key,
        modifiers: Modifiers,
        repeat: bool,
        text: Option<&str>,
    ) -> Vec<Message> {
        let mut interface = UserInterface::build(
            view(window),
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let mut messages = Vec::new();
        interface.update(
            &[iced::Event::Keyboard(Event::KeyPressed {
                key: key.clone(),
                modified_key: key,
                physical_key: iced::keyboard::key::Physical::Unidentified(
                    iced::keyboard::key::NativeCode::Unidentified,
                ),
                location: Location::Standard,
                modifiers,
                text: text.map(Into::into),
                repeat,
            })],
            iced::mouse::Cursor::Unavailable,
            &mut self.renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        self.cache = interface.into_cache();
        messages
    }
    fn send_key(&mut self, window: &mut Window, key: Named, modifiers: Modifiers) {
        for message in self.press(window, key, modifiers, false) {
            let task = window.update(message);
            self.apply(window, task);
        }
    }
}

fn table_geometry(ui: &mut Ui, window: &Window) -> (Rectangle, Rectangle, iced::Vector) {
    struct Geometry {
        list: Id,
        lead: Id,
        row: Option<Rectangle>,
        viewport: Option<(Rectangle, iced::Vector)>,
    }
    impl Operation for Geometry {
        fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
            visit(self);
        }
        fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
            if id == Some(&self.lead) {
                self.row = Some(bounds);
            }
        }
        fn scrollable(
            &mut self,
            id: Option<&Id>,
            bounds: Rectangle,
            _: Rectangle,
            offset: iced::Vector,
            _: &mut dyn operation::Scrollable,
        ) {
            if id == Some(&self.list) {
                self.viewport = Some((bounds, offset));
            }
        }
    }
    let mut probe = Geometry {
        list: window.navigation.table.clone(),
        lead: window.navigation.lead.clone(),
        row: None,
        viewport: None,
    };
    ui.operate(window, &mut probe);
    let (viewport, offset) = probe.viewport.unwrap();
    (probe.row.unwrap(), viewport, offset)
}

fn fixture(count: usize) -> (crate::snippets::tests::Profile, Window) {
    let root = crate::snippets::tests::Profile::new();
    let folder = root.0.join("terminal-logs");
    std::fs::create_dir_all(&folder).unwrap();
    for i in 0..count {
        let path = folder.join(format!("2026-11-29-02-00-00-keyboard_{i}.log"));
        std::fs::write(&path, "Keyboard navigation preserves logfile bytes.\n").unwrap();
        std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_times(
                std::fs::FileTimes::new().set_modified(
                    std::time::SystemTime::now() - std::time::Duration::from_secs(3600),
                ),
            )
            .unwrap();
    }
    let mut window = Window::manager();
    let _ = window.update(Message::Scanned(Ok(
        catalog::scan(&root.0, || false).unwrap()
    )));
    (root, window)
}

fn manager(window: &Window) -> &Manager {
    let Mode::Manager(manager) = &window.mode else {
        panic!("manager")
    };
    manager
}

fn primary() -> Modifiers {
    if cfg!(target_os = "macos") {
        Modifiers::LOGO
    } else {
        Modifiers::CTRL
    }
}

#[test]
fn manager_tab_cycles_enabled_actions_filters_and_table_without_running_work() {
    for size in [Size::new(760.0, 420.0), Size::new(1400.0, 620.0)] {
        for count in [0, 3] {
            let (root, window) = fixture(count);
            let mut ui = Ui::new(size);
            let controls = ui.probe(&window).controls;
            for id in [
                window.navigation.action_id("Refresh"),
                window.navigation.action_id("Add Folder…"),
                window.navigation.filter.clone(),
                window.navigation.action_id("Close"),
            ] {
                assert!(
                    controls
                        .iter()
                        .any(|(candidate, _)| candidate.as_ref() == Some(&id))
                );
            }
            assert!(
                !controls
                    .iter()
                    .any(|(id, _)| id.as_ref() == Some(&window.navigation.action_id("View")))
            );
            for index in 0..controls.len() {
                ui.tab(&window, false);
                let state = ui.probe(&window);
                assert_eq!(
                    state.controls.iter().position(|(_, focused)| *focused),
                    Some(index)
                );
            }
            ui.tab(&window, false);
            assert_eq!(ui.focused(&window), controls[0].0);
            ui.tab(&window, true);
            assert_eq!(ui.focused(&window), controls.last().unwrap().0);
            assert!(!window.busy() && window.prompt.is_none());
            assert!(manager(&window).selected.is_empty());
            assert!(!root.0.join("terminal-log-folders.json").exists());
        }
    }
}

#[test]
fn manager_keyboard_selection_keeps_disjoint_rows_and_rejects_stale_or_busy_input() {
    let (_root, mut window) = fixture(80);
    let mut ui = Ui::new(Size::new(760.0, 420.0));
    let rows: Vec<_> = manager(&window)
        .page_entries()
        .map(|entry| entry.path.clone())
        .collect();
    let list = Id::from(format!(
        "logfile-manager-list-{:?}",
        window.navigation.scope
    ));
    ui.focus(&window, list);
    ui.operate(
        &window,
        &mut operation::scrollable::snap_to(
            window.navigation.table.clone(),
            operation::scrollable::RelativeOffset { x: 0.65, y: 0.0 }.into(),
        ),
    );
    ui.send_key(&mut window, Named::End, Modifiers::empty());
    let (row, viewport, offset) = table_geometry(&mut ui, &window);
    assert!(offset.x > 0.0 && offset.y > 0.0);
    assert!(row.y - offset.y >= viewport.y - 0.5);
    assert!(row.y + row.height - offset.y <= viewport.y + viewport.height - 11.5);
    let horizontal = offset.x;
    assert_eq!(
        manager(&window).selected,
        [rows.last().unwrap().clone()].into()
    );
    ui.send_key(&mut window, Named::Home, Modifiers::SHIFT);
    assert_eq!(manager(&window).selected.len(), 80);
    let (row, viewport, offset) = table_geometry(&mut ui, &window);
    assert!((offset.x - horizontal).abs() <= 0.5);
    assert!(row.y - offset.y >= viewport.y - 0.5);
    assert!(row.y + row.height - offset.y <= viewport.y + viewport.height - 11.5);
    assert!(
        ui.press(&window, Named::Enter, Modifiers::empty(), false)
            .is_empty()
    );
    ui.send_key(&mut window, Named::End, primary());
    ui.send_key(&mut window, Named::Space, Modifiers::empty());
    ui.send_key(&mut window, Named::Home, primary());
    ui.send_key(&mut window, Named::Space, Modifiers::empty());
    assert_eq!(manager(&window).selected.len(), 78);
    assert!(!manager(&window).selected.contains(&rows[0]));
    assert!(!manager(&window).selected.contains(rows.last().unwrap()));
    assert!(
        ui.press(&window, Named::Space, Modifiers::empty(), true)
            .is_empty()
    );
    ui.send_key(&mut window, Named::ArrowDown, Modifiers::empty());
    assert_eq!(manager(&window).selected, [rows[1].clone()].into());
    assert!(matches!(
        ui.press(&window, Named::Enter, Modifiers::empty(), false)
            .as_slice(),
        [Message::View]
    ));
    let all = ui.press_key(&window, Key::Character("a".into()), primary(), false);
    assert!(matches!(all.as_slice(), [Message::SelectAll]));
    for message in all {
        let task = window.update(message);
        ui.apply(&window, task);
    }
    assert_eq!(manager(&window).selected.len(), 80);
    assert!(
        ui.press_key(&window, Key::Character("a".into()), primary(), true)
            .is_empty()
    );
    let find = window
        .keyboard(&Key::Character("f".into()), primary())
        .unwrap();
    ui.apply(&window, find);
    assert_eq!(ui.focused(&window), Some(window.navigation.filter.clone()));
    let _ = window.update(Message::Filter("no-matching-file".into()));
    let task = window.update(Message::NavigateSelection(
        rows[0].clone(),
        Modifiers::empty(),
        false,
    ));
    ui.apply(&window, task);
    assert!(manager(&window).selected.is_empty());
    window.pending = Some(std::sync::Arc::new(std::sync::atomic::AtomicBool::new(
        false,
    )));
    let _ = window.update(Message::SelectAll);
    assert!(manager(&window).selected.is_empty());
    let controls = ui.probe(&window).controls;
    assert_eq!(
        controls.len(),
        2,
        "only Close and Cancel remain enabled while busy"
    );
    assert!(
        controls
            .iter()
            .any(|(id, _)| id.as_ref() == Some(&window.navigation.action_id("Cancel")))
    );
}

#[test]
fn folder_prompt_has_its_own_cycle_and_cancel_restores_the_trigger_without_persistence() {
    let (root, mut window) = fixture(1);
    let mut ui = Ui::new(Size::new(760.0, 420.0));
    ui.focus(&window, window.navigation.action_id("Add Folder…"));
    assert!(
        ui.press(&window, Named::Space, Modifiers::empty(), true)
            .is_empty()
    );
    let messages = ui.press(&window, Named::Space, Modifiers::empty(), false);
    assert!(matches!(messages.as_slice(), [Message::AddFolder]));
    let _ = window.update(messages.into_iter().next().unwrap());
    for bounds in ui.probe(&window).bounds {
        assert!(
            bounds.y >= 0.0 && bounds.y + bounds.height <= ui.size.height,
            "prompt control outside the minimum viewport: {bounds:?}"
        );
    }
    ui.tab(&window, false);
    assert_eq!(
        ui.focused(&window),
        Some(window.navigation.prompt_input.clone())
    );
    ui.tab(&window, false);
    assert_eq!(
        ui.focused(&window),
        Some(window.navigation.action_id("Cancel"))
    );
    ui.tab(&window, false);
    assert_eq!(
        ui.focused(&window),
        Some(window.navigation.prompt_input.clone())
    );
    let _ = window.update(Message::PromptPath(root.0.display().to_string()));
    ui.tab(&window, true);
    assert_eq!(
        ui.focused(&window),
        Some(window.navigation.action_id("Add Folder"))
    );
    assert!(matches!(
        ui.press(&window, Named::Enter, Modifiers::empty(), false)
            .as_slice(),
        [Message::Confirm]
    ));
    ui.focus(&window, window.navigation.action_id("Cancel"));
    let messages = ui.press(&window, Named::Space, Modifiers::empty(), false);
    assert!(matches!(messages.as_slice(), [Message::Dismiss]));
    let task = window.update(messages.into_iter().next().unwrap());
    ui.apply(&window, task);
    assert_eq!(
        ui.focused(&window),
        Some(window.navigation.action_id("Add Folder…"))
    );
    assert!(window.prompt.is_none() && !window.busy());
    assert!(!root.0.join("terminal-log-folders.json").exists());
}

#[path = "tests/children.rs"]
mod children;
