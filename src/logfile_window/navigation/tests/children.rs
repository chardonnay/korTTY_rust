use super::*;
use crate::logfile_window::{BadgeMessage, Document, Opened, Prompt, badges, range};
use std::sync::Arc;

fn viewer_fixture() -> (crate::snippets::tests::Profile, Window) {
    let (root, mut manager_window) = fixture(1);
    let path = manager(&manager_window).entries[0].path.clone();
    let bytes = (0..2400)
        .map(|i| {
            format!(
                "Log line {i:04}: {}\n",
                if i == 1800 { "NEEDLE" } else { "plain text" }
            )
        })
        .collect::<String>();
    std::fs::write(&path, bytes).unwrap();
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_times(
            std::fs::FileTimes::new()
                .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(3600)),
        )
        .unwrap();
    let report = catalog::scan(&root.0, || false).unwrap();
    let entry = report.entries[0].clone();
    let _ = manager_window.update(Message::Scanned(Ok(report)));
    let _ = manager_window.update(Message::Select(entry.path.clone()));
    let mut viewer = manager_window.viewer_for_selection().unwrap();
    let document = Arc::new(Document::open(&entry, || false).unwrap());
    let page = document.page(0, || false).unwrap();
    let _ = viewer.update(Message::Opened(Ok(Box::new(Opened {
        entry,
        document,
        page,
    }))));
    (root, viewer)
}

fn assert_inside(ui: &mut Ui, window: &Window) {
    for bounds in ui.probe(window).bounds {
        assert!(
            bounds.x >= -0.5
                && bounds.y >= -0.5
                && bounds.x + bounds.width <= ui.size.width + 0.5
                && bounds.y + bounds.height <= ui.size.height + 0.5,
            "control clipped at {:?}: {bounds:?}",
            ui.size
        );
    }
}

#[test]
fn viewer_cycle_find_actions_and_busy_state_preserve_document_without_starting_work() {
    for size in [Size::new(700.0, 440.0), Size::new(1100.0, 700.0)] {
        let (_root, mut window) = viewer_fixture();
        let mut ui = Ui::new(size);
        let probe = ui.probe(&window);
        let Mode::Viewer(viewer) = &window.mode else {
            panic!("viewer");
        };
        let (_, contents) = probe
            .scroll_contents
            .iter()
            .find(|(id, _)| *id == viewer.scroll)
            .expect("viewer content is scrollable");
        assert!(contents.width.is_finite() && contents.width >= 100.0);
        let controls = probe.controls;
        assert_inside(&mut ui, &window);
        for index in 0..controls.len() {
            ui.tab(&window, false);
            assert_eq!(
                ui.probe(&window).controls.iter().position(|(_, f)| *f),
                Some(index)
            );
        }
        ui.tab(&window, false);
        assert_eq!(
            ui.focused(&window),
            Some(window.navigation.viewer_find.clone())
        );
        ui.tab(&window, true);
        assert_eq!(
            ui.focused(&window),
            Some(window.navigation.action_id("Close"))
        );
        let find = window
            .keyboard(&Key::Character("f".into()), primary())
            .unwrap();
        ui.apply(&window, find);
        assert_eq!(
            ui.focused(&window),
            Some(window.navigation.viewer_find.clone())
        );
        let _ = window.update(Message::FindText("NEEDLE".into()));
        assert!(matches!(
            ui.press(&window, Named::Enter, Modifiers::empty(), false)
                .as_slice(),
            [Message::Find(false)]
        ));
        ui.focus(&window, window.navigation.action_id("Next Match"));
        assert!(matches!(
            ui.press(&window, Named::Space, Modifiers::empty(), false)
                .as_slice(),
            [Message::Find(false)]
        ));
        assert!(
            ui.press(&window, Named::Enter, Modifiers::empty(), true)
                .is_empty()
        );
        ui.focus(&window, window.navigation.action_id("Highlight links"));
        assert!(matches!(
            ui.press(&window, Named::Space, Modifiers::empty(), false)
                .as_slice(),
            [Message::HighlightLinks(false)]
        ));
        ui.focus(&window, window.navigation.viewer_style.clone());
        ui.send_key(&mut window, Named::Space, Modifiers::empty());
        ui.send_key(&mut window, Named::ArrowDown, Modifiers::empty());
        ui.send_key(&mut window, Named::Escape, Modifiers::empty());
        assert_eq!(
            ui.focused(&window),
            Some(window.navigation.viewer_style.clone())
        );
        let Mode::Viewer(viewer) = &window.mode else {
            panic!("viewer")
        };
        assert_eq!(viewer.page.as_ref().unwrap().first, 0);
        assert!(viewer.hit.is_none());
        assert!(window.prompt.is_none() && !window.busy());
        window.pending = Some(Arc::new(std::sync::atomic::AtomicBool::new(false)));
        assert_eq!(
            ui.probe(&window).controls.len(),
            2,
            "only Close and Cancel are focusable during work"
        );
    }
}

