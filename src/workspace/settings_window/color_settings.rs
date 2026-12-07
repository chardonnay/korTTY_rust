use std::fmt;

use iced::widget::{checkbox, column, container, pick_list, row, rule, text, text_input};
use iced::{Alignment, Element};
use kortty_terminal::Palette;

use crate::connection_window::color_picker::{AnsiSlot, Target};
use crate::terminal_theme::{Id, Rgb, Scheme};
use crate::workspace::dialog_design;

use super::{Desktop, Dialog, Message, Setting, WindowSettings, highlighted};

pub(super) use crate::connection_window::color_picker::TerminalColor as Channel;

const LABEL_WIDTH: f32 = 82.0;
const COLUMN_GAP: f32 = 10.0;

#[derive(Clone, Debug)]
pub enum Edit {
    Profile(Option<Id>),
    Rgb(Channel, String),
    CursorBlink(bool),
    EnableSgr(bool),
}

#[derive(Default)]
pub(super) struct Editor {
    fields: [Option<String>; Channel::COUNT],
}

#[derive(Clone, PartialEq)]
struct Profile {
    id: Option<Id>,
    name: String,
}

impl fmt::Display for Profile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.name)
    }
}

impl Channel {
    fn editable(self, preferences: &WindowSettings) -> bool {
        match self {
            Self::Foreground | Self::Background | Self::Cursor => {
                preferences.themes.selected().is_none()
            }
            Self::Selection => true,
            Self::Ansi(_) => preferences.colors.sgr_enabled,
        }
    }

    pub(super) fn palette_color(self, preferences: &WindowSettings) -> Option<Rgb> {
        if !self.editable(preferences) {
            return None;
        }
        let appearance = preferences.terminal_appearance();
        Some(match self {
            Self::Foreground => appearance.foreground,
            Self::Background => appearance.background,
            Self::Cursor => appearance.cursor,
            Self::Selection => preferences.colors.selection,
            Self::Ansi(slot) => Rgb::from_bytes(appearance.palette.rgb(slot.index())),
        })
    }

    fn set_color(self, preferences: &mut WindowSettings, color: Rgb) {
        let colors = &mut preferences.colors;
        let defaults = Scheme::default();
        let (target, builtin) = match self {
            Self::Foreground => (&mut colors.foreground, defaults.foreground),
            Self::Background => (&mut colors.background, defaults.background),
            Self::Cursor => (&mut colors.cursor, defaults.cursor),
            Self::Ansi(slot) => (
                &mut colors.ansi[usize::from(slot.index())],
                Rgb::from_bytes(Palette::default().rgb(slot.index())),
            ),
            Self::Selection => {
                colors.selection = color;
                return;
            }
        };
        *target = (color != builtin).then_some(color);
    }
}

impl Editor {
    pub(super) fn first_invalid(&self) -> Option<Channel> {
        self.fields
            .iter()
            .position(|value| {
                value
                    .as_deref()
                    .is_some_and(|text| Rgb::parse(text).is_none())
            })
            .and_then(Channel::from_index)
    }

    pub(super) fn profile_changed(&mut self) {
        self.fields[..3].fill(None);
    }

    pub(super) fn select_color(
        &mut self,
        preferences: &mut WindowSettings,
        channel: Channel,
        color: Rgb,
    ) {
        if channel.editable(preferences) {
            channel.set_color(preferences, color);
            self.fields[channel.index()] = None;
        }
    }

    pub(super) fn update(&mut self, preferences: &mut WindowSettings, message: Edit) {
        match message {
            Edit::Profile(id) if id != preferences.themes.selected() => {
                let blink = preferences.terminal_appearance().cursor_blink;
                preferences.themes.select(id);
                if preferences.themes.selected() != id {
                    return;
                }
                preferences.colors.cursor_blink = Some(blink);
                if preferences.themes.apply_font
                    && let Some(scheme) = preferences.themes.appearance()
                {
                    preferences.terminal_font = scheme.font_size;
                    preferences.set_terminal_font_family(scheme.family.label().into());
                }
                self.profile_changed();
            }
            Edit::CursorBlink(enabled) => preferences.colors.cursor_blink = Some(enabled),
            Edit::EnableSgr(enabled) => {
                preferences.colors.sgr_enabled = enabled;
                if !enabled {
                    self.fields[4..].fill(None);
                }
            }
            Edit::Rgb(channel, mut value) if channel.editable(preferences) => {
                value.truncate(value.floor_char_boundary(12));
                if let Some(color) = Rgb::parse(&value) {
                    channel.set_color(preferences, color);
                }
                self.fields[channel.index()] = Some(value);
            }
            _ => {}
        }
    }
}

