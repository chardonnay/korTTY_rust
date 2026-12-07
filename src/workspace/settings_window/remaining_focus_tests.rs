use iced::advanced::widget::operation::focusable;
use iced::{Font, Renderer};
use iced_runtime::{UserInterface, user_interface::Cache};

use super::*;
use crate::settings_search::test_input;

fn workspace() -> (Workspace, window::Id) {
    let mut workspace = Workspace::default();
    workspace.clipboard.policy = ClipboardPolicy::default();
    workspace.window_settings = WindowSettings::default();
    let (owner, _) = workspace.open_window(false);
    let _ = workspace.open_settings(owner, Some(Section::Font));
    let id = workspace.settings.for_owner(owner).unwrap();
    (workspace, id)
}

fn activate(
    workspace: &mut Workspace,
    id: window::Id,
    setting: Setting,
    keys: &[(Key, Option<&str>)],
) -> Vec<Desktop> {
    activate_target(workspace, id, setting, setting, keys)
}

fn activate_target(
    workspace: &mut Workspace,
    id: window::Id,
    setting: Setting,
    revealed: Setting,
    keys: &[(Key, Option<&str>)],
) -> Vec<Desktop> {
    let before =
        serde_json::to_value(&workspace.settings.0.as_ref().unwrap().draft.preferences).unwrap();
    let _ = workspace.update_settings(Message::Search(id, setting.label().into()));
    let task = workspace.update_settings(Message::Reveal(id, SearchTarget::Setting(setting)));
    let dialog = workspace.settings.0.as_ref().unwrap();
    assert_eq!(dialog.revealed, Some(revealed));
    assert_eq!(
        serde_json::to_value(&dialog.draft.preferences).unwrap(),
        before
    );
    let search = dialog.search_input.clone();
    let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
    let mut ui = UserInterface::build(
        workspace.settings_view(id).unwrap(),
        Size::new(800.0, 550.0),
        Cache::default(),
        &mut renderer,
    );
    ui.operate(&renderer, &mut focusable::focus(search));
    test_input::apply(&mut ui, &renderer, task);
    keys.iter()
        .flat_map(|(key, text)| test_input::press(&mut ui, &mut renderer, key.clone(), *text))
        .collect()
}

#[test]
fn remaining_switch_search_targets_activate_the_corresponding_draft_action() {
    for setting in [
        Setting::DesignAnimations,
        Setting::UiFontScaleAuto,
        Setting::SftpIdle,
        Setting::SftpResume,
        Setting::SftpKeepPartial,
        Setting::RecordingAfterRestart,
        Setting::RecordingColors,
        Setting::JournalClickableLinks,
        Setting::JournalAiSummaries,
        Setting::JournalVision,
        Setting::JournalAutomaticVision,
        Setting::JournalScreenshotAnalysis,
        Setting::ExportWatermark,
        Setting::ExportSnippetCode,
        Setting::SnippetLineNumbers,
        Setting::SnippetWordWrap,
        Setting::SnippetAiAdditionalInstructions,
        Setting::Highlighting,
        Setting::TerminalNotifications,
    ] {
        let (mut workspace, id) = workspace();
        if setting == Setting::JournalVision {
            let _ = workspace.update_settings(Message::Section(id, Section::Logging));
            let _ = workspace.update_settings(Message::Logging(
                id,
                logging_settings::Edit::JournalAiEnabled(true),
            ));
        }
        let messages = activate(
            &mut workspace,
            id,
            setting,
            &[(Key::Named(Named::Space), Some(" "))],
        );
        let [Desktop::Settings(message)] = messages.as_slice() else {
            panic!("{setting:?}: {messages:?}")
        };
        assert!(
            matches!(
                (setting, message),
                (Setting::DesignAnimations, Message::DesignAnimations(..))
                    | (Setting::UiFontScaleAuto, Message::UiFontScaleAuto(..))
                    | (Setting::SftpIdle, Message::SftpIdleEnabled(..))
                    | (Setting::SftpResume, Message::SftpResume(..))
                    | (Setting::SftpKeepPartial, Message::SftpKeepPartial(..))
                    | (
                        Setting::RecordingAfterRestart,
                        Message::Video(_, video_settings::Edit::EnableAfterRestart(_))
                    )
                    | (
                        Setting::RecordingColors,
                        Message::Video(_, video_settings::Edit::CaptureColors(_))
                    )
                    | (
                        Setting::JournalClickableLinks,
                        Message::Logging(_, logging_settings::Edit::JournalClickableLinks(_))
                    )
                    | (
                        Setting::JournalAiSummaries,
                        Message::Logging(_, logging_settings::Edit::JournalAiSummaries(_))
                    )
                    | (
                        Setting::JournalVision,
                        Message::Logging(_, logging_settings::Edit::JournalVisionEnabled(_))
                    )
                    | (
                        Setting::JournalAutomaticVision,
                        Message::Logging(_, logging_settings::Edit::JournalAutomaticVision(_))
                    )
                    | (
                        Setting::JournalScreenshotAnalysis,
                        Message::Logging(_, logging_settings::Edit::JournalScreenshotAnalysis(_))
                    )
                    | (
                        Setting::ExportWatermark,
                        Message::Export(_, export_settings::Edit::Watermark(_))
                    )
                    | (
                        Setting::ExportSnippetCode,
                        Message::Export(_, export_settings::Edit::IncludeScriptByDefault(_))
                    )
                    | (
                        Setting::SnippetLineNumbers,
                        Message::SnippetAppearance(
                            _,
                            snippet_editor_settings::Edit::LineNumbers(_)
                        )
                    )
                    | (
                        Setting::SnippetWordWrap,
                        Message::SnippetAppearance(_, snippet_editor_settings::Edit::WordWrap(_))
                    )
                    | (
                        Setting::SnippetAiAdditionalInstructions,
                        Message::SnippetAiAdditionalInstructions(..)
                    )
                    | (
                        Setting::Highlighting,
                        Message::Highlighting(_, highlight_settings::Edit::Enabled(_))
                    )
                    | (
                        Setting::TerminalNotifications,
                        Message::TerminalNotifications(
                            _,
                            super::super::terminal_notifications::Edit::Bell(_)
                        )
                    )
            ),
            "{setting:?}: {messages:?}"
        );
    }
}

