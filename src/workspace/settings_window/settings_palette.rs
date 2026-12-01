use iced::keyboard::{Key, Modifiers, key::Named};
use iced::{Element, Size, Task, window};

use crate::connection_window::color_picker::TerminalColor;
use crate::connection_window::{color_picker, custom_color};
use crate::terminal_theme::Rgb;
use crate::workspace::dialog_placement::escape::on_key_press;

use super::{Desktop, Dialog, DialogKind, Message, Section, Workspace, snippet_editor_settings};

pub(super) struct CustomColor {
    pub(super) id: window::Id,
    editor: custom_color::Editor,
}

impl CustomColor {
    pub(super) fn title(&self) -> &'static str {
        match self.editor.target() {
            color_picker::Target::EditorCursor
            | color_picker::Target::SnippetCursor
            | color_picker::Target::Terminal(TerminalColor::Cursor) => "Custom Cursor Color",
            color_picker::Target::SnippetForeground
            | color_picker::Target::Terminal(TerminalColor::Foreground) => {
                "Custom Foreground Color"
            }
            color_picker::Target::SnippetBackground
            | color_picker::Target::Terminal(TerminalColor::Background) => {
                "Custom Background Color"
            }
            color_picker::Target::Terminal(TerminalColor::Selection) => "Custom Selection Color",
            color_picker::Target::Terminal(TerminalColor::Ansi(_)) => "Custom ANSI Color",
            _ => "Custom Watermark Color",
        }
    }

    pub(super) fn view(&self) -> Element<'_, Desktop> {
        let id = self.id;
        on_key_press(self.editor.view(), |key, modifiers| match key {
            Key::Named(Named::Escape) if modifiers.is_empty() => Some(custom_color::Event::Cancel),
            Key::Named(Named::Tab) if (modifiers - Modifiers::SHIFT).is_empty() => {
                Some(custom_color::Event::Traverse(modifiers.shift()))
            }
            _ => None,
        })
        .map(move |action| Desktop::Settings(Message::CustomColor(id, action)))
    }
}

impl Dialog {
    fn palette_target(&self, target: color_picker::Target) -> Option<(Rgb, DialogKind)> {
        use color_picker::Target;
        let settings = &self.draft.preferences;
        match (self.section, target) {
            (Section::Export, Target::Watermark) if settings.export_branding.watermark_enabled => {
                Some((
                    settings.export_branding.watermark_color,
                    DialogKind::WatermarkColor,
                ))
            }
            (Section::Editor, Target::EditorCursor) => {
                Some((settings.editor_caret.color, DialogKind::EditorCursorColor))
            }
            (Section::SnippetEditor, Target::SnippetForeground) => Some((
                settings.snippet_editor_appearance().foreground,
                DialogKind::SnippetColor,
            )),
            (Section::SnippetEditor, Target::SnippetBackground) => Some((
                settings.snippet_editor_appearance().background,
                DialogKind::SnippetColor,
            )),
            (Section::SnippetEditor, Target::SnippetCursor) => Some((
                settings.snippet_editor_caret().color,
                DialogKind::SnippetColor,
            )),
            (Section::Colors, Target::Terminal(channel)) => channel
                .palette_color(settings)
                .map(|color| (color, DialogKind::TerminalColor)),
            _ => None,
        }
    }

    fn select_color(&mut self, target: color_picker::Target, color: Option<Rgb>) {
        use color_picker::Target;
        match (target, color) {
            (Target::Watermark, Some(color)) => self
                .export
                .select_color(&mut self.draft.preferences.export_branding, color),
            (Target::EditorCursor, Some(color)) => {
                self.draft.preferences.editor_caret.color = color;
                self.editor_cursor_color_input = None;
            }
            (Target::Terminal(channel), Some(color)) => {
                self.colors
                    .select_color(&mut self.draft.preferences, channel, color);
            }
            _ => {
                let Some(channel) = snippet_editor_settings::Color::from_target(target) else {
                    return;
                };
                self.snippet_appearance.select_color(
                    &mut self.draft.preferences.snippet_appearance,
                    channel,
                    color,
                );
            }
        }
        self.problem = None;
    }

