use iced::widget::{column, container, row, rule, text, text_input};
use iced::{Alignment, Element, Length, Padding, font};

use crate::connection_window::color_picker;
use crate::session_journal::export_branding::{
    DEFAULT_FOOTER, DEFAULT_WATERMARK, Preferences, brand_input,
};
use crate::terminal_theme::Rgb;
use crate::workspace::dialog_design;

use super::{Desktop, Dialog, Message, Setting, WindowSettings, highlight_setting};

const LABEL_WIDTH: f32 = 97.0;
const FIELD_WIDTH: f32 = 360.0;
const COLUMN_GAP: f32 = 10.0;
const FORM_WIDTH: f32 = LABEL_WIDTH + COLUMN_GAP + FIELD_WIDTH;

#[derive(Clone, Debug)]
pub enum Edit {
    Watermark(bool),
    WatermarkText(String),
    WatermarkColor(String),
    Footer(bool),
    FooterText(String),
    IncludeScriptByDefault(bool),
}

#[derive(Default)]
pub(super) struct Editor {
    color_input: Option<String>,
}

impl Editor {
    pub(super) fn select_color(&mut self, preferences: &mut Preferences, color: Rgb) {
        self.color_input = None;
        preferences.watermark_color = color;
    }

    pub(super) fn valid(&self, preferences: &Preferences) -> bool {
        !preferences.watermark_enabled
            || self
                .color_input
                .as_deref()
                .is_none_or(|input| Rgb::parse(input).is_some())
    }

    pub(super) fn update(&mut self, settings: &mut WindowSettings, edit: Edit) {
        let preferences = &mut settings.export_branding;
        match edit {
            Edit::IncludeScriptByDefault(enabled) => {
                settings.snippet_analysis_export_include_code = enabled
            }
            Edit::Watermark(enabled) => preferences.watermark_enabled = enabled,
            Edit::Footer(enabled) => preferences.footer_enabled = enabled,
            Edit::WatermarkText(text) if preferences.watermark_enabled => {
                preferences.watermark_text = brand_input(&text);
            }
            Edit::WatermarkColor(mut text) if preferences.watermark_enabled => {
                text.truncate(text.floor_char_boundary(12));
                if let Some(color) = Rgb::parse(&text) {
                    preferences.watermark_color = color;
                }
                self.color_input = Some(text);
            }
            Edit::FooterText(text) if preferences.footer_enabled => {
                preferences.footer_text = brand_input(&text);
            }
            _ => {}
        }
    }
}

