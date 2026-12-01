use std::fmt;
use std::sync::{Arc, Weak};

use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::{button, column, container, pick_list, row, rule, text, text_input};
use iced::{Alignment, Element, Task, font, window};

use crate::connection_window::color_picker;
use crate::editor_window::caret::Shape;
use crate::snippet_analysis::model::{DEFAULT_CONTENT_BYTES, valid_content_limit};
use crate::snippet_analysis::store::{
    DEFAULT_HISTORY_LIMIT, HISTORY_LIMITS, RetentionPreview, Store,
};
use crate::snippet_window::ai_assist::{ALTERNATIVE_COUNTS, DEFAULT_ALTERNATIVE_COUNT};
use crate::snippet_window::appearance::{MAX_FONT_SIZE, Preferences};
use crate::terminal_theme::{Rgb, installed_families, installed_font};
use crate::workspace::SnippetCompletionChord;
use crate::workspace::dialog_design;

use super::{Desktop, Dialog, Message, Setting, highlighted};

const LABEL_WIDTH: f32 = 164.0;
const COLUMN_GAP: f32 = 10.0;

#[derive(Clone, Copy, Debug)]
pub enum Color {
    Foreground,
    Background,
    Cursor,
}

impl Color {
    pub(super) fn from_target(target: color_picker::Target) -> Option<Self> {
        use color_picker::Target;
        match target {
            Target::SnippetForeground => Some(Self::Foreground),
            Target::SnippetBackground => Some(Self::Background),
            Target::SnippetCursor => Some(Self::Cursor),
            _ => None,
        }
    }

    fn target(self) -> color_picker::Target {
        use color_picker::Target;
        match self {
            Self::Foreground => Target::SnippetForeground,
            Self::Background => Target::SnippetBackground,
            Self::Cursor => Target::SnippetCursor,
        }
    }

    fn setting(self) -> Setting {
        match self {
            Self::Foreground => Setting::SnippetForeground,
            Self::Background => Setting::SnippetBackground,
            Self::Cursor => Setting::SnippetCursorColor,
        }
    }
}

#[derive(Clone, Debug)]
pub enum Edit {
    Family(Option<String>),
    Size(String),
    CursorStyle(Option<Shape>),
    LineNumbers(bool),
    WordWrap(bool),
    Color(Color, String),
}

#[derive(Default)]
pub(super) struct Editor {
    size: Option<String>,
    foreground: Option<String>,
    background: Option<String>,
    cursor: Option<String>,
    content_limit: Option<String>,
    history_limit: Option<String>,
    history_preview: Option<HistoryPreview>,
    recording_shortcut: bool,
    shortcut_problem: Option<&'static str>,
}

enum HistoryPreview {
    Counting(Arc<()>),
    Ready(RetentionPreview),
    Unavailable,
}

impl Editor {
    pub(super) fn recording_shortcut(&self) -> bool {
        self.recording_shortcut
    }

    pub(super) fn stop_recording_shortcut(&mut self) {
        self.recording_shortcut = false;
        self.shortcut_problem = None;
    }

    pub(super) fn record_shortcut(&mut self) {
        self.recording_shortcut = true;
        self.shortcut_problem = None;
    }

    pub(super) fn capture_shortcut(
        &mut self,
        saved: &mut Option<SnippetCompletionChord>,
        key: &Key,
        modifiers: Modifiers,
    ) -> bool {
        if !self.recording_shortcut {
            return false;
        }
        match key {
            Key::Named(Named::Escape) => self.stop_recording_shortcut(),
            Key::Named(
                Named::Alt
                | Named::AltGraph
                | Named::Control
                | Named::Shift
                | Named::Meta
                | Named::Super,
            ) => {}
            _ => match SnippetCompletionChord::capture(key, modifiers) {
                Some(chord) => {
                    *saved = Some(chord);
                    self.stop_recording_shortcut();
                }
                None => {
                    self.shortcut_problem = Some("This key cannot be used for snippet completion.")
                }
            },
        }
        true
    }

