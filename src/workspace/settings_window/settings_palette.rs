use iced::keyboard::{Key, Modifiers, key::Named};
use iced::{Element, Size, Task, window};

use crate::connection_window::{color_picker, custom_color};
use crate::terminal_theme::Rgb;
use crate::workspace::dialog_placement::escape::on_key_press;

use super::{Desktop, Dialog, DialogKind, Message, Section, Workspace};

pub(super) struct CustomColor {
    pub(super) id: window::Id,
    editor: custom_color::Editor,
}

impl CustomColor {
    pub(super) fn title(&self) -> &'static str {
        match self.editor.target() {
            color_picker::Target::EditorCursor => "Custom Cursor Color",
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
    fn palette_target(&self) -> Option<(color_picker::Target, Rgb, DialogKind)> {
        let settings = &self.draft.preferences;
        match self.section {
            Section::Export if settings.export_branding.watermark_enabled => Some((
                color_picker::Target::Watermark,
                settings.export_branding.watermark_color,
                DialogKind::WatermarkColor,
            )),
            Section::Editor => Some((
                color_picker::Target::EditorCursor,
                settings.editor_caret.color,
                DialogKind::EditorCursorColor,
            )),
            _ => None,
        }
    }

    fn select_color(&mut self, target: color_picker::Target, color: Rgb) {
        match target {
            color_picker::Target::Watermark => self
                .export
                .select_color(&mut self.draft.preferences.export_branding, color),
            color_picker::Target::EditorCursor => {
                self.draft.preferences.editor_caret.color = color;
                self.editor_cursor_color_input = None;
            }
            _ => return,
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
        let Some((target, current, kind)) = dialog.palette_target() else {
            return Task::none();
        };
        let edit = match edit {
            Edit::Open(requested, _) if requested == target => Edit::Open(target, Some(current)),
            Edit::Open(_, _) | Edit::Select(None) => return Task::none(),
            edit => edit,
        };
        if matches!(edit, Edit::Custom) {
            let Some((active, current)) = dialog.palette.begin_custom() else {
                return Task::none();
            };
            if active != target {
                return Task::none();
            }
            let (id, opened) = self.open_owned_placed_dialog(
                owner,
                kind,
                window::Settings {
                    size: Size::new(572.0, 294.0),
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
        if let Some((active, Some(color))) = dialog.palette.update(edit)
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
                dialog.select_color(target, color);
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