pub(super) fn view(dialog: &Dialog) -> Element<'_, Desktop> {
    let id = dialog.id;
    let send = move |edit| Desktop::Settings(Message::Export(id, edit));
    let preferences = &dialog.draft.preferences.export_branding;
    let color = preferences.watermark_color;
    let color_value = color.to_string();
    let watermark_toggle = dialog.toggle_with(
        Setting::ExportWatermark,
        preferences.watermark_enabled,
        Some(move |enabled| send(Edit::Watermark(enabled))),
        !preferences.watermark_enabled,
        Some(13),
    );
    let footer_toggle = dialog.toggle_with(
        Setting::ExportFooter,
        preferences.footer_enabled,
        Some(move |enabled| send(Edit::Footer(enabled))),
        !preferences.footer_enabled,
        Some(13),
    );
    let script_toggle = dialog.toggle_with(
        Setting::ExportSnippetCode,
        dialog
            .draft
            .preferences
            .snippet_analysis_export_include_code,
        Some(move |enabled| send(Edit::IncludeScriptByDefault(enabled))),
        true,
        Some(13),
    );
    let text_target = |group, field| {
        if dialog.revealed == Some(group) {
            group
        } else {
            field
        }
    };
    let watermark_text = dialog.reveal_input(
        text_target(Setting::ExportWatermark, Setting::ExportWatermarkText),
        preferences.watermark_enabled,
        text_input(DEFAULT_WATERMARK, &preferences.watermark_text)
            .size(13)
            .style(dialog_design::form_input)
            .on_input_maybe(
                preferences
                    .watermark_enabled
                    .then_some(move |text| send(Edit::WatermarkText(text))),
            ),
    );
    let watermark_color = dialog.reveal_input(
        Setting::ExportWatermarkColor,
        preferences.watermark_enabled,
        text_input(
            "#RRGGBB",
            dialog.export.color_input.as_deref().unwrap_or(&color_value),
        )
        .size(13)
        .style(dialog_design::form_input)
        .on_input_maybe(
            preferences
                .watermark_enabled
                .then_some(move |text| send(Edit::WatermarkColor(text))),
        )
        .width(120),
    );
    let footer_text = dialog.reveal_input(
        text_target(Setting::ExportFooter, Setting::ExportFooterText),
        preferences.footer_enabled,
        text_input(DEFAULT_FOOTER, &preferences.footer_text)
            .size(13)
            .style(dialog_design::form_input)
            .on_input_maybe(
                preferences
                    .footer_enabled
                    .then_some(move |text| send(Edit::FooterText(text))),
            ),
    );
    let palette = dialog
        .palette
        .view(
            color_picker::Target::Watermark,
            Some(color),
            preferences.watermark_enabled,
        )
        .map(move |edit| Desktop::Settings(Message::Palette(id, edit)));
    column![
        text("Exported documents").size(14).font(dialog_design::ui_font(font::Weight::Bold)),
        container(text("Applies to supported session journal and snippet analysis exports.").size(12).style(text::secondary)).max_width(560),
        form_group(dialog, Setting::ExportWatermark, column![
            watermark_toggle,
            form_group(dialog, Setting::ExportWatermarkText, field(Setting::ExportWatermarkText.label(), preferences.watermark_enabled, watermark_text)),
            form_group(dialog, Setting::ExportWatermarkColor, field(Setting::ExportWatermarkColor.label(), preferences.watermark_enabled, row![palette, watermark_color].spacing(8).align_y(Alignment::Center))),
            field_help("Shown faintly on PDF pages and HTML snippet analysis reports. Leave the text empty for the built-in watermark."),
        ].spacing(10)),
        container(rule::horizontal(1)).max_width(FORM_WIDTH),
        form_group(dialog, Setting::ExportFooter, column![
            footer_toggle,
            form_group(dialog, Setting::ExportFooterText, field(Setting::ExportFooterText.label(), preferences.footer_enabled, footer_text)),
            field_help("Shown in PDF, HTML and Markdown. Leave the text empty for the built-in footer and repository link."),
        ].spacing(10)),
        container(rule::horizontal(1)).max_width(FORM_WIDTH),
        form_group(dialog, Setting::ExportSnippetCode, column![
            script_toggle,
            text("Selects the full script for new PDF, HTML and Markdown analysis exports. The report dialog lets you change the choice.").size(12).style(text::secondary),
        ].spacing(8)),
    ].spacing(10).into()
}

fn form_group<'a>(
    dialog: &Dialog,
    setting: Setting,
    content: impl Into<Element<'a, Desktop>>,
) -> Element<'a, Desktop> {
    highlight_setting(
        dialog,
        setting,
        container(content).width(Length::Fill).max_width(FORM_WIDTH),
    )
    .into()
}

fn field<'a>(
    label: &'static str,
    enabled: bool,
    input: impl Into<Element<'a, Desktop>>,
) -> Element<'a, Desktop> {
    row![
        text(label).size(13).width(LABEL_WIDTH).style(if enabled {
            text::default
        } else {
            text::secondary
        }),
        container(input).max_width(FIELD_WIDTH),
    ]
    .spacing(COLUMN_GAP)
    .align_y(Alignment::Center)
    .into()
}