    pub(super) fn update_content_limit(&mut self, saved: &mut Option<usize>, mut value: String) {
        if value.len() <= 16
            && let Ok(limit) = value.parse::<usize>()
            && valid_content_limit(limit)
        {
            *saved = Some(limit);
            self.content_limit = None;
        } else {
            value.truncate(value.floor_char_boundary(16));
            self.content_limit = Some(value);
        }
    }

    pub(super) fn update_history_limit(
        &mut self,
        saved: &mut Option<u8>,
        mut value: String,
    ) -> Option<u8> {
        if let Some(limit) = value
            .trim()
            .parse()
            .ok()
            .filter(|n| HISTORY_LIMITS.contains(n))
        {
            *saved = Some(limit);
            self.history_limit = None;
            Some(limit)
        } else {
            value.truncate(value.floor_char_boundary(8));
            self.history_limit = Some(value);
            self.history_preview = None;
            None
        }
    }

    pub(super) fn preview_history_limit(
        &mut self,
        id: window::Id,
        initial: u8,
        limit: u8,
    ) -> Task<Desktop> {
        self.history_preview = None;
        if limit >= initial {
            return Task::none();
        }
        let token = Arc::new(());
        let ticket = Arc::downgrade(&token);
        let worker_ticket = ticket.clone();
        self.history_preview = Some(HistoryPreview::Counting(token));
        Task::perform(
            async move {
                if worker_ticket.strong_count() == 0 {
                    return None;
                }
                let (send, receive) = async_channel::bounded(1);
                std::thread::Builder::new()
                    .name("kortty-analysis-retention-preview".into())
                    .spawn(move || {
                        let count = || {
                            let path = crate::snippets::profile_path().ok()?;
                            let store = Store::new(path.parent()?.to_path_buf());
                            let library = crate::snippets::Library::open(path).ok()?;
                            store
                                .preview_retention(&library, limit, || {
                                    worker_ticket.strong_count() != 0
                                })
                                .ok()
                        };
                        if worker_ticket.strong_count() != 0 {
                            let _ = send.send_blocking(count());
                        }
                    })
                    .ok()?;
                receive.recv().await.ok().flatten()
            },
            move |result| {
                Desktop::Settings(Message::SnippetAnalysisHistoryPreview(
                    id,
                    ticket.clone(),
                    result,
                ))
            },
        )
    }

    pub(super) fn finish_history_preview(
        &mut self,
        ticket: Weak<()>,
        result: Option<RetentionPreview>,
    ) {
        if let Some(HistoryPreview::Counting(current)) = &self.history_preview
            && ticket.ptr_eq(&Arc::downgrade(current))
        {
            self.history_preview =
                Some(result.map_or(HistoryPreview::Unavailable, HistoryPreview::Ready));
        }
    }

    fn history_preview_text(&self) -> Option<String> {
        Some(match self.history_preview.as_ref()? {
            HistoryPreview::Counting(_) => "Counting reports affected by this limit…".into(),
            HistoryPreview::Ready(preview) if preview.reports == 0 => {
                "No reports would be removed at this limit.".into()
            }
            HistoryPreview::Ready(preview) => {
                let reports = preview.reports;
                let subjects = preview.subjects;
                let report_label = if reports == 1 { "report" } else { "reports" };
                let subject_label = if subjects == 1 {
                    "snippet or folder"
                } else {
                    "snippets or folders"
                };
                format!(
                    "{reports} saved {report_label} would be removed across {subjects} {subject_label} as their next analyses are saved."
                )
            }
            HistoryPreview::Unavailable => "Could not count affected reports.".into(),
        })
    }

