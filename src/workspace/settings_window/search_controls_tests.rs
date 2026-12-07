use iced::advanced::widget::{Operation, operation::Focusable};
use iced::{Font, Rectangle, Renderer};
use iced_runtime::{UserInterface, user_interface::Cache};

use super::*;
use crate::settings_search::test_input;

fn workspace() -> (Workspace, window::Id) {
    let mut workspace = Workspace::default();
    workspace.clipboard.policy = ClipboardPolicy::default();
    workspace.window_settings = WindowSettings::default();
    workspace.window_settings.application_updates.enabled = true;
    let (owner, _) = workspace.open_window(false);
    let _ = workspace.open_settings(owner, Some(Section::Font));
    let id = workspace.settings.for_owner(owner).unwrap();
    (workspace, id)
}

fn reveal(workspace: &mut Workspace, id: window::Id, setting: Setting) -> Task<Desktop> {
    let _ = workspace.update_settings(Message::Search(id, setting.label().into()));
    workspace.update_settings(Message::Reveal(id, SearchTarget::Setting(setting)))
}

fn activate(
    workspace: &mut Workspace,
    id: window::Id,
    setting: Setting,
    keys: &[Named],
) -> Vec<Desktop> {
    let task = reveal(workspace, id, setting);
    assert_eq!(
        workspace.settings.0.as_ref().unwrap().revealed,
        Some(setting)
    );
    let search = workspace.settings.0.as_ref().unwrap().search_input.clone();
    let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
    let mut ui = UserInterface::build(
        workspace.settings_view(id).unwrap(),
        Size::new(900.0, 600.0),
        Cache::default(),
        &mut renderer,
    );
    ui.operate(
        &renderer,
        &mut iced::advanced::widget::operation::focusable::focus(search),
    );
    test_input::apply(&mut ui, &renderer, task);
    keys.iter()
        .flat_map(|key| {
            test_input::press(
                &mut ui,
                &mut renderer,
                Key::Named(*key),
                (*key == Named::Space).then_some(" "),
            )
        })
        .collect()
}

fn slider_value(setting: Setting, preferences: &WindowSettings) -> u32 {
    match setting {
        Setting::ScrollbackMemory => preferences.scrollback_memory_mib.into(),
        Setting::ApplicationUpdateInterval => preferences.application_updates.interval_days.into(),
        _ => panic!("not a slider"),
    }
}

#[test]
fn searched_sliders_accept_arrows_home_and_end_and_keep_changes_in_the_draft() {
    for (setting, min, max) in [
        (
            Setting::ScrollbackMemory,
            u32::from(ScrollbackConfig::MIN_MEMORY_MIB),
            u32::from(ScrollbackConfig::MAX_MEMORY_MIB),
        ),
        (Setting::ApplicationUpdateInterval, 1, 30),
    ] {
        for key in [Named::Home, Named::End, Named::ArrowLeft, Named::ArrowRight] {
            let (mut workspace, id) = workspace();
            let before = slider_value(setting, &workspace.window_settings);
            let expected = match key {
                Named::Home => min,
                Named::End => max,
                Named::ArrowLeft => before.saturating_sub(1).max(min),
                _ => before.saturating_add(1).min(max),
            };
            let messages = activate(&mut workspace, id, setting, &[key]);
            assert!(
                matches!(messages.as_slice(), [Desktop::Settings(_)]),
                "{setting:?}: {messages:?}"
            );
            let _ = workspace.update(messages.into_iter().next().unwrap());
            assert_eq!(
                slider_value(
                    setting,
                    &workspace.settings.0.as_ref().unwrap().draft.preferences
                ),
                expected,
                "{setting:?}: {key:?}"
            );
            assert_eq!(slider_value(setting, &workspace.window_settings), before);
        }
    }
}

