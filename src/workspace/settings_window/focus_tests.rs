use iced::advanced::clipboard;
use iced::keyboard::{self, Location, key};
use iced::{Event, Font, Renderer, event, mouse};
use iced_runtime::{UserInterface, user_interface::Cache};

use super::*;
use crate::settings_search::test_input;

const SIZE: Size = Size::new(800.0, 500.0);

fn tab(
    workspace: &mut Workspace,
    id: window::Id,
    renderer: &mut Renderer,
    cache: Cache,
    backwards: bool,
) -> Cache {
    let modifiers = if backwards {
        Modifiers::SHIFT
    } else {
        Modifiers::empty()
    };
    let (cache, messages, captured) = {
        let mut ui =
            UserInterface::build(workspace.settings_view(id).unwrap(), SIZE, cache, renderer);
        let mut messages = Vec::new();
        let (_, statuses) = ui.update(
            &[Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(Named::Tab),
                modified_key: Key::Named(Named::Tab),
                physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
                location: Location::Standard,
                modifiers,
                text: Some("\t".into()),
                repeat: false,
            })],
            mouse::Cursor::Unavailable,
            renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        let captured = statuses == [event::Status::Captured];
        if captured {
            assert!(matches!(
                messages.as_slice(),
                [Desktop::Settings(Message::AgentDesignCatalog(
                    _,
                    agent_design_settings::Edit::FocusPreview(_)
                ))]
            ));
        } else {
            assert_eq!(statuses, [event::Status::Ignored]);
            assert!(messages.is_empty());
        }
        (ui.into_cache(), messages, captured)
    };
    let task = if captured {
        Task::batch(
            messages
                .into_iter()
                .map(|message| workspace.update(message)),
        )
    } else {
        // The subscription forwards ignored keys to the workspace shortcut handler.
        workspace.update(Desktop::Key(
            id,
            Key::Named(Named::Tab),
            Location::Standard,
            modifiers,
            Some("\t".into()),
        ))
    };
    let mut ui = UserInterface::build(workspace.settings_view(id).unwrap(), SIZE, cache, renderer);
    test_input::apply(&mut ui, renderer, task);
    ui.into_cache()
}

fn press(
    workspace: &Workspace,
    id: window::Id,
    renderer: &mut Renderer,
    cache: Cache,
    key: Key,
    text: Option<&str>,
) -> (Cache, Vec<Desktop>) {
    let mut ui = UserInterface::build(workspace.settings_view(id).unwrap(), SIZE, cache, renderer);
    let messages = test_input::press(&mut ui, renderer, key, text);
    (ui.into_cache(), messages)
}

#[test]
fn settings_navigation_can_be_activated_from_the_keyboard_without_losing_the_draft() {
    let mut workspace = Workspace::default();
    let (owner, _) = workspace.open_window(false);
    let _ = workspace.open_settings(owner, Some(Section::Font));
    let id = workspace.settings.for_owner(owner).unwrap();
    let _ = workspace.update_settings(Message::FontSize(id, 21));
    let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
    let mut ui = UserInterface::build(
        workspace.settings_view(id).unwrap(),
        SIZE,
        Cache::default(),
        &mut renderer,
    );
    test_input::apply(
        &mut ui,
        &renderer,
        workspace.focus_settings_search(id).unwrap(),
    );
    let cache = ui.into_cache();
    let cache = tab(&mut workspace, id, &mut renderer, cache, false);
    let (_, messages) = press(
        &workspace,
        id,
        &mut renderer,
        cache,
        Key::Named(Named::Enter),
        None,
    );
    let [message] = messages
        .try_into()
        .expect("Next section should have keyboard focus");
    assert!(
        matches!(message, Desktop::Settings(Message::Section(owner, Section::Colors)) if owner == id)
    );
    let _ = workspace.update(message);

    for (control, key, expected) in [
        (frame::GUIDE, Named::Enter, None),
        (frame::PREVIOUS_SECTION, Named::Space, Some(Section::Font)),
    ] {
        let mut ui = UserInterface::build(
            workspace.settings_view(id).unwrap(),
            SIZE,
            Cache::default(),
            &mut renderer,
        );
        test_input::apply(
            &mut ui,
            &renderer,
            widget::operation::focus(widget::Id::new(control)),
        );
        let messages = test_input::press(&mut ui, &mut renderer, Key::Named(key), None);
        match (expected, messages.as_slice()) {
            (None, [Desktop::Settings(Message::Guide(target))]) if *target == id => {}
            (Some(expected), [Desktop::Settings(Message::Section(target, actual))])
                if *target == id && *actual == expected => {}
            _ => panic!("unexpected activation from {control}: {messages:?}"),
        }
    }
    assert_eq!(
        workspace
            .settings
            .0
            .as_ref()
            .unwrap()
            .draft
            .preferences
            .terminal_font,
        21
    );
}