fn field_help(copy: &'static str) -> Element<'static, Desktop> {
    container(text(copy).size(11).style(text::secondary))
        .padding(Padding::default().left(LABEL_WIDTH + COLUMN_GAP))
        .max_width(FORM_WIDTH)
        .into()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::super::{Section, WindowSettings, Workspace};
    use super::*;

    struct Scratch(PathBuf);

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn watermark_palette_and_custom_color_edit_only_the_active_settings_draft() {
        use crate::connection_window::custom_color::{Change, Event, Mode};
        use color_picker::{Edit as PaletteEdit, Target};

        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Export));
        let id = workspace.settings.0.as_ref().unwrap().id;
        let palette = |workspace: &mut Workspace, edit| {
            let _ = workspace.update_settings(Message::Palette(id, edit));
        };
        let open = || PaletteEdit::Open(Target::Watermark, None);
        let original = workspace.window_settings.export_branding.watermark_color;
        let blue = Rgb::from_hex(0x0000ff);
        palette(&mut workspace, open());
        palette(&mut workspace, PaletteEdit::Select(Some(blue)));
        assert_eq!(
            workspace
                .settings
                .0
                .as_ref()
                .unwrap()
                .draft
                .preferences
                .export_branding
                .watermark_color,
            original
        );

        let _ = workspace.update_settings(Message::Export(id, Edit::Watermark(true)));
        let _ = workspace.update_settings(Message::Export(id, Edit::WatermarkColor("#123".into())));
        palette(&mut workspace, open());
        palette(&mut workspace, PaletteEdit::Select(Some(blue)));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert_eq!(
            dialog.draft.preferences.export_branding.watermark_color,
            blue
        );
        assert!(
            dialog
                .export
                .valid(&dialog.draft.preferences.export_branding)
        );

        palette(&mut workspace, open());
        palette(&mut workspace, PaletteEdit::Custom);
        let child = workspace.settings_color_for(id).unwrap();
        let _ = workspace.update_settings(Message::Section(id, Section::Video));
        assert_eq!(
            workspace.settings.0.as_ref().unwrap().section,
            Section::Export
        );
        let _ = workspace.update_settings(Message::CustomColor(child, Event::Cancel));
        assert!(workspace.settings_color_for(id).is_none());
        palette(&mut workspace, open());
        palette(&mut workspace, PaletteEdit::Custom);
        let replacement = workspace.settings_color_for(id).unwrap();
        assert_ne!(replacement, child);
        let change = |workspace: &mut Workspace, control, edit| {
            let _ = workspace.update_settings(Message::CustomColor(control, Event::Change(edit)));
        };
        change(&mut workspace, replacement, Change::Mode(Mode::Web));
        change(&mut workspace, child, Change::Hex("#445566".into()));
        change(&mut workspace, replacement, Change::Hex("#12".into()));
        let apply = |workspace: &mut Workspace| {
            let _ = workspace.update_settings(Message::CustomColor(
                replacement,
                Event::Apply { remember: true },
            ));
        };
        apply(&mut workspace);
        assert!(workspace.settings_color_for(id).is_some());
        change(&mut workspace, replacement, Change::Hex("#123456".into()));
        apply(&mut workspace);
        assert!(workspace.settings_color_for(id).is_none());
        assert_eq!(
            workspace
                .settings
                .0
                .as_ref()
                .unwrap()
                .draft
                .preferences
                .export_branding
                .watermark_color,
            Rgb::from_hex(0x123456)
        );
        assert_eq!(
            workspace.window_settings.export_branding.watermark_color,
            original
        );
    }

    #[test]
    fn journal_export_branding_settings_validate_cancel_and_persist() {
        let scratch = Scratch(std::env::temp_dir().canonicalize().unwrap().join(format!(
            "kortty-export-preferences-{}",
            crate::private_files::nonce().unwrap()
        )));
        fs::create_dir(&scratch.0).unwrap();
        let path = scratch.0.join("window-settings.json");
        let mut workspace = Workspace::default();
        workspace.window_settings.save(&path).unwrap();
        let original = fs::read(&path).unwrap();
        let legacy: WindowSettings = serde_json::from_str("{}").unwrap();
        assert!(legacy.export_branding.is_default());
        assert!(!legacy.snippet_analysis_export_include_code);
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Export));
        let id = workspace.settings.0.as_ref().unwrap().id;
        let _ = workspace.update_settings(Message::Export(id, Edit::IncludeScriptByDefault(true)));
        let _ = workspace.update_settings(Message::Export(id, Edit::Watermark(true)));
        let _ = workspace.update_settings(Message::Export(id, Edit::WatermarkColor("#123".into())));
        let _ = workspace.save_settings_to(id, |_| panic!("invalid color reached persistence"));
        assert_eq!(
            workspace.settings.0.as_ref().unwrap().revealed,
            Some(Setting::ExportWatermarkColor)
        );
        let _ = workspace.update_settings(Message::Cancel(id));
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(
            workspace.window_settings.export_branding,
            legacy.export_branding
        );
        assert!(
            !workspace
                .window_settings
                .snippet_analysis_export_include_code
        );

        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Export));
        let id = workspace.settings.0.as_ref().unwrap().id;
        for edit in [
            Edit::Watermark(true),
            Edit::WatermarkColor("#364A71".into()),
            Edit::WatermarkText("Example watermark".into()),
            Edit::FooterText("Example footer".into()),
            Edit::IncludeScriptByDefault(true),
        ] {
            let _ = workspace.update_settings(Message::Export(id, edit));
        }
        let _ = workspace.save_settings_to(id, |preferences| preferences.save(&path));
        assert!(workspace.settings.0.is_none());
        let saved: WindowSettings = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert!(saved.snippet_analysis_export_include_code);
        assert!(
            workspace
                .window_settings
                .snippet_analysis_export_include_code
        );
        assert_eq!(
            saved.export_branding,
            workspace.window_settings.export_branding
        );
        let branding = saved.export_branding.resolve();
        let watermark = branding.watermark.unwrap();
        assert_eq!(watermark.color, [0x36, 0x4a, 0x71]);
        assert_eq!(watermark.brand.text, "Example watermark");
        let footer = branding.footer.unwrap();
        assert_eq!(footer.text, "Example footer");
        assert!(!footer.repository_link);
    }
}