#[test]
fn searched_terminal_spinners_adjust_the_individual_draft_values() {
    let (mut workspace, id) = workspace();
    let defaults = crate::session::GridSize::default();
    let lines = workspace.window_settings.scrollback_lines;
    let paste_threshold = workspace.window_settings.paste_large_warning_kib;
    let paste_delay = workspace.window_settings.paste_line_delay_ms;
    let keepalive = workspace.window_settings.ssh_keepalive_interval;
    for (setting, key) in [
        (Setting::TerminalColumns, Named::ArrowUp),
        (Setting::TerminalRows, Named::ArrowDown),
        (Setting::ScrollbackLines, Named::ArrowUp),
        (Setting::LargePasteWarning, Named::ArrowUp),
        (Setting::PasteLineDelay, Named::ArrowUp),
        (Setting::SshKeepAliveInterval, Named::ArrowUp),
        (Setting::SnippetFontSize, Named::ArrowUp),
        (Setting::SnippetAnalysisHistory, Named::ArrowDown),
    ] {
        let messages = activate(&mut workspace, id, setting, &[key]);
        assert_eq!(messages.len(), 1, "{setting:?}: {messages:?}");
        let _ = workspace.update(messages.into_iter().next().unwrap());
    }
    let draft = &workspace.settings.0.as_ref().unwrap().draft.preferences;
    assert_eq!(draft.terminal_columns, Some(defaults.columns + 1));
    assert_eq!(draft.terminal_rows, Some(defaults.rows - 1));
    assert_eq!(draft.scrollback_lines, lines + 1000);
    assert_eq!(draft.paste_large_warning_kib, paste_threshold + 1);
    assert_eq!(draft.paste_line_delay_ms, paste_delay + 10);
    assert_eq!(draft.ssh_keepalive_interval, keepalive + 5);
    assert_eq!(draft.snippet_appearance.font_size, 1);
    assert_eq!(draft.snippet_analysis_history_limit, Some(4));
    assert_eq!(workspace.window_settings.terminal_columns, None);
    assert_eq!(workspace.window_settings.terminal_rows, None);
    assert_eq!(workspace.window_settings.scrollback_lines, lines);
    assert_eq!(
        workspace.window_settings.paste_large_warning_kib,
        paste_threshold
    );
    assert_eq!(workspace.window_settings.paste_line_delay_ms, paste_delay);
    assert_eq!(workspace.window_settings.ssh_keepalive_interval, keepalive);
}

#[test]
fn searched_selectors_open_and_commit_the_corresponding_setting() {
    for setting in [
        Setting::FontFamily,
        Setting::AppDesign,
        Setting::ChatColorProfile,
        Setting::PasteWarning,
        Setting::SshDefaultEncoding,
        Setting::SerialDefaultEncoding,
        Setting::BoldTextMode,
        Setting::RemoteSidebar,
        Setting::SftpConflictDefault,
        Setting::EditorCursorStyle,
        Setting::SnippetFontFamily,
        Setting::SnippetCursorStyle,
        Setting::SnippetVersionHistory,
        Setting::SnippetAlternativeCount,
    ] {
        let (mut workspace, id) = workspace();
        let messages = activate(
            &mut workspace,
            id,
            setting,
            &[Named::Space, Named::Home, Named::ArrowDown, Named::Enter],
        );
        let [Desktop::Settings(action)] = messages.as_slice() else {
            panic!("{setting:?}: {messages:?}")
        };
        assert!(
            matches!(
                (setting, action),
                (Setting::FontFamily, Message::FontFamily(..))
                    | (Setting::AppDesign, Message::Design(..))
                    | (Setting::ChatColorProfile, Message::ChatColorProfile(..))
                    | (Setting::PasteWarning, Message::PasteWarning(..))
                    | (Setting::SshDefaultEncoding, Message::SshDefaultEncoding(..))
                    | (
                        Setting::SerialDefaultEncoding,
                        Message::SerialDefaultEncoding(..)
                    )
                    | (Setting::BoldTextMode, Message::BoldTextMode(..))
                    | (Setting::RemoteSidebar, Message::RemoteSidebar(..))
                    | (
                        Setting::SftpConflictDefault,
                        Message::SftpConflictDefault(..)
                    )
                    | (
                        Setting::EditorCursorStyle,
                        Message::EditorCaret(_, editor_settings::Edit::Shape(_))
                    )
                    | (
                        Setting::SnippetFontFamily,
                        Message::SnippetAppearance(_, snippet_editor_settings::Edit::Family(_))
                    )
                    | (
                        Setting::SnippetCursorStyle,
                        Message::SnippetAppearance(
                            _,
                            snippet_editor_settings::Edit::CursorStyle(_)
                        )
                    )
                    | (
                        Setting::SnippetVersionHistory,
                        Message::SnippetVersionHistory(..)
                    )
                    | (
                        Setting::SnippetAlternativeCount,
                        Message::SnippetAlternativeCount(..)
                    )
            ),
            "{setting:?}: {messages:?}"
        );
    }
}