pub(super) fn view(dialog: &Dialog) -> Element<'_, Desktop> {
    let preferences = &dialog.draft.preferences;
    let appearance = preferences.terminal_appearance();
    let colors = &preferences.colors;
    let editor = &dialog.colors;
    let selected = preferences.themes.selected();
    let send = move |edit| Desktop::Settings(Message::Color(dialog.id, edit));
    let pick = move |channel, color, enabled| {
        dialog
            .palette
            .view(Target::Terminal(channel), Some(color), enabled)
            .map(move |action| Desktop::Settings(Message::Palette(dialog.id, action)))
    };
    let profiles = std::iter::once(Profile {
        id: None,
        name: "Custom (no profile)".into(),
    })
    .chain(preferences.themes.iter().map(|theme| Profile {
        id: Some(theme.id),
        name: theme.name.into(),
    }))
    .collect::<Vec<_>>();
    let profile = profiles
        .iter()
        .find(|profile| profile.id == selected)
        .cloned();
    let focused = editor.first_invalid().unwrap_or(if selected.is_none() {
        Channel::Foreground
    } else {
        Channel::Selection
    });
    let label = |value| text(value).size(13).width(LABEL_WIDTH);
    let color_row = |name, channel: Channel, color: Rgb| {
        let editable = channel.editable(preferences);
        let value = color.to_string();
        let raw = editor.fields[channel.index()].as_deref().unwrap_or(&value);
        let input = dialog.reveal_input(
            Setting::Colors,
            channel == focused && editable,
            text_input("#RRGGBB", raw)
                .size(13)
                .style(dialog_design::form_input)
                .width(104)
                .on_input_maybe(editable.then_some(move |value| send(Edit::Rgb(channel, value)))),
        );
        row![label(name), pick(channel, color, editable), input]
            .spacing(COLUMN_GAP)
            .align_y(Alignment::Center)
            .wrap()
    };
    let palette_row = |name, offset| {
        let swatches = (offset..offset + 8).filter_map(|index| {
            let channel = Channel::Ansi(AnsiSlot::new(index)?);
            let color = Rgb::from_bytes(appearance.palette.rgb(index));
            Some(pick(channel, color, colors.sgr_enabled))
        });
        row![label(name), row(swatches).spacing(5).wrap()]
            .spacing(COLUMN_GAP)
            .align_y(Alignment::Center)
    };
    let toggle = |setting: Setting, checked, change: fn(bool) -> Edit| {
        highlighted(
            dialog,
            setting,
            dialog.action(
                setting,
                checkbox(checked)
                    .label(setting.label())
                    .text_size(13)
                    .style(dialog_design::form_checkbox)
                    .on_toggle(move |enabled| send(change(enabled))),
                Some(send(change(!checked))),
                false,
            ),
        )
    };
    column![
        highlighted(
            dialog,
            Setting::TerminalColorProfile,
            row![
                label(Setting::TerminalColorProfile.label()),
                pick_list(profiles, profile, move |profile| send(Edit::Profile(
                    profile.id
                )))
                .keyboard_navigation(dialog.control_id(Setting::TerminalColorProfile, true))
                .text_size(13)
                .width(240),
            ]
            .spacing(COLUMN_GAP)
            .align_y(Alignment::Center),
        ),
        color_row("Text color", Channel::Foreground, appearance.foreground),
        color_row("Background", Channel::Background, appearance.background),
        color_row("Cursor", Channel::Cursor, appearance.cursor),
        selected.map(|_| {
            text("The selected profile supplies the text, background and cursor colors.")
                .size(12)
                .style(text::secondary)
        }),
        toggle(
            Setting::TerminalCursorBlink,
            appearance.cursor_blink,
            Edit::CursorBlink
        ),
        color_row("Selection", Channel::Selection, colors.selection),
        toggle(
            Setting::TerminalSgrColors,
            colors.sgr_enabled,
            Edit::EnableSgr
        ),
        container(rule::horizontal(1)).max_width(435),
        text("ANSI Colors").size(13),
        palette_row("Normal", 0),
        palette_row("Bright", 8),
    ]
    .spacing(10)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection_window::color_picker::Edit as PaletteEdit;
    use crate::connection_window::custom_color::{Change, Event, Mode};
    use crate::terminal_theme::Preset;
    use crate::workspace::{Workspace, settings_window::Section};

    #[test]
    fn terminal_palette_respects_profile_and_sgr_drafts_and_keeps_ansi_slots_separate() {
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Colors));
        let id = workspace.settings.for_owner(owner).unwrap();
        let open =
            |channel| Message::Palette(id, PaletteEdit::Open(Target::Terminal(channel), None));
        let select = |color| Message::Palette(id, PaletteEdit::Select(Some(color)));
        let foreground = Rgb::from_hex(0x001122);
        let palette_red = Rgb::from_hex(0x00ffff);
        let custom_red = Rgb::from_hex(0x13579b);
        let red = Channel::Ansi(AnsiSlot::new(1).unwrap());
        let bright_red = Channel::Ansi(AnsiSlot::new(9).unwrap());

        let _ = workspace.update_settings(Message::Color(
            id,
            Edit::Rgb(Channel::Foreground, "#12".into()),
        ));
        let _ = workspace.update_settings(open(Channel::Foreground));
        let _ = workspace.update_settings(select(foreground));
        let _ = workspace.update_settings(open(red));
        let _ = workspace.update_settings(select(palette_red));
        let _ = workspace.update_settings(open(bright_red));
        let _ = workspace.update_settings(Message::Palette(id, PaletteEdit::Custom));
        let child = workspace.settings_color_for(id).unwrap();
        let edit = |change| Message::CustomColor(child, Event::Change(change));
        let _ = workspace.update_settings(edit(Change::Mode(Mode::Web)));
        let _ = workspace.update_settings(edit(Change::Hex("#13579B".into())));
        let _ = workspace.update_settings(Message::CustomColor(
            child,
            Event::Apply { remember: false },
        ));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert!(dialog.colors.first_invalid().is_none());
        assert_eq!(dialog.draft.preferences.colors.foreground, Some(foreground));
        assert_eq!(dialog.draft.preferences.colors.ansi[1], Some(palette_red));
        assert_eq!(dialog.draft.preferences.colors.ansi[9], Some(custom_red));

        let _ = workspace.update_settings(Message::Color(
            id,
            Edit::Profile(Some(Id::BuiltIn(Preset::Dark))),
        ));
        let _ = workspace.update_settings(open(Channel::Foreground));
        let _ = workspace.update_settings(select(custom_red));
        let _ = workspace.update_settings(open(Channel::Selection));
        let _ = workspace.update_settings(select(custom_red));
        let _ = workspace.update_settings(open(red));
        let _ = workspace.update_settings(Message::Color(id, Edit::EnableSgr(false)));
        let _ = workspace.update_settings(select(custom_red));
        let _ = workspace.update_settings(open(bright_red));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert!(!dialog.palette.is_open());
        assert_eq!(dialog.draft.preferences.colors.foreground, Some(foreground));
        assert_eq!(dialog.draft.preferences.colors.selection, custom_red);
        assert_eq!(dialog.draft.preferences.colors.ansi[1], Some(palette_red));
        assert_eq!(dialog.draft.preferences.colors.ansi[9], Some(custom_red));
        let _ = workspace.update_settings(Message::Cancel(id));
        assert!(workspace.window_settings.colors.is_default());
    }
}