    pub(super) fn update(&mut self, preferences: &mut Preferences, edit: Edit) {
        match edit {
            Edit::Family(family) => {
                if family
                    .as_deref()
                    .is_none_or(|name| installed_font(name).is_some())
                {
                    preferences.font_family = family;
                }
            }
            Edit::Size(mut value) => {
                value.truncate(value.floor_char_boundary(3));
                let size = if value.is_empty() {
                    Some(0)
                } else {
                    value.parse::<u8>().ok()
                };
                if let Some(size) = size.filter(|&size| size <= MAX_FONT_SIZE) {
                    preferences.font_size = size;
                    self.size = None;
                } else {
                    self.size = Some(value);
                }
            }
            Edit::CursorStyle(style) => preferences.cursor_style = style,
            Edit::LineNumbers(enabled) => preferences.line_numbers = Some(enabled),
            Edit::WordWrap(enabled) => preferences.word_wrap = Some(enabled),
            Edit::Color(channel, mut value) => {
                value.truncate(value.floor_char_boundary(12));
                if value.trim().is_empty() {
                    self.select_color(preferences, channel, None);
                } else if let Some(value) = Rgb::parse(&value) {
                    self.select_color(preferences, channel, Some(value));
                } else {
                    *self.color_input(channel) = Some(value);
                }
            }
        }
    }

    fn color_input(&mut self, channel: Color) -> &mut Option<String> {
        match channel {
            Color::Foreground => &mut self.foreground,
            Color::Background => &mut self.background,
            Color::Cursor => &mut self.cursor,
        }
    }

    pub(super) fn select_color(
        &mut self,
        preferences: &mut Preferences,
        channel: Color,
        color: Option<Rgb>,
    ) {
        match channel {
            Color::Foreground => preferences.foreground = color,
            Color::Background => preferences.background = color,
            Color::Cursor => preferences.cursor_color = color,
        }
        *self.color_input(channel) = None;
    }

    pub(super) fn first_problem(&self) -> Option<Setting> {
        [
            (Setting::SnippetFontSize, &self.size),
            (Setting::SnippetForeground, &self.foreground),
            (Setting::SnippetBackground, &self.background),
            (Setting::SnippetCursorColor, &self.cursor),
            (Setting::SnippetAnalysisHistory, &self.history_limit),
            (Setting::SnippetAnalysisContentLimit, &self.content_limit),
        ]
        .into_iter()
        .find_map(|(setting, value)| value.is_some().then_some(setting))
    }
}

#[derive(Clone, PartialEq)]
struct Family(Option<String>);

impl fmt::Display for Family {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0.as_deref().unwrap_or("Inherit terminal font"))
    }
}

#[derive(Clone, Copy, PartialEq)]
struct CursorStyle(Option<Shape>);

impl fmt::Display for CursorStyle {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Some(shape) => fmt::Display::fmt(&shape, formatter),
            None => formatter.write_str("Inherit"),
        }
    }
}