#[test]
fn terminal_color_search_controls_support_keyboard_changes_in_the_draft() {
    let (mut workspace, id) = workspace();
    let previous_profile = workspace.window_settings.themes.selected();
    let previous_blink = workspace.window_settings.terminal_appearance().cursor_blink;
    let previous_sgr = workspace.window_settings.colors.sgr_enabled;

    for (query, setting) in [
        ("color profile", Setting::TerminalColorProfile),
        ("cursor blinks", Setting::TerminalCursorBlink),
        ("enable terminal colors", Setting::TerminalSgrColors),
    ] {
        let _ = workspace.update_settings(Message::Search(id, query.into()));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert_eq!(
            dialog
                .search_results(false, &workspace.clipboard.policy)
                .next(),
            Some(SearchTarget::Setting(setting))
        );
    }

    let messages = activate(
        &mut workspace,
        id,
        Setting::TerminalCursorBlink,
        &[Named::Space],
    );
    assert!(matches!(
        messages.as_slice(),
        [Desktop::Settings(Message::Color(target, color_settings::Edit::CursorBlink(blink)))]
            if *target == id && *blink != previous_blink
    ));
    let _ = workspace.update(messages.into_iter().next().unwrap());

    let messages = activate(
        &mut workspace,
        id,
        Setting::TerminalColorProfile,
        &[Named::Space, Named::Home, Named::ArrowDown, Named::Enter],
    );
    let [Desktop::Settings(Message::Color(target, color_settings::Edit::Profile(profile)))] =
        messages.as_slice()
    else {
        panic!("expected a color profile, got {messages:?}");
    };
    assert_eq!(*target, id);
    assert!(profile.is_some());
    let profile = *profile;
    let _ = workspace.update(messages.into_iter().next().unwrap());

    let messages = activate(
        &mut workspace,
        id,
        Setting::TerminalSgrColors,
        &[Named::Space],
    );
    assert!(matches!(
        messages.as_slice(),
        [Desktop::Settings(Message::Color(target, color_settings::Edit::EnableSgr(enabled)))]
            if *target == id && *enabled != previous_sgr
    ));
    let _ = workspace.update(messages.into_iter().next().unwrap());

    let draft = &workspace.settings.0.as_ref().unwrap().draft.preferences;
    assert_eq!(draft.themes.selected(), profile);
    assert_eq!(draft.terminal_appearance().cursor_blink, !previous_blink);
    assert_eq!(draft.colors.sgr_enabled, !previous_sgr);
    assert_eq!(
        workspace.window_settings.themes.selected(),
        previous_profile
    );
    assert_eq!(
        workspace.window_settings.terminal_appearance().cursor_blink,
        previous_blink
    );
    assert_eq!(workspace.window_settings.colors.sgr_enabled, previous_sgr);
}

#[test]
fn searched_notification_durations_accept_up_and_down_on_the_input() {
    for (setting, start) in [
        (Setting::CommandNotificationSeconds, 30_u16),
        (Setting::SilenceThreshold, 30),
    ] {
        let (mut workspace, id) = workspace();
        for (key, expected) in [(Named::ArrowUp, start + 1), (Named::ArrowDown, start)] {
            let messages = activate(&mut workspace, id, setting, &[key]);
            let [Desktop::Settings(action)] = messages.as_slice() else {
                panic!("{setting:?}: {messages:?}");
            };
            let value = match (setting, action) {
                (
                    Setting::CommandNotificationSeconds,
                    Message::CommandNotificationSeconds(_, value),
                )
                | (Setting::SilenceThreshold, Message::SilenceSeconds(_, value)) => value,
                _ => panic!("{setting:?}: {messages:?}"),
            };
            assert_eq!(value.parse::<u16>().unwrap(), expected);
            let _ = workspace.update(messages.into_iter().next().unwrap());
        }
    }
}