#[test]
fn export_search_focuses_the_enable_switch_or_enabled_text_without_duplicate_targets() {
    for setting in [Setting::ExportWatermark, Setting::ExportFooter] {
        for enabled in [false, true] {
            let (mut workspace, id) = workspace();
            let _ = workspace.update_settings(Message::Section(id, Section::Export));
            let edit = if setting == Setting::ExportWatermark {
                export_settings::Edit::Watermark(enabled)
            } else {
                export_settings::Edit::Footer(enabled)
            };
            let _ = workspace.update_settings(Message::Export(id, edit));
            let key = if enabled {
                Key::Character("x".into())
            } else {
                Key::Named(Named::Space)
            };
            let messages = activate(
                &mut workspace,
                id,
                setting,
                &[(key, Some(if enabled { "x" } else { " " }))],
            );
            assert!(
                matches!(
                    (setting, enabled, messages.as_slice()),
                    (
                        Setting::ExportWatermark,
                        false,
                        [Desktop::Settings(Message::Export(
                            _,
                            export_settings::Edit::Watermark(true)
                        ))]
                    ) | (
                        Setting::ExportFooter,
                        false,
                        [Desktop::Settings(Message::Export(
                            _,
                            export_settings::Edit::Footer(true)
                        ))]
                    ) | (
                        Setting::ExportWatermark,
                        true,
                        [Desktop::Settings(Message::Export(
                            _,
                            export_settings::Edit::WatermarkText(_)
                        ))]
                    ) | (
                        Setting::ExportFooter,
                        true,
                        [Desktop::Settings(Message::Export(
                            _,
                            export_settings::Edit::FooterText(_)
                        ))]
                    )
                ),
                "{setting:?}, {enabled}: {messages:?}"
            );
        }
    }
}

