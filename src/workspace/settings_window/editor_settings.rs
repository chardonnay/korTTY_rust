use iced::widget::{button, column, container, pick_list, row, text, text_input};
use iced::{Alignment, Element, font};

use crate::connection_window::color_picker;
use crate::editor_window::caret::{Preferences, Shape};
use crate::terminal_theme::Rgb;
use crate::workspace::dialog_design;

use super::{Desktop, Dialog, Message, Setting, highlighted};

const LABEL_WIDTH: f32 = 90.0;

#[derive(Clone, Debug)]
pub enum Edit {
    Shape(Shape),
    Color(String),
    ResetColor,
}

pub(super) fn update(dialog: &mut Dialog, edit: Edit) {
    let preferences = &mut dialog.draft.preferences.editor_caret;
    match edit {
        Edit::Shape(shape) => preferences.shape = shape,
        Edit::Color(mut value) => {
            value.truncate(value.floor_char_boundary(12));
            if let Some(color) = Rgb::parse(&value) {
                preferences.color = color;
                dialog.editor_cursor_color_input = None;
            } else {
                dialog.editor_cursor_color_input = Some(value);
            }
        }
        Edit::ResetColor => {
            preferences.color = Preferences::default().color;
            dialog.editor_cursor_color_input = None;
        }
    }
}

pub(super) fn view(dialog: &Dialog, ui_scale: f32) -> Element<'_, Desktop> {
    let id = dialog.id;
    let edit = move |edit| Desktop::Settings(Message::EditorCaret(id, edit));
    let preferences = dialog.draft.preferences.editor_caret;
    let color = preferences.color.to_string();
    let input = dialog.editor_cursor_color_input.as_deref();
    let label_width = LABEL_WIDTH * ui_scale.max(1.0);
    let palette = dialog
        .palette
        .view(
            color_picker::Target::EditorCursor,
            Some(preferences.color),
            true,
        )
        .map(move |action| Desktop::Settings(Message::Palette(id, action)));
    column![
        text("Editor Settings").size(14).font(dialog_design::ui_font(font::Weight::Bold)),
        container(text("The File Editor uses the terminal font and colors from the Font and Colors tabs.").size(12).style(text::secondary)).max_width(400),
        highlighted(dialog, Setting::EditorCursorStyle, row![
            text(Setting::EditorCursorStyle.label()).size(13).width(label_width),
            pick_list(Shape::ALL, Some(preferences.shape), move |shape| edit(Edit::Shape(shape)))
                .keyboard_navigation(dialog.control_id(Setting::EditorCursorStyle, true))
                .text_size(13)
                .width(150),
        ].spacing(10).align_y(Alignment::Center)),
        highlighted(dialog, Setting::EditorCursorColor, column![
            row![
                text(Setting::EditorCursorColor.label()).size(13).width(label_width),
                row![
                    palette,
                    dialog.reveal_input(
                        Setting::EditorCursorColor,
                        true,
                        text_input("#RRGGBB", input.unwrap_or(&color))
                            .size(13).style(dialog_design::form_input).width(104)
                            .on_input(move |value| edit(Edit::Color(value))),
                    ),
                    button(text("Reset color").size(13))
                        .style(dialog_design::secondary_button)
                        .on_press_maybe((input.is_some() || preferences.color != Preferences::default().color)
                            .then_some(edit(Edit::ResetColor))),
                ].spacing(8).align_y(Alignment::Center).wrap(),
            ].spacing(10).align_y(Alignment::Center),
            input.map(|_| text("Enter a color as #RRGGBB.").size(13).style(text::danger)),
        ].spacing(4)),
        container(text("Block fills the character cell. Line is vertical. Underscore sits below the character.").size(12).style(text::secondary)).max_width(400),
    ].spacing(10).into()
}

#[cfg(test)]
mod tests {
    use crate::connection_window::color_picker::{Edit as PaletteEdit, Target};
    use crate::connection_window::custom_color::{Change, Event, Mode};
    use crate::workspace::settings_window::{Section, Workspace};

    use super::*;

    #[test]
    fn editor_palette_and_custom_colors_stay_in_the_editor_draft() {
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Editor));
        let id = workspace.settings.for_owner(owner).unwrap();
        let open = |target| Message::Palette(id, PaletteEdit::Open(target, None));
        let select = |color| Message::Palette(id, PaletteEdit::Select(Some(color)));
        let blue = Rgb::from_hex(0x0000ff);

        let _ = workspace.update_settings(open(Target::Watermark));
        let _ = workspace.update_settings(select(blue));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert_eq!(
            dialog.draft.preferences.editor_caret,
            Preferences::default()
        );

        let _ = workspace.update_settings(Message::EditorCaret(id, Edit::Color("#123".into())));
        let _ = workspace.update_settings(open(Target::EditorCursor));
        let _ = workspace.update_settings(Message::Escape(id));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert!(!dialog.palette.is_open());
        assert_eq!(dialog.editor_cursor_color_input.as_deref(), Some("#123"));

        let _ = workspace.update_settings(open(Target::EditorCursor));
        let _ = workspace.update_settings(select(blue));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert_eq!(dialog.draft.preferences.editor_caret.color, blue);
        assert!(dialog.editor_cursor_color_input.is_none());

        let _ = workspace.update_settings(open(Target::EditorCursor));
        let _ = workspace.update_settings(Message::Palette(id, PaletteEdit::Custom));
        let child = workspace.settings_color_for(id).unwrap();
        assert_eq!(workspace.settings.title(child), Some("Custom Cursor Color"));
        let _ = workspace.update_settings(Message::Section(id, Section::Export));
        let _ = workspace.update_settings(Message::CustomColor(
            child,
            Event::Change(Change::Mode(Mode::Web)),
        ));
        let _ = workspace.update_settings(Message::CustomColor(
            child,
            Event::Change(Change::Hex("#234567".into())),
        ));
        let _ =
            workspace.update_settings(Message::CustomColor(child, Event::Apply { remember: true }));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert_eq!(dialog.section, Section::Editor);
        assert_eq!(
            dialog.draft.preferences.editor_caret.color,
            Rgb::from_hex(0x234567)
        );
        assert_eq!(
            dialog.draft.preferences.export_branding,
            workspace.window_settings.export_branding
        );
        assert!(workspace.settings_color_for(id).is_none());

        let _ = workspace.update_settings(Message::Cancel(id));
        assert_eq!(
            workspace.window_settings.editor_caret,
            Preferences::default()
        );
    }
}