#[test]
fn backup_encryption_search_follows_the_selected_radio() {
    use crate::profile_backup::preferences::EncryptionMode;

    let (mut workspace, id) = workspace();
    for mode in [EncryptionMode::OpenPgp, EncryptionMode::Password] {
        let messages = activate(
            &mut workspace,
            id,
            Setting::BackupCredential,
            &[Named::ArrowDown],
        );
        let [Desktop::Settings(Message::Backup(target, backup::Edit::Encryption(next)))] =
            messages.as_slice()
        else {
            panic!("expected an encryption choice, got {messages:?}");
        };
        assert_eq!((*target, *next), (id, mode));
        let _ = workspace.update(messages.into_iter().next().unwrap());
        assert_eq!(
            workspace
                .settings
                .0
                .as_ref()
                .unwrap()
                .draft
                .backup
                .encryption,
            mode
        );
    }
}

#[test]
fn unavailable_selectors_and_sliders_keep_search_focus() {
    for setting in [
        Setting::SftpConflictDefault,
        Setting::ApplicationUpdateInterval,
        Setting::SshKeepAliveInterval,
    ] {
        let (mut workspace, id) = workspace();
        workspace.clipboard.policy.file_transfer_allowed = false;
        workspace.clipboard.policy.updates_allowed = false;
        workspace
            .settings
            .0
            .as_mut()
            .unwrap()
            .draft
            .preferences
            .ssh_keepalive_enabled = false;
        let messages = activate(&mut workspace, id, setting, &[Named::Space]);
        assert!(
            matches!(messages.as_slice(), [Desktop::Settings(Message::Search(target, value))] if *target == id && value == " "),
            "{setting:?}: {messages:?}"
        );
    }
}

#[derive(Default)]
struct FocusReport(Vec<String>);
impl Operation for FocusReport {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn focusable(&mut self, id: Option<&widget::Id>, _: Rectangle, state: &mut dyn Focusable) {
        if state.is_focused() {
            self.0.push(format!("{id:?}"));
        }
    }
}

#[test]
fn all_searchable_settings_reveal_their_section_without_editing_preferences() {
    let mut report = Vec::new();
    for &setting in Setting::ALL {
        let (mut workspace, id) = workspace();
        let before =
            serde_json::to_value(&workspace.settings.0.as_ref().unwrap().draft.preferences)
                .unwrap();
        let task = reveal(&mut workspace, id, setting);
        let dialog = workspace.settings.0.as_ref().unwrap();
        if dialog.revealed != Some(setting) {
            report.push(serde_json::json!({"setting":format!("{setting:?}"),"indexed":false}));
            continue;
        }
        assert_eq!(dialog.section, setting.section());
        assert_eq!(
            serde_json::to_value(&dialog.draft.preferences).unwrap(),
            before
        );
        let search = dialog.search_input.clone();
        let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
        let mut ui = UserInterface::build(
            workspace.settings_view(id).unwrap(),
            Size::new(900.0, 600.0),
            Cache::default(),
            &mut renderer,
        );
        ui.operate(
            &renderer,
            &mut iced::advanced::widget::operation::focusable::focus(search.clone()),
        );
        test_input::apply(&mut ui, &renderer, task);
        let mut focus = FocusReport::default();
        ui.operate(&renderer, &mut focus);
        let target_focused =
            !focus.0.is_empty() && !focus.0.contains(&format!("{:?}", Some(&search)));
        report.push(serde_json::json!({"setting":format!("{setting:?}"),"label":setting.label(),"section":setting.section().label(),"indexed":true,"control_focused":target_focused}));
    }
    let conditional_or_readonly = [
        "SftpIdleMinutes",
        "JournalVision",
        "AutomaticVaultUnlock",
        "SandboxAvailability",
        "RestoreOutputLines",
        "FixedWidth",
        "FixedHeight",
        "FixedX",
        "FixedY",
        "FixedMaximized",
    ];
    let unexpected: Vec<_> = report
        .iter()
        .filter(|row| row["indexed"] == true && row["control_focused"] == false)
        .filter(|row| !conditional_or_readonly.contains(&row["setting"].as_str().unwrap()))
        .map(|row| row["setting"].as_str().unwrap())
        .collect();
    assert!(
        unexpected.is_empty(),
        "available settings need a control focus target: {unexpected:?}"
    );
    if let Some(path) = std::env::var_os("KORTTY_SETTINGS_SEARCH_INVENTORY") {
        std::fs::write(path, serde_json::to_vec_pretty(&report).unwrap()).unwrap();
    }
    println!(
        "Settings search inventory: {} indexed, {} focused, {} total",
        report.iter().filter(|r| r["indexed"] == true).count(),
        report
            .iter()
            .filter(|r| r["control_focused"] == true)
            .count(),
        report.len()
    );
}