#[test]
fn export_field_search_targets_edit_the_exact_enabled_field_or_offer_its_switch() {
    use export_settings::Edit;

    assert_eq!(
        search_matches("watermark colour").next(),
        Some(Setting::ExportWatermarkColor)
    );
    for (field, group, enable) in [
        (
            Setting::ExportWatermarkText,
            Setting::ExportWatermark,
            Edit::Watermark as fn(bool) -> Edit,
        ),
        (
            Setting::ExportWatermarkColor,
            Setting::ExportWatermark,
            Edit::Watermark,
        ),
        (
            Setting::ExportFooterText,
            Setting::ExportFooter,
            Edit::Footer,
        ),
    ] {
        assert_eq!(search_matches(field.label()).next(), Some(field));
        let (mut workspace, id) = workspace();
        let _ = workspace.update_settings(Message::Section(id, Section::Export));
        let _ = workspace.update_settings(Message::Export(id, enable(false)));
        let actions = activate_target(
            &mut workspace,
            id,
            field,
            group,
            &[(Key::Named(Named::Space), Some(" "))],
        );
        assert!(matches!(
            (group, actions.as_slice()),
            (
                Setting::ExportWatermark,
                [Desktop::Settings(Message::Export(_, Edit::Watermark(true)))]
            ) | (
                Setting::ExportFooter,
                [Desktop::Settings(Message::Export(_, Edit::Footer(true)))]
            )
        ));
        let _ = workspace.update(actions.into_iter().next().unwrap());

        let actions = activate(
            &mut workspace,
            id,
            field,
            &[(Key::Character("f".into()), Some("f"))],
        );
        assert!(matches!(
            (field, actions.as_slice()),
            (
                Setting::ExportWatermarkText,
                [Desktop::Settings(Message::Export(
                    _,
                    Edit::WatermarkText(_)
                ))]
            ) | (
                Setting::ExportWatermarkColor,
                [Desktop::Settings(Message::Export(
                    _,
                    Edit::WatermarkColor(_)
                ))]
            ) | (
                Setting::ExportFooterText,
                [Desktop::Settings(Message::Export(_, Edit::FooterText(_)))]
            )
        ));
    }
}

#[test]
fn invalid_export_color_focuses_the_color_field_after_save_from_another_page() {
    let (mut workspace, id) = workspace();
    let _ = workspace.update_settings(Message::Section(id, Section::Export));
    let _ = workspace.update_settings(Message::Export(id, export_settings::Edit::Watermark(true)));
    let _ = workspace.update_settings(Message::Export(
        id,
        export_settings::Edit::WatermarkColor("#12345".into()),
    ));
    let _ = workspace.update_settings(Message::Section(id, Section::Video));
    let task = workspace.save_settings_to(id, |_| panic!("invalid color reached persistence"));
    let dialog = workspace.settings.0.as_ref().unwrap();
    assert_eq!(dialog.section, Section::Export);
    assert!(dialog.problem.is_some());
    let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
    let mut ui = UserInterface::build(
        workspace.settings_view(id).unwrap(),
        Size::new(620.0, 450.0),
        Cache::default(),
        &mut renderer,
    );
    test_input::apply(&mut ui, &renderer, task);
    assert!(matches!(
        test_input::press(&mut ui, &mut renderer, Key::Character("6".into()), Some("6"))
            .as_slice(),
        [Desktop::Settings(Message::Export(
            _,
            export_settings::Edit::WatermarkColor(value)
        ))] if value == "#123456"
    ));
}

#[test]
fn group_and_action_search_targets_have_explicit_keyboard_anchors() {
    for setting in [
        Setting::Themes,
        Setting::PreviousAppDesign,
        Setting::NextAppDesign,
        Setting::Shortcuts,
        Setting::SnippetCompletionShortcut,
        Setting::AgentDesign,
    ] {
        let (mut workspace, id) = workspace();
        let keys = if setting == Setting::Shortcuts {
            vec![(Key::Character("x".into()), Some("x"))]
        } else if setting == Setting::AgentDesign {
            vec![
                (Key::Named(Named::Space), Some(" ")),
                (Key::Named(Named::Home), None),
                (Key::Named(Named::ArrowDown), None),
                (Key::Named(Named::Enter), None),
            ]
        } else {
            vec![(Key::Named(Named::Space), Some(" "))]
        };
        let messages = activate(&mut workspace, id, setting, &keys);
        assert!(
            matches!(
                (setting, messages.as_slice()),
                (
                    Setting::Themes,
                    [Desktop::Settings(Message::Theme(
                        _,
                        theme_settings::Edit::New
                    ))]
                ) | (
                    Setting::PreviousAppDesign | Setting::NextAppDesign,
                    [Desktop::Settings(Message::Design(..))]
                ) | (
                    Setting::Shortcuts,
                    [Desktop::Settings(Message::KeyBinding(
                        _,
                        super::super::key_bindings::Edit::Filter(_)
                    ))]
                ) | (
                    Setting::SnippetCompletionShortcut,
                    [Desktop::Settings(Message::RecordSnippetCompletionShortcut(
                        _
                    ))]
                ) | (
                    Setting::AgentDesign,
                    [Desktop::Settings(Message::AgentDesignCatalog(
                        _,
                        agent_design_settings::Edit::Select(_)
                    ))]
                )
            ),
            "{setting:?}: {messages:?}"
        );
    }
    let (mut workspace, id) = workspace();
    let messages = activate(
        &mut workspace,
        id,
        Setting::UiFontScale,
        &[(Key::Named(Named::ArrowRight), None)],
    );
    assert!(matches!(
        messages.as_slice(),
        [Desktop::Settings(Message::UiFontScaleStep(_, true))]
    ));
}