    pub(super) fn dismiss_palette(&mut self) -> Option<Task<Desktop>> {
        self.palette.is_open().then(|| {
            let focus = self.palette.focus(&color_picker::Edit::Close);
            self.palette.close();
            focus
        })
    }
}

impl Workspace {
    pub(super) fn settings_color_for(&self, owner: window::Id) -> Option<window::Id> {
        let dialog = self
            .settings
            .0
            .as_ref()
            .filter(|dialog| dialog.id == owner)?;
        Some(dialog.custom_color.as_ref()?.id)
    }

    pub(super) fn update_settings_palette(
        &mut self,
        owner: window::Id,
        edit: color_picker::Edit,
    ) -> Task<Desktop> {
        use color_picker::Edit;
        let Some(dialog) = self.settings.dialog_mut(owner) else {
            return Task::none();
        };
        let target = match edit {
            Edit::Open(target, _) => Some(target),
            _ => dialog.palette.active_target(),
        };
        let Some(target) = target else {
            return Task::none();
        };
        let Some((current, kind)) = dialog.palette_target(target) else {
            return Task::none();
        };
        let edit = match edit {
            Edit::Open(_, _) => Edit::Open(target, Some(current)),
            Edit::Select(None) if !target.can_inherit() => return Task::none(),
            edit => edit,
        };
        if matches!(edit, Edit::Custom) {
            let Some((active, current)) = dialog.palette.begin_custom() else {
                return Task::none();
            };
            if active != target {
                return Task::none();
            }
            let size = Size::new(572.0, 294.0);
            let (id, opened) = self.open_owned_placed_dialog(
                owner,
                kind,
                window::Settings {
                    size,
                    min_size: Some(size),
                    resizable: false,
                    exit_on_close_request: false,
                    ..window::Settings::default()
                },
                None,
            );
            if let Some(dialog) = self.settings.dialog_mut(owner) {
                dialog.custom_color = Some(CustomColor {
                    id,
                    editor: custom_color::Editor::new(target, current),
                });
            }
            return opened;
        }
        let focus = dialog.palette.focus(&edit);
        if let Some((active, color)) = dialog.palette.update(edit)
            && active == target
        {
            dialog.select_color(target, color);
        }
        focus
    }

    pub(super) fn update_settings_custom_color(
        &mut self,
        id: window::Id,
        event: custom_color::Event,
    ) -> Task<Desktop> {
        use custom_color::Event;
        let Some(dialog) = self.settings.0.as_mut() else {
            return Task::none();
        };
        let Some(prompt) = dialog
            .custom_color
            .as_mut()
            .filter(|prompt| prompt.id == id)
        else {
            return Task::none();
        };
        match event {
            Event::Focus => return window::gain_focus(id),
            Event::Traverse(backwards) => return prompt.editor.traverse(backwards),
            Event::Change(edit) => {
                prompt.editor.update(edit);
                return Task::none();
            }
            Event::Apply { remember } => {
                let Some(color) = prompt.editor.color() else {
                    return Task::none();
                };
                let target = prompt.editor.target();
                if remember {
                    dialog.palette.save_custom(target, color);
                }
                dialog.select_color(target, Some(color));
            }
            Event::Cancel => {}
        }
        self.close_settings_color(id).unwrap_or_else(Task::none)
    }

    pub(super) fn close_settings_color(&mut self, id: window::Id) -> Option<Task<Desktop>> {
        let dialog = self.settings.0.as_mut()?;
        let prompt = dialog
            .custom_color
            .as_ref()
            .filter(|prompt| prompt.id == id)?;
        let focus = dialog.palette.focus_trigger(prompt.editor.target());
        dialog.custom_color = None;
        let owner = dialog.id;
        Some(self.close_placed_dialog_and_focus(id, owner).chain(focus))
    }
}