#[test]
fn slider_keys_follow_focus_instead_of_pointer_position_and_pointer_still_works() {
    use iced::advanced::clipboard;
    use iced::keyboard::{self, Location, key};
    use iced::{Event, Point, event, mouse};

    struct Bounds(widget::Id, Option<Rectangle>);
    impl Operation for Bounds {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }
        fn focusable(&mut self, id: Option<&widget::Id>, bounds: Rectangle, _: &mut dyn Focusable) {
            if id == Some(&self.0) {
                self.1 = Some(bounds);
            }
        }
    }
    let (workspace, id) = workspace();
    let dialog = workspace.settings.0.as_ref().unwrap();
    let first = dialog.control_id(Setting::ApplicationUpdateInterval, true);
    let second = dialog.control_id(Setting::ScrollbackMemory, true);
    let content = iced::widget::column![
        dialog.slider(
            Setting::ApplicationUpdateInterval,
            0_u8..=10,
            5,
            180,
            move |v| { Desktop::Settings(Message::ApplicationUpdateInterval(id, v)) }
        ),
        dialog.slider(Setting::ScrollbackMemory, 0_u8..=10, 5, 180, move |v| {
            Desktop::Settings(Message::ScrollbackMemory(id, v))
        }),
    ]
    .spacing(8);
    let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
    let mut ui = UserInterface::build(
        content,
        Size::new(240.0, 100.0),
        Cache::default(),
        &mut renderer,
    );
    let mut bounds = Bounds(first, None);
    ui.operate(&renderer, &mut bounds);
    let rect = bounds.1.expect("first slider exists");
    let point = Point::new(rect.x + rect.width * 0.8, rect.center().y);
    test_input::apply(&mut ui, &renderer, widget::operation::focus(second));
    let cursor = mouse::Cursor::Available(point);
    let mut messages = Vec::new();
    let (_, statuses) = ui.update(
        &[Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(Named::ArrowUp),
            modified_key: Key::Named(Named::ArrowUp),
            physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
            location: Location::Standard,
            modifiers: Modifiers::empty(),
            text: None,
            repeat: false,
        })],
        cursor,
        &mut renderer,
        &mut clipboard::Null,
        &mut messages,
    );
    assert_eq!(statuses, [event::Status::Captured]);
    assert!(
        matches!(messages.as_slice(), [Desktop::Settings(Message::ScrollbackMemory(target, 6))] if *target == id),
        "{messages:?}"
    );
    messages.clear();
    let (_, statuses) = ui.update(
        &[Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left,
        ))],
        cursor,
        &mut renderer,
        &mut clipboard::Null,
        &mut messages,
    );
    assert_eq!(statuses, [event::Status::Captured]);
    assert!(
        matches!(messages.as_slice(), [Desktop::Settings(Message::ApplicationUpdateInterval(target, _))] if *target == id),
        "{messages:?}"
    );
}