#[test]
fn export_cycle_keyboard_selectors_range_and_cancel_do_not_publish_or_change_the_source() {
    for size in [Size::new(760.0, 420.0), Size::new(1100.0, 700.0)] {
        let (root, mut window) = viewer_fixture();
        let original = std::fs::read_dir(root.0.join("terminal-logs"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let bytes = std::fs::read(&original).unwrap();
        let _ = window.update(Message::Export);
        let mut ui = Ui::new(size);
        let controls = ui.probe(&window).controls;
        assert_eq!(
            controls.len(),
            6,
            "path, two selectors, range switch, Cancel and Export"
        );
        assert_inside(&mut ui, &window);
        for index in 0..controls.len() {
            ui.tab(&window, false);
            assert_eq!(
                ui.probe(&window).controls.iter().position(|(_, f)| *f),
                Some(index)
            );
        }
        ui.tab(&window, false);
        assert_eq!(
            ui.focused(&window),
            Some(window.navigation.prompt_input.clone())
        );
        ui.tab(&window, true);
        assert_eq!(
            ui.focused(&window),
            Some(window.navigation.action_id("Export Logfile"))
        );
        assert!(matches!(
            ui.press(&window, Named::Enter, Modifiers::empty(), false)
                .as_slice(),
            [Message::Confirm]
        ));
        assert!(
            ui.press(&window, Named::Enter, Modifiers::empty(), true)
                .is_empty()
        );
        ui.focus(&window, window.navigation.export_format.clone());
        ui.send_key(&mut window, Named::Space, Modifiers::empty());
        ui.send_key(&mut window, Named::ArrowDown, Modifiers::empty());
        ui.send_key(&mut window, Named::Enter, Modifiers::empty());
        let Some(Prompt::Export(draft)) = &window.prompt else {
            panic!("export")
        };
        assert_eq!(
            draft.format,
            crate::logfile_window::ExportFormat::Convert(catalog::Format::Text)
        );
        let _ = window.update(Message::ExportDateField(
            range::Field::ToDate,
            "2026-11-30".into(),
        ));
        ui.focus(
            &window,
            window.navigation.action_id("Limit to a time range"),
        );
        ui.send_key(&mut window, Named::Space, Modifiers::empty());
        assert_eq!(ui.probe(&window).controls.len(), 10);
        let _ = window.update(Message::ExportDateField(
            range::Field::FromDate,
            "invalid".into(),
        ));
        assert!(
            !ui.probe(&window)
                .controls
                .iter()
                .any(|(id, _)| id.as_ref() == Some(&window.navigation.action_id("Export Logfile")))
        );
        assert_inside(&mut ui, &window);
        ui.focus(&window, window.navigation.action_id("Cancel"));
        let message = ui
            .press(&window, Named::Space, Modifiers::empty(), false)
            .into_iter()
            .next()
            .unwrap();
        let task = window.update(message);
        ui.apply(&window, task);
        assert!(window.prompt.is_none() && !window.busy());
        assert_eq!(
            ui.focused(&window),
            Some(window.navigation.action_id("Export…"))
        );
        assert_eq!(std::fs::read(original).unwrap(), bytes);
        assert_eq!(
            std::fs::read_dir(root.0.join("terminal-logs"))
                .unwrap()
                .count(),
            1
        );
    }
}

fn badge_window() -> (crate::snippets::tests::Profile, Window) {
    let (root, mut window) = fixture(1);
    let library: Vec<_> = (0..32)
        .map(|i| badges::Badge {
            id: format!("fixture-{i}"),
            name: format!("Existing badge {i:02}"),
            icon: "security".into(),
            color: "#4488cc".into(),
            style: badges::Style::Soft,
        })
        .collect();
    std::fs::write(
        root.0.join("terminal-log-badges.json"),
        serde_json::to_vec(&library).unwrap(),
    )
    .unwrap();
    let entry = manager(&window).entries[0].clone();
    window.open_badge_editor_for_test(&root.0, &entry).unwrap();
    (root, window)
}
fn badge(window: &Window) -> &crate::logfile_window::badge_editor::Editor {
    let Some(Prompt::Badges(editor)) = &window.prompt else {
        panic!("badge editor")
    };
    editor
}

fn focused_badge_is_visible(ui: &mut Ui, window: &Window) {
    struct Visible {
        offset: iced::Vector,
        clip: Rectangle,
        next: Option<(Rectangle, iced::Vector)>,
        seen: usize,
    }
    impl Operation for Visible {
        fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
            let old = (self.offset, self.clip);
            if let Some((bounds, offset)) = self.next.take() {
                let actual = Rectangle {
                    x: bounds.x - self.offset.x,
                    y: bounds.y - self.offset.y,
                    ..bounds
                };
                self.clip = self.clip.intersection(&actual).unwrap_or_default();
                self.offset += offset;
            }
            visit(self);
            (self.offset, self.clip) = old;
        }
        fn scrollable(
            &mut self,
            _: Option<&Id>,
            bounds: Rectangle,
            _: Rectangle,
            offset: iced::Vector,
            _: &mut dyn operation::Scrollable,
        ) {
            self.next = Some((bounds, offset));
        }
        fn focusable(
            &mut self,
            _: Option<&Id>,
            bounds: Rectangle,
            state: &mut dyn operation::Focusable,
        ) {
            if state.is_focused() {
                let actual = Rectangle {
                    x: bounds.x - self.offset.x,
                    y: bounds.y - self.offset.y,
                    ..bounds
                };
                assert!(
                    actual.x >= self.clip.x - 0.5
                        && actual.y >= self.clip.y - 0.5
                        && actual.x + actual.width <= self.clip.x + self.clip.width + 0.5
                        && actual.y + actual.height <= self.clip.y + self.clip.height + 0.5,
                    "focused badge control clipped: {actual:?}, {:?}",
                    self.clip
                );
                self.seen += 1;
            }
        }
    }
    let mut probe = Visible {
        offset: iced::Vector::ZERO,
        clip: Rectangle::with_size(ui.size),
        next: None,
        seen: 0,
    };
    ui.operate(window, &mut probe);
    assert_eq!(probe.seen, 1);
}

#[test]
fn badge_cycle_reveals_every_control_at_both_sizes_without_changing_or_writing_the_draft() {
    for size in [Size::new(760.0, 420.0), Size::new(1400.0, 620.0)] {
        let (root, window) = badge_window();
        let mut ui = Ui::new(size);
        let before = std::fs::read(root.0.join("terminal-log-badges.json")).unwrap();
        let controls = ui.probe(&window).controls;
        assert!(controls.len() > 65);
        for index in 0..controls.len() {
            ui.tab(&window, false);
            assert_eq!(
                ui.probe(&window).controls.iter().position(|(_, f)| *f),
                Some(index)
            );
            focused_badge_is_visible(&mut ui, &window);
        }
        ui.tab(&window, false);
        assert_eq!(ui.focused(&window), controls[0].0);
        focused_badge_is_visible(&mut ui, &window);
        ui.tab(&window, true);
        assert_eq!(
            ui.focused(&window),
            Some(badge(&window).controls.id("Apply"))
        );
        assert!(!window.badge_dirty() && !window.busy());
        assert_eq!(
            std::fs::read(root.0.join("terminal-log-badges.json")).unwrap(),
            before
        );
    }
}

#[test]
fn badge_keyboard_edits_stay_in_the_draft_and_close_review_requires_its_own_focused_choice() {
    let (root, mut window) = badge_window();
    let mut ui = Ui::new(Size::new(760.0, 420.0));
    let before = std::fs::read(root.0.join("terminal-log-badges.json")).unwrap();
    let ids = badge(&window).controls.components.clone();
    ui.focus(&window, ids[0].clone());
    ui.send_key(&mut window, Named::End, Modifiers::empty());
    ui.focus(&window, ids[1].clone());
    ui.send_key(&mut window, Named::Home, Modifiers::empty());
    ui.focus(&window, ids[2].clone());
    ui.send_key(&mut window, Named::ArrowRight, Modifiers::empty());
    let _ = window.update(Message::Badge(BadgeMessage::Name("Keyboard draft".into())));
    ui.focus(&window, badge(&window).controls.id("symbol:clock"));
    ui.send_key(&mut window, Named::Space, Modifiers::empty());
    ui.focus(&window, badge(&window).controls.id("Create and pin"));
    assert!(
        ui.press(&window, Named::Space, Modifiers::empty(), true)
            .is_empty()
    );
    ui.send_key(&mut window, Named::Space, Modifiers::empty());
    let selected = badge(&window).choice().2;
    let created = selected
        .iter()
        .find(|b| b.name == "Keyboard draft")
        .unwrap();
    assert_eq!(created.color, "#FF00CD");
    assert_eq!(created.icon, "clock");
    assert!(window.badge_dirty());
    window.prompt_badge_close(77);
    assert_eq!(ui.probe(&window).controls.len(), 2);
    ui.tab(&window, false);
    assert_eq!(
        ui.focused(&window),
        Some(window.navigation.action_id("Keep Editing"))
    );
    assert!(matches!(
        ui.press(&window, Named::Space, Modifiers::empty(), false)
            .as_slice(),
        [Message::BadgeClose(77, false)]
    ));
    ui.tab(&window, true);
    assert_eq!(
        ui.focused(&window),
        Some(window.navigation.action_id("Discard and Close"))
    );
    assert!(matches!(
        ui.press(&window, Named::Enter, Modifiers::empty(), false)
            .as_slice(),
        [Message::BadgeClose(77, true)]
    ));
    window.cancel_badge_close();
    assert!(window.badge_dirty());
    assert_eq!(badge(&window).choice().2, selected);
    assert_eq!(
        std::fs::read(root.0.join("terminal-log-badges.json")).unwrap(),
        before
    );
}

#[test]
fn find_shortcut_precedes_focused_inputs_without_editing_text_or_crossing_prompts() {
    let (_root, mut window) = viewer_fixture();
    let mut ui = Ui::new(Size::new(700.0, 440.0));
    let _ = window.update(Message::GoLine("17".into()));
    let _ = window.update(Message::FindText("NEEDLE".into()));
    for id in [
        window.navigation.viewer_line.clone(),
        window.navigation.viewer_find.clone(),
    ] {
        ui.focus(&window, id);
        let messages = ui.press_text(
            &window,
            Key::Character("f".into()),
            primary(),
            false,
            Some("f"),
        );
        assert!(matches!(messages.as_slice(), [Message::FocusSearch]));
        let task = window.update(messages.into_iter().next().unwrap());
        ui.apply(&window, task);
        assert_eq!(
            ui.focused(&window),
            Some(window.navigation.viewer_find.clone())
        );
        let Mode::Viewer(viewer) = &window.mode else {
            panic!()
        };
        assert_eq!(viewer.go_line, "17");
        assert_eq!(viewer.query, "NEEDLE");
    }
    let _ = window.update(Message::Export);
    ui.tab(&window, false);
    let Prompt::Export(draft) = window.prompt.as_ref().unwrap() else {
        panic!()
    };
    let path = draft.path.clone();
    let messages = ui.press_text(
        &window,
        Key::Character("f".into()),
        primary(),
        false,
        Some("f"),
    );
    assert!(matches!(messages.as_slice(), [Message::FocusSearch]));
    let task = window.update(messages.into_iter().next().unwrap());
    ui.apply(&window, task);
    let Prompt::Export(draft) = window.prompt.as_ref().unwrap() else {
        panic!()
    };
    assert_eq!(draft.path, path);
    assert_eq!(
        ui.focused(&window),
        Some(window.navigation.prompt_input.clone())
    );
    let (_root, mut window) = fixture(1);
    let mut ui = Ui::new(Size::new(760.0, 420.0));
    let _ = window.update(Message::DateField(
        range::Field::FromDate,
        "2026-11-29".into(),
    ));
    ui.tab(&window, false);
    while ui.focused(&window) != Some(window.navigation.filter.clone()) {
        ui.tab(&window, false);
    }
    ui.tab(&window, false);
    let messages = ui.press_text(
        &window,
        Key::Character("f".into()),
        primary(),
        false,
        Some("f"),
    );
    assert!(matches!(messages.as_slice(), [Message::FocusSearch]));
    let task = window.update(messages.into_iter().next().unwrap());
    ui.apply(&window, task);
    assert_eq!(ui.focused(&window), Some(window.navigation.filter.clone()));
    assert_eq!(
        manager(&window).range.text(range::Field::FromDate),
        "2026-11-29"
    );
}