#[test]
fn conditional_and_managed_controls_only_receive_focus_when_editable() {
    for setting in [
        Setting::SftpResume,
        Setting::SftpKeepPartial,
        Setting::RecordingAfterRestart,
        Setting::JournalAiSummaries,
        Setting::JournalAutomaticVision,
        Setting::JournalScreenshotAnalysis,
        Setting::TerminalNotifications,
    ] {
        let (mut workspace, id) = workspace();
        workspace.clipboard.policy.file_transfer_allowed = false;
        workspace.clipboard.policy.recording_allowed = false;
        workspace.clipboard.policy.ai_allowed = false;
        workspace.clipboard.policy.desktop_notifications_allowed = false;
        let messages = activate(
            &mut workspace,
            id,
            setting,
            &[(Key::Named(Named::Space), Some(" "))],
        );
        assert!(
            matches!(messages.as_slice(),[Desktop::Settings(Message::Search(_,value))] if value==" "),
            "{setting:?}: {messages:?}"
        );
    }
    let (mut scaled, scale_id) = workspace();
    scaled
        .settings
        .0
        .as_mut()
        .unwrap()
        .draft
        .preferences
        .appearance
        .ui_font_scale_auto = Some(true);
    let messages = activate(
        &mut scaled,
        scale_id,
        Setting::UiFontScale,
        &[(Key::Named(Named::Space), Some(" "))],
    );
    assert!(
        matches!(messages.as_slice(), [Desktop::Settings(Message::Search(_, value))] if value == " ")
    );
    let (mut workspace, id) = workspace();
    let _ = workspace.update_settings(Message::Section(id, Section::Sftp));
    let _ = workspace.update_settings(Message::SftpIdleEnabled(id, true));
    let messages = activate(
        &mut workspace,
        id,
        Setting::SftpIdleMinutes,
        &[(Key::Character("9".into()), Some("9"))],
    );
    assert!(matches!(
        messages.as_slice(),
        [Desktop::Settings(Message::SftpNumber(
            _,
            sftp_settings::Number::Idle,
            _
        ))]
    ));
}

#[test]
fn revealed_group_controls_remain_visible_in_a_compact_settings_window() {
    use iced::advanced::widget::{Operation, operation};
    use iced::{Rectangle, Vector};

    struct Measure {
        page: widget::Id,
        target: widget::Id,
        viewport: Option<(Rectangle, Vector)>,
        control: Option<Rectangle>,
    }
    impl Operation for Measure {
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
            if id == Some(&self.target) && state.is_focused() {
                self.control = Some(bounds);
            }
        }
    }

    for setting in [Setting::Themes, Setting::Shortcuts, Setting::AgentDesign] {
        let (mut workspace, id) = workspace();
        let _ = workspace.update_settings(Message::Search(id, setting.label().into()));
        let task = workspace.update_settings(Message::Reveal(id, SearchTarget::Setting(setting)));
        let dialog = workspace.settings.0.as_ref().unwrap();
        let mut measure = Measure {
            page: dialog.page_scroll.clone(),
            target: if setting == Setting::AgentDesign {
                agent_design_settings::combination_picker_id(id)
            } else {
                dialog.revealed_input.clone()
            },
            viewport: None,
            control: None,
        };
        let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
        let mut ui = UserInterface::build(
            workspace.settings_view(id).unwrap(),
            Size::new(800.0, 550.0),
            Cache::default(),
            &mut renderer,
        );
        test_input::apply(&mut ui, &renderer, task);
        ui.operate(&renderer, &mut measure);
        let (viewport, translation) = measure.viewport.expect("page viewport");
        let control = measure.control.expect("focused group control");
        let top = control.y - translation.y;
        assert!(
            top >= viewport.y - 0.5,
            "{setting:?}: control above viewport"
        );
        assert!(
            top + control.height <= viewport.y + viewport.height + 0.5,
            "{setting:?}: control below viewport"
        );
    }
}