pub(super) fn view(dialog: &Dialog, managed_content_limit: Option<usize>) -> Element<'_, Desktop> {
    let id = dialog.id;
    let preferences = &dialog.draft.preferences.snippet_appearance;
    let editor = &dialog.snippet_appearance;
    let edit = move |edit| Desktop::Settings(Message::SnippetAppearance(id, edit));
    let families = std::iter::once(Family(None))
        .chain(
            installed_families()
                .iter()
                .cloned()
                .map(|name| Family(Some(name))),
        )
        .collect::<Vec<_>>();
    let cursor_styles = std::iter::once(CursorStyle(None))
        .chain(Shape::ALL.map(|shape| CursorStyle(Some(shape))))
        .collect::<Vec<_>>();
    let size = preferences.font_size.to_string();
    let size_edit = move |value| edit(Edit::Size(value));
    let size_input = dialog.reveal_input(
        Setting::SnippetFontSize,
        true,
        text_input("0–72", editor.size.as_deref().unwrap_or(&size)).on_input(size_edit),
    );
    let appearance = dialog.draft.preferences.snippet_editor_appearance();
    let caret = dialog.draft.preferences.snippet_editor_caret();
    let color_row = |channel: Color, color: Option<Rgb>, inherited: Rgb, input: Option<&str>| {
        let setting = channel.setting();
        let value = color.map(|color| color.to_string());
        let current = input.or(value.as_deref()).unwrap_or_default();
        let palette = dialog
            .palette
            .view_with_inheritance(channel.target(), color, Some(inherited), true)
            .map(move |action| Desktop::Settings(Message::Palette(id, action)));
        highlighted(
            dialog,
            setting,
            column![
                row![
                    text(setting.label()).size(13).width(LABEL_WIDTH),
                    row![
                        palette,
                        dialog.reveal_input(
                            setting,
                            true,
                            text_input("Inherit", current)
                                .size(13)
                                .style(dialog_design::form_input)
                                .width(104)
                                .on_input(move |value| edit(Edit::Color(channel, value))),
                        ),
                        button(text("Inherit").size(13))
                            .style(dialog_design::secondary_button)
                            .on_press_maybe(
                                (color.is_some() || input.is_some())
                                    .then(|| edit(Edit::Color(channel, String::new())))
                            ),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .wrap(),
                ]
                .align_y(Alignment::Center)
                .spacing(COLUMN_GAP),
                input.map(|_| text("Enter a color as #RRGGBB.")
                    .size(13)
                    .style(text::danger)),
            ]
            .spacing(4),
        )
    };
    let history_limit = dialog
        .draft
        .preferences
        .snippet_analysis_history_limit
        .unwrap_or(DEFAULT_HISTORY_LIMIT)
        .to_string();
    let history_edit = move |value| Desktop::Settings(Message::SnippetAnalysisHistory(id, value));
    let history_input = dialog.reveal_input(
        Setting::SnippetAnalysisHistory,
        true,
        text_input(
            "1–20",
            editor.history_limit.as_deref().unwrap_or(&history_limit),
        )
        .on_input(history_edit),
    );
    let content_limit = dialog
        .draft
        .preferences
        .snippet_analysis_content_limit
        .unwrap_or(DEFAULT_CONTENT_BYTES)
        .to_string();
    let storage_locked = managed_content_limit == Some(0);
    let displayed_limit = if storage_locked {
        "0"
    } else {
        editor.content_limit.as_deref().unwrap_or(&content_limit)
    };
    column![
        text("Snippet Editor Settings").size(14).font(dialog_design::ui_font(font::Weight::Bold)),
        container(text("Inherited fonts and text colors follow the terminal. Inherited cursor settings follow the File Editor.").size(12).style(text::secondary)).max_width(400),
        highlighted(dialog, Setting::SnippetFontFamily, row![
            text(Setting::SnippetFontFamily.label()).size(13).width(LABEL_WIDTH),
            pick_list(families, Some(Family(preferences.font_family.clone())), move |family| edit(Edit::Family(family.0))).keyboard_navigation(dialog.control_id(Setting::SnippetFontFamily, true))
                .text_size(13).width(200),
        ].align_y(Alignment::Center).spacing(COLUMN_GAP)),
        highlighted(dialog, Setting::SnippetFontSize, column![
            row![
                text(Setting::SnippetFontSize.label()).size(13).width(LABEL_WIDTH),
                dialog_design::number_input(size_input, &size, 0..=i64::from(MAX_FONT_SIZE), 1, Some(size_edit), 54.0),
                text("0 inherits the terminal size").size(12).style(text::secondary),
            ].align_y(Alignment::Center).spacing(COLUMN_GAP).wrap(),
            editor.size.as_ref().map(|_| text("Enter a font size from 0 to 72.").size(13).style(text::danger)),
        ].spacing(4)),
        color_row(Color::Foreground, preferences.foreground, appearance.foreground, editor.foreground.as_deref()),
        color_row(Color::Background, preferences.background, appearance.background, editor.background.as_deref()),
        highlighted(dialog, Setting::SnippetCursorStyle, row![
            text(Setting::SnippetCursorStyle.label()).size(13).width(LABEL_WIDTH),
            pick_list(cursor_styles, Some(CursorStyle(preferences.cursor_style)), move |style| edit(Edit::CursorStyle(style.0))).keyboard_navigation(dialog.control_id(Setting::SnippetCursorStyle, true))
                .text_size(13).width(150),
        ].align_y(Alignment::Center).spacing(COLUMN_GAP)),
        color_row(Color::Cursor, preferences.cursor_color, caret.color, editor.cursor.as_deref()),
        highlighted(dialog, Setting::SnippetCompletionShortcut, column![
            row![
                text(Setting::SnippetCompletionShortcut.label()).size(13).width(LABEL_WIDTH),
                dialog.action(
                    Setting::SnippetCompletionShortcut,
                    button(text(if editor.recording_shortcut {
                        "Press a shortcut…".to_owned()
                    } else {
                        dialog.draft.preferences.snippet_completion_shortcut.unwrap_or_default().to_string()
                    }).size(13))
                        .style(dialog_design::secondary_button)
                        .width(160)
                        .on_press(Desktop::Settings(Message::RecordSnippetCompletionShortcut(id))),
                    Some(Desktop::Settings(Message::RecordSnippetCompletionShortcut(id))),
                    true,
                ),
                button(text("Reset").size(13)).style(dialog_design::secondary_button)
                    .on_press(Desktop::Settings(Message::ResetSnippetCompletionShortcut(id))),
            ].align_y(Alignment::Center).spacing(COLUMN_GAP).wrap(),
            editor.shortcut_problem.map(|problem| text(problem).size(13).style(text::danger)),
        ].spacing(4)),
        highlighted(dialog, Setting::SnippetAnalysisHistory, column![
            row![
                text(Setting::SnippetAnalysisHistory.label()).size(13).width(LABEL_WIDTH),
                dialog_design::number_input(
                    history_input,
                    &history_limit,
                    i64::from(*HISTORY_LIMITS.start())..=i64::from(*HISTORY_LIMITS.end()),
                    1,
                    Some(history_edit),
                    64.0,
                ),
            ].align_y(Alignment::Center).spacing(COLUMN_GAP),
            editor.history_limit.as_ref().map(|_| text("Enter an analysis history limit from 1 to 20.").size(13).style(text::danger)),
            text("The limit applies when a new report is saved. Pinned reports and records needed for recovery are kept.").size(13),
            editor.history_preview_text().map(|preview| text(preview).size(13)),
        ].spacing(4)),
        highlighted(dialog, Setting::SnippetAnalysisContentLimit, column![
            row![
                text(Setting::SnippetAnalysisContentLimit.label()).size(13).width(LABEL_WIDTH),
                dialog.reveal_input(
                    Setting::SnippetAnalysisContentLimit,
                    !storage_locked,
                    text_input("1048576", displayed_limit)
                        .size(13).style(dialog_design::form_input)
                        .on_input_maybe((!storage_locked).then_some(move |value| {
                            Desktop::Settings(Message::SnippetAnalysisContentLimit(id, value))
                        }))
                        .width(130),
                ),
            ].align_y(Alignment::Center).spacing(COLUMN_GAP),
            text("Use 0 to omit new source text, or enter 262144 to 5242880 bytes. Lowering your limit preserves earlier source snapshots.").size(13),
            managed_content_limit.map(|limit| text(if limit == 0 {
                "Managed policy disables source storage.".to_owned()
            } else {
                format!("Managed policy permits up to {limit} bytes per field.")
            }).size(13)),
            editor.content_limit.as_ref().map(|_| text("Enter 0 or a size from 262144 to 5242880 bytes.").size(13).style(text::danger)),
        ].spacing(4)),
        container(rule::horizontal(1)).max_width(500),
        highlighted(dialog, Setting::SnippetVersionHistory, row![
            text(Setting::SnippetVersionHistory.label()).size(13).width(LABEL_WIDTH),
            pick_list(
                crate::snippets::history::LIMITS.collect::<Vec<_>>(),
                Some(dialog.draft.preferences.snippet_history_limit.unwrap_or(crate::snippets::history::DEFAULT_LIMIT)),
                move |limit| Desktop::Settings(Message::SnippetVersionHistory(id, limit)),
            ).keyboard_navigation(dialog.control_id(Setting::SnippetVersionHistory, true)),
        ].align_y(Alignment::Center).spacing(COLUMN_GAP)),
        highlighted(dialog, Setting::SnippetAlternativeCount, row![
            text(Setting::SnippetAlternativeCount.label()).size(13).width(LABEL_WIDTH),
            pick_list(
                ALTERNATIVE_COUNTS.collect::<Vec<_>>(),
                Some(dialog.draft.preferences.snippet_alternative_count.unwrap_or(DEFAULT_ALTERNATIVE_COUNT)),
                move |count| Desktop::Settings(Message::SnippetAlternativeCount(id, count)),
            ).keyboard_navigation(dialog.control_id(Setting::SnippetAlternativeCount, true)),
        ].align_y(Alignment::Center).spacing(COLUMN_GAP)),
        highlighted(dialog, Setting::SnippetLineNumbers,
            dialog.toggle(Setting::SnippetLineNumbers, preferences.line_numbers.unwrap_or_default(), move |enabled| edit(Edit::LineNumbers(enabled))),
        ),
        highlighted(dialog, Setting::SnippetWordWrap,
            dialog.toggle(Setting::SnippetWordWrap, preferences.word_wrap.unwrap_or(true), move |enabled| edit(Edit::WordWrap(enabled))),
        ),
        text("Preview").size(16),
        container(text("AaBbCcDdEe 0123456789")
            .font(appearance.font)
            .size(f32::from(appearance.size))
            .color(appearance.foreground.color()))
            .padding(12)
            .style(move |_| container::Style::default().background(appearance.background.color())),
        highlighted(dialog, Setting::SnippetAiAdditionalInstructions,
            dialog.toggle(Setting::SnippetAiAdditionalInstructions, dialog.draft.preferences.snippet_ai_additional_instructions(), move |enabled| Desktop::Settings(Message::SnippetAiAdditionalInstructions(id, enabled)))
        ),
    ].spacing(10).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection_window::color_picker::{Edit as PaletteEdit, Target};
    use crate::connection_window::custom_color::{Change, Event, Mode};
    use crate::workspace::settings_window::{Section, WindowSettings, Workspace};

    #[test]
    fn invalid_history_spinner_value_recovers_in_the_snippet_editor() {
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::SnippetEditor));
        let id = workspace.settings.for_owner(owner).unwrap();
        let edit = |value: &str| Message::SnippetAnalysisHistory(id, value.into());

        let _ = workspace.update_settings(edit("3"));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert_eq!(
            dialog.draft.preferences.snippet_analysis_history_limit,
            Some(3)
        );
        assert!(dialog.snippet_appearance.history_preview_text().is_some());

        let _ = workspace.update_settings(edit("21"));
        let _ = workspace.update_settings(Message::Section(id, Section::Editor));
        let _ = workspace.save_settings_to(id, |_| panic!("Invalid history limit reached Save"));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert_eq!(dialog.section, Section::SnippetEditor);
        assert_eq!(dialog.revealed, Some(Setting::SnippetAnalysisHistory));
        assert_eq!(
            dialog.draft.preferences.snippet_analysis_history_limit,
            Some(3)
        );
        assert!(dialog.snippet_appearance.history_preview_text().is_none());
        assert_eq!(
            workspace.window_settings.snippet_analysis_history_limit,
            None
        );

        let _ = workspace.update_settings(edit("9"));
        let mut saved = Vec::new();
        let _ = workspace.save_settings_to(id, |settings| {
            saved = serde_json::to_vec(settings)?;
            Ok(())
        });
        let saved: WindowSettings = serde_json::from_slice(&saved).unwrap();
        assert_eq!(saved.snippet_analysis_history_limit, Some(9));
        assert!(workspace.settings.title(id).is_none());
    }

    #[test]
    fn snippet_palettes_keep_each_channel_and_its_inheritance_in_the_draft() {
        let mut workspace = Workspace::default();
        let inherited_cursor = Rgb::from_hex(0x1254a2);
        workspace.window_settings.editor_caret.color = inherited_cursor;
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::SnippetEditor));
        let id = workspace.settings.for_owner(owner).unwrap();
        let open = |target| Message::Palette(id, PaletteEdit::Open(target, None));
        let select = |value| Message::Palette(id, PaletteEdit::Select(value));
        let foreground = Rgb::from_hex(0x00ff00);
        let background = Rgb::from_hex(0x000080);
        let custom = Rgb::from_hex(0x124578);

        let _ = workspace.update_settings(open(Target::SnippetForeground));
        let _ = workspace.update_settings(select(Some(foreground)));
        let _ = workspace.update_settings(open(Target::SnippetBackground));
        let _ = workspace.update_settings(select(Some(background)));
        let _ = workspace.update_settings(open(Target::SnippetCursor));
        let _ = workspace.update_settings(Message::Palette(id, PaletteEdit::Custom));
        let child = workspace.settings_color_for(id).unwrap();
        let change = |edit| Message::CustomColor(child, Event::Change(edit));
        let _ = workspace.update_settings(change(Change::Mode(Mode::Web)));
        let _ = workspace.update_settings(change(Change::Hex("#124578".into())));
        let _ =
            workspace.update_settings(Message::CustomColor(child, Event::Apply { remember: true }));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert_eq!(
            dialog.draft.preferences.snippet_appearance.foreground,
            Some(foreground)
        );
        assert_eq!(
            dialog.draft.preferences.snippet_appearance.background,
            Some(background)
        );
        assert_eq!(
            dialog.draft.preferences.snippet_editor_caret().color,
            custom
        );

        let _ = workspace.update_settings(Message::SnippetAppearance(
            id,
            Edit::Color(Color::Cursor, "#12".into()),
        ));
        let _ = workspace.update_settings(open(Target::SnippetCursor));
        let _ = workspace.update_settings(select(None));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert_eq!(
            dialog.draft.preferences.snippet_appearance.cursor_color,
            None
        );
        assert_eq!(
            dialog.draft.preferences.snippet_editor_caret().color,
            inherited_cursor
        );
        assert!(dialog.snippet_appearance.first_problem().is_none());
        let _ = workspace.update_settings(Message::Cancel(id));
        assert_eq!(
            workspace.window_settings.snippet_appearance,
            Preferences::default()
        );
        assert_eq!(
            workspace.window_settings.editor_caret.color,
            inherited_cursor
        );
    }

    #[test]
    fn source_limit_rejects_out_of_range_input_and_keeps_explicit_zero() {
        let mut editor = Editor::default();
        let mut limit = None;
        for input in ["1", "5242881", "00000000000000001"] {
            editor.update_content_limit(&mut limit, input.into());
            assert_eq!(limit, None);
            assert_eq!(
                editor.first_problem(),
                Some(Setting::SnippetAnalysisContentLimit)
            );
        }
        editor.update_content_limit(&mut limit, "262145".into());
        assert_eq!(limit, Some(262145));
        assert!(editor.first_problem().is_none());
        editor.update_content_limit(&mut limit, "0".into());
        assert_eq!(limit, Some(0));
        assert!(editor.first_problem().is_none());
    }

    #[test]
    fn a_superseded_history_preview_cannot_change_the_visible_count() {
        let id = window::Id::unique();
        let mut editor = Editor::default();
        let _ = editor.preview_history_limit(id, DEFAULT_HISTORY_LIMIT, 4);
        let Some(HistoryPreview::Counting(first)) = &editor.history_preview else {
            panic!("expected the first estimate");
        };
        let first = Arc::downgrade(first);
        let _ = editor.preview_history_limit(id, DEFAULT_HISTORY_LIMIT, 3);
        let Some(HistoryPreview::Counting(second)) = &editor.history_preview else {
            panic!("expected a replacement estimate");
        };
        let second = Arc::downgrade(second);
        assert_eq!(first.strong_count(), 0);
        editor.finish_history_preview(first, Some(RetentionPreview::default()));
        assert!(matches!(
            editor.history_preview,
            Some(HistoryPreview::Counting(_))
        ));
        editor.finish_history_preview(
            second,
            Some(RetentionPreview {
                reports: 3,
                subjects: 2,
            }),
        );
        assert!(
            editor
                .history_preview_text()
                .unwrap()
                .contains("3 saved reports")
        );
        let _ = editor.preview_history_limit(id, DEFAULT_HISTORY_LIMIT, DEFAULT_HISTORY_LIMIT);
        assert!(editor.history_preview_text().is_none());
    }
}