#[test]
fn summary_review_escape_restores_the_action_for_keyboard_reopening() {
    let mut workspace = Workspace::default();
    workspace.window_settings.journal_ai.enabled = true;
    let (owner, _) = workspace.open_window(false);
    let _ = workspace.open_settings(owner, Some(Section::Logging));
    let id = workspace.settings.for_owner(owner).unwrap();
    let _ = workspace.update_settings(Message::JournalSummaryOptions(id));
    let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
    let (cache, messages) = press(
        &workspace,
        id,
        &mut renderer,
        Cache::default(),
        Key::Named(Named::Escape),
        None,
    );
    let [message] = messages.try_into().expect("one Escape message");
    let restore = workspace.update(message);
    assert!(!workspace.journal_summaries.has_review(id));
    let mut ui = UserInterface::build(
        workspace.settings_view(id).unwrap(),
        SIZE,
        cache,
        &mut renderer,
    );
    test_input::apply(&mut ui, &renderer, restore);
    let messages = test_input::press(&mut ui, &mut renderer, Key::Named(Named::Enter), None);
    assert!(matches!(
        messages.as_slice(),
        [Desktop::Settings(Message::JournalSummaryOptions(target))] if *target == id
    ));
}

#[test]
fn settings_tab_wraps_between_search_save_and_cancel_without_losing_focus() {
    for section in [
        Section::Font,
        Section::Terminal,
        Section::Window,
        Section::AgentDesign,
    ] {
        for query in ["", "scroll"] {
            let mut workspace = Workspace::default();
            let (owner, _) = workspace.open_window(false);
            let _ = workspace.open_settings(owner, Some(Section::Font));
            let id = workspace.settings.for_owner(owner).unwrap();
            let _ = workspace.update_settings(Message::Section(id, section));
            let _ = workspace.update_settings(Message::Search(id, query.into()));
            let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
            let mut ui = UserInterface::build(
                workspace.settings_view(id).unwrap(),
                SIZE,
                Cache::default(),
                &mut renderer,
            );
            test_input::apply(
                &mut ui,
                &renderer,
                workspace.focus_settings_search(id).unwrap(),
            );
            let mut cache = ui.into_cache();

            cache = tab(&mut workspace, id, &mut renderer, cache, true);
            let (next, messages) = press(
                &workspace,
                id,
                &mut renderer,
                cache,
                Key::Named(Named::Space),
                Some(" "),
            );
            assert!(
                matches!(messages.as_slice(), [Desktop::Settings(Message::Save(target))] if *target == id),
                "{section:?}, {query:?}: {messages:?}"
            );
            cache = tab(&mut workspace, id, &mut renderer, next, false);
            let (next, messages) = press(
                &workspace,
                id,
                &mut renderer,
                cache,
                Key::Character("x".into()),
                Some("x"),
            );
            assert!(
                matches!(messages.as_slice(), [Desktop::Settings(Message::Search(target, _))] if *target == id)
            );
            cache = tab(&mut workspace, id, &mut renderer, next, true);
            cache = tab(&mut workspace, id, &mut renderer, cache, true);
            let (next, messages) = press(
                &workspace,
                id,
                &mut renderer,
                cache,
                Key::Named(Named::Enter),
                None,
            );
            assert!(
                matches!(messages.as_slice(), [Desktop::Settings(Message::Cancel(target))] if *target == id)
            );
            cache = tab(&mut workspace, id, &mut renderer, next, false);
            let (_, messages) = press(
                &workspace,
                id,
                &mut renderer,
                cache,
                Key::Named(Named::Enter),
                None,
            );
            assert!(
                matches!(messages.as_slice(), [Desktop::Settings(Message::Save(target))] if *target == id)
            );
            assert!(
                workspace.settings.for_owner(owner).is_some(),
                "the test only inspects activation messages"
            );
        }
    }
}

#[test]
fn owned_theme_forms_focus_name_without_moving_the_scrolled_settings_page() {
    use iced::advanced::widget::{Operation, operation};
    use iced::{Rectangle, Vector};

    struct Position {
        page: widget::Id,
        name: widget::Id,
        viewport: Option<(Rectangle, Vector)>,
        focused_name: Option<Rectangle>,
    }
    impl Operation for Position {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }
        fn scrollable(
            &mut self,
            id: Option<&widget::Id>,
            bounds: Rectangle,
            _: Rectangle,
            translation: Vector,
            _: &mut dyn operation::Scrollable,
        ) {
            if id == Some(&self.page) {
                self.viewport = Some((bounds, translation));
            }
        }
        fn focusable(
            &mut self,
            id: Option<&widget::Id>,
            bounds: Rectangle,
            state: &mut dyn operation::Focusable,
        ) {
            if id == Some(&self.name) && state.is_focused() {
                self.focused_name = Some(bounds);
            }
        }
    }

    for edit in [
        theme_settings::Edit::New,
        theme_settings::Edit::Modify,
        theme_settings::Edit::Duplicate,
    ] {
        for searched in [false, true] {
            let mut workspace = Workspace {
                window_settings: WindowSettings::default(),
                ..Workspace::default()
            };
            let (owner, _) = workspace.open_window(false);
            let _ = workspace.open_settings(owner, Some(Section::Themes));
            let id = workspace.settings.for_owner(owner).unwrap();
            let selected = workspace
                .settings
                .0
                .as_ref()
                .unwrap()
                .draft
                .preferences
                .themes
                .iter()
                .next()
                .unwrap()
                .id;
            let _ = workspace.update_settings(Message::Theme(
                id,
                theme_settings::Edit::Select(Some(selected)),
            ));
            let reveal = searched.then(|| {
                let _ =
                    workspace.update_settings(Message::Search(id, Setting::Themes.label().into()));
                workspace
                    .update_settings(Message::Reveal(id, SearchTarget::Setting(Setting::Themes)))
            });
            let dialog = workspace.settings.0.as_ref().unwrap();
            let before = serde_json::to_value(&dialog.draft.preferences).unwrap();
            let mut position = Position {
                page: dialog.page_scroll.clone(),
                name: widget::Id::unique(),
                viewport: None,
                focused_name: None,
            };
            let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
            let mut ui = UserInterface::build(
                workspace.settings_view(id).unwrap(),
                SIZE,
                Cache::default(),
                &mut renderer,
            );
            if let Some(reveal) = reveal {
                test_input::apply(&mut ui, &renderer, reveal);
            }
            test_input::apply(
                &mut ui,
                &renderer,
                widget::operation::snap_to(
                    position.page.clone(),
                    widget::operation::RelativeOffset::END,
                ),
            );
            ui.operate(&renderer, &mut position);
            let parent_scroll = position.viewport.unwrap().1.y;
            assert!(parent_scroll > 0.0);
            let cache = ui.into_cache();

            let _ = workspace.update_settings(Message::Theme(id, edit.clone()));
            let dialog = workspace.settings.0.as_ref().unwrap();
            let child = dialog.theme_window.as_ref().unwrap();
            let child_id = child.id;
            assert_eq!(workspace.placed_dialog_owner(child_id), Some(id));
            assert_eq!(
                serde_json::to_value(&dialog.draft.preferences).unwrap(),
                before
            );
            let mut parent = UserInterface::build(
                workspace.settings_view(id).unwrap(),
                SIZE,
                cache,
                &mut renderer,
            );
            parent.operate(&renderer, &mut position);
            assert_eq!(position.viewport.unwrap().1.y, parent_scroll);
            drop(parent);
            position.page = child.scroll.clone();
            position.name = child.name.clone();
            position.viewport = None;
            let task = workspace.update_settings(Message::ThemeForm(
                child_id,
                theme_settings::form_window::Action::Focus,
            ));
            let mut ui = UserInterface::build(
                workspace.settings_view(child_id).unwrap(),
                Size::new(420.0, 340.0),
                Cache::default(),
                &mut renderer,
            );
            test_input::apply(&mut ui, &renderer, task);
            ui.operate(&renderer, &mut position);
            let (viewport, translation) = position.viewport.unwrap();
            let name = position.focused_name.expect("theme name should have focus");
            assert!(translation.y.abs() < 0.5, "{edit:?}, searched={searched}");
            assert!(name.y >= viewport.y);
            assert!(name.y + name.height <= viewport.y + viewport.height);
            let messages = test_input::press(
                &mut ui,
                &mut renderer,
                Key::Character("x".into()),
                Some("x"),
            );
            assert!(matches!(
                messages.as_slice(),
                [Desktop::Settings(Message::ThemeForm(
                    id,
                    theme_settings::form_window::Action::Edit(theme_settings::Edit::Name(name))
                ))] if *id == child_id && name == "x"
            ));
            for _ in 0..8 {
                let _ = test_input::press(&mut ui, &mut renderer, Key::Named(Named::Tab), None);
            }
            position.viewport = None;
            ui.operate(&renderer, &mut position);
            assert!(
                position.viewport.unwrap().1.y > 0.0,
                "Tab should reveal the lower color fields"
            );
        }
    }
}
