use std::fmt;
use std::ops::RangeInclusive;

use iced::widget::{Id, button, checkbox, column, pick_list, row, rule, text, text_input};
use iced::{Alignment, Element, Length};
use iced_runtime::accessibility::Role;
use kortty_terminal::ScrollbackConfig;

use crate::connection_store::{
    ANSI_NAMES, MAX_TERMINAL_COLUMNS, MAX_TERMINAL_ROWS, MIN_TERMINAL_COLUMNS, MIN_TERMINAL_ROWS,
    TerminalStyle,
};
use crate::profile::{MAX_TERMINAL_FONT, MIN_TERMINAL_FONT};
use crate::terminal_theme::{BoldTextMode, CursorStyle, Rgb, Scheme, Themes, installed_families};
use crate::workspace::dialog_design::{self, accessibility, number_input};

use super::{Choice, Draft, Edit, ThemeChoice, theme_choices};
use crate::connection_window::{
    color_picker::{Picker, Target},
    form::{self, PickerControl},
};

const LABEL_WIDTH: f32 = 100.0;
const FIELD_WIDTH: f32 = 200.0;
const JAVA_FAMILIES: [&str; 5] = [
    "Monospaced",
    "Courier New",
    "Consolas",
    "Monaco",
    "DejaVu Sans Mono",
];

#[derive(Clone, Copy)]
enum Quantity {
    FontSize,
    ScrollbackLines,
    ScrollbackMemory,
    Columns,
    Rows,
}

impl Quantity {
    fn label(self) -> &'static str {
        match self {
            Self::FontSize => "Font size",
            Self::ScrollbackLines => "Maximum scrollback lines",
            Self::ScrollbackMemory => "Scrollback limit (MiB)",
            Self::Columns => "Initial columns",
            Self::Rows => "Initial rows",
        }
    }

    fn bounds(self) -> RangeInclusive<i64> {
        match self {
            Self::FontSize => i64::from(MIN_TERMINAL_FONT)..=i64::from(MAX_TERMINAL_FONT),
            Self::ScrollbackLines => {
                i64::from(ScrollbackConfig::MIN_LINES)..=i64::from(ScrollbackConfig::MAX_LINES)
            }
            Self::ScrollbackMemory => {
                i64::from(ScrollbackConfig::MIN_MEMORY_MIB)
                    ..=i64::from(ScrollbackConfig::MAX_MEMORY_MIB)
            }
            Self::Columns => i64::from(MIN_TERMINAL_COLUMNS)..=i64::from(MAX_TERMINAL_COLUMNS),
            Self::Rows => i64::from(MIN_TERMINAL_ROWS)..=i64::from(MAX_TERMINAL_ROWS),
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::connection_window) enum StyleSwitch {
    Colors,
    CloseWithoutConfirmation,
    Timestamps,
    CompressScrollback,
}

impl StyleSwitch {
    fn label(self) -> &'static str {
        match self {
            Self::Colors => "Enable terminal colors",
            Self::CloseWithoutConfirmation => "Close without confirmation",
            Self::Timestamps => "Show command timestamps",
            Self::CompressScrollback => "Compress scrollback",
        }
    }
}

#[derive(Clone, Eq, PartialEq)]
struct StyleTheme {
    choice: ThemeChoice,
    scheme: Option<Scheme>,
}

impl fmt::Display for StyleTheme {
    fn fmt(&self, format: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.choice.value {
            Some(_) => self.choice.fmt(format),
            None => format.write_str("Custom"),
        }
    }
}

impl Draft {
    pub(in crate::connection_window) fn ssh_style_view<'a>(
        &'a self,
        picker: &'a Picker,
        themes: &Themes,
        defaults: &TerminalStyle,
        own: bool,
    ) -> Element<'a, form::Edit> {
        let defaults = &defaults.appearance;
        let current = if own {
            self.options.theme.as_ref()
        } else {
            defaults.theme.as_ref()
        };
        let (choices, selected) = theme_choices(themes, current);
        let choice = |choice: ThemeChoice| StyleTheme {
            scheme: choice.value.as_ref().and_then(|theme| theme.scheme(themes)),
            choice,
        };
        let selected = choice(selected);
        let theme = if own {
            PickerControl::TerminalTheme
                .bind(
                    pick_list(
                        choices.into_iter().map(choice).collect::<Vec<_>>(),
                        Some(selected),
                        |choice| Edit::SshTheme(choice.choice.value, choice.scheme),
                    )
                    .width(FIELD_WIDTH)
                    .text_size(13)
                    .keyboard_navigation(self.style_theme_picker.clone())
                    .accessibility_key(|theme| format!("{:?}", theme.choice.value)),
                )
                .into()
        } else {
            read_only_picker(PickerControl::TerminalTheme, selected.to_string())
        };
        let font = defaults.font_family.as_deref().unwrap_or("Monospaced");
        let size = defaults
            .font_size
            .map_or_else(String::new, |value| value.to_string());
        let size_input = if own { self.size.as_str() } else { &size };
        let appearance_color = |index: usize, inherited| {
            own.then(|| Rgb::parse(&self.colors[index]))
                .flatten()
                .or(inherited)
        };
        column![
            enabled_field("Theme", theme, own).map(form::Edit::Terminal),
            enabled_field("Font family", self.ssh_font_family(font, own), own)
                .map(form::Edit::Terminal),
            enabled_field(
                Quantity::FontSize.label(),
                self.ssh_quantity(
                    Quantity::FontSize,
                    &size,
                    size_input,
                    own.then_some(Edit::FontSize),
                ),
                own,
            )
            .map(form::Edit::Terminal),
            rule::horizontal(1),
            labeled_enabled(
                "Text color",
                picker
                    .view(
                        Target::Foreground,
                        appearance_color(0, defaults.foreground),
                        own
                    )
                    .map(form::Edit::ColorPicker),
                own,
            ),
            labeled_enabled(
                "Background color",
                picker
                    .view(
                        Target::Background,
                        appearance_color(1, defaults.background),
                        own
                    )
                    .map(form::Edit::ColorPicker),
                own,
            ),
            self.ssh_checkbox(
                StyleSwitch::Colors,
                self.options.sgr_enabled,
                defaults.sgr_enabled.unwrap_or(true),
                own,
                Edit::Colors,
            )
            .map(form::Edit::Terminal),
        ]
        .spacing(10)
        .into()
    }

    fn ssh_font_family(&self, effective_default: &str, own: bool) -> Element<'_, Edit> {
        if !own {
            return read_only_picker(PickerControl::TerminalFont, effective_default.to_owned());
        }
        let selected = (!self.font.is_empty()).then_some(self.font.as_str());
        PickerControl::TerminalFont
            .bind(
                pick_list(
                    font_choices(selected, installed_families()),
                    Some(Choice(selected.map(str::to_owned))),
                    |family| Edit::FontFamily(family.0.unwrap_or_default()),
                )
                .width(FIELD_WIDTH)
                .text_size(13)
                .menu_height(280)
                .keyboard_navigation(self.style_font_picker.clone()),
            )
            .into()
    }

    pub(in crate::connection_window) fn ssh_close_confirmation_view(
        &self,
        defaults: &TerminalStyle,
        own: bool,
    ) -> Element<'_, Edit> {
        self.ssh_checkbox(
            StyleSwitch::CloseWithoutConfirmation,
            self.options.confirm_close.map(|confirm| !confirm),
            !defaults.confirm_close.unwrap_or(true),
            own,
            |value| Edit::ConfirmClose(value.map(|skip| !skip)),
        )
    }

    pub(in crate::connection_window) fn ssh_additional_style_view(
        &self,
        defaults: &TerminalStyle,
        own: bool,
    ) -> Element<'_, Edit> {
        let lines = defaults
            .scrollback_lines
            .map_or_else(String::new, |value| value.to_string());
        let memory = defaults
            .scrollback_memory_mib
            .map_or_else(String::new, |value| value.to_string());
        let ansi = ANSI_NAMES.into_iter().enumerate().map(|(index, label)| {
            field(
                label,
                self.ssh_color(
                    &format!("ANSI {label}"),
                    index + 4,
                    &self.colors[index + 4],
                    defaults.ansi[index],
                    own,
                ),
            )
        });
        column![
            field(
                "Cursor shape",
                enum_picker(
                    PickerControl::CursorShape,
                    CursorStyle::ALL,
                    self.options.cursor_style,
                    defaults.cursor_style,
                    self.style_cursor_picker.clone(),
                    own,
                    Edit::CursorStyle,
                )
            ),
            field(
                "Bold text",
                enum_picker(
                    PickerControl::BoldText,
                    BoldTextMode::ALL,
                    self.options.bold,
                    defaults.bold,
                    self.style_bold_picker.clone(),
                    own,
                    Edit::Bold,
                )
            ),
            field(
                "Cursor color",
                self.ssh_color("Cursor color", 2, &self.colors[2], defaults.cursor, own)
            ),
            field(
                "Selection color",
                self.ssh_color(
                    "Selection color",
                    3,
                    &self.colors[3],
                    defaults.selection,
                    own
                )
            ),
            field(
                Quantity::ScrollbackLines.label(),
                self.ssh_quantity(
                    Quantity::ScrollbackLines,
                    &lines,
                    if own { &self.scrollback_lines } else { &lines },
                    own.then_some(Edit::ScrollbackLines),
                )
            ),
            field(
                Quantity::ScrollbackMemory.label(),
                self.ssh_quantity(
                    Quantity::ScrollbackMemory,
                    &memory,
                    if own {
                        &self.scrollback_memory
                    } else {
                        &memory
                    },
                    own.then_some(Edit::ScrollbackMemory),
                )
            ),
            self.ssh_checkbox(
                StyleSwitch::CompressScrollback,
                self.options.scrollback_compression,
                defaults.scrollback_compression.unwrap_or(true),
                own,
                Edit::ScrollbackCompression,
            ),
        ]
        .extend(ansi)
        .spacing(9)
        .into()
    }

    pub(in crate::connection_window) fn ssh_launch_size_view(&self) -> Element<'_, Edit> {
        column![
            field(
                Quantity::Columns.label(),
                self.ssh_quantity(
                    Quantity::Columns,
                    "Inherit",
                    &self.columns,
                    Some(Edit::Columns)
                )
            ),
            field(
                Quantity::Rows.label(),
                self.ssh_quantity(Quantity::Rows, "Inherit", &self.rows, Some(Edit::Rows))
            ),
        ]
        .spacing(8)
        .into()
    }
    fn ssh_style_focus(&self, node: u64) -> Id {
        Id::from(format!(
            "connection-terminal-style/{:?}/{node}",
            self.style_fields
        ))
    }

    fn ssh_quantity<'a>(
        &self,
        field: Quantity,
        placeholder: &str,
        value: &str,
        edit: Option<fn(String) -> Edit>,
    ) -> Element<'a, Edit> {
        let node = 330 + field as u64;
        let focus = self.ssh_style_focus(node);
        let input = text_input(placeholder, value)
            .id(focus.clone())
            .size(13)
            .on_input_maybe(edit);
        let bounds = field.bounds();
        let control = if matches!(field, Quantity::FontSize) {
            number_input(input, value, bounds.clone(), 1, edit, 54.0)
        } else {
            input
                .width(FIELD_WIDTH)
                .style(dialog_design::form_input)
                .into()
        };
        accessibility::spin(
            control,
            node,
            field.label(),
            focus,
            value,
            accessibility::SpinRange::optional(bounds),
            edit,
        )
    }

    fn ssh_color<'a>(
        &self,
        label: &str,
        index: usize,
        value: &str,
        default: Option<Rgb>,
        own: bool,
    ) -> Element<'a, Edit> {
        let placeholder = default.map_or_else(|| "Inherit".into(), |rgb| rgb.to_string());
        let color = if own {
            Rgb::parse(value).or(default)
        } else {
            default
        };
        let value = if own { value } else { &placeholder };
        let edit = own.then_some(move |value| Edit::Color(index, value));
        let node = 350 + index as u64 - 2;
        let focus = self.ssh_style_focus(node);
        row![
            accessibility::text_value(
                text_input(&placeholder, value)
                    .id(focus.clone())
                    .on_input_maybe(edit)
                    .style(dialog_design::form_input)
                    .width(100)
                    .into(),
                node,
                label,
                focus,
                value,
                edit,
            ),
            color.map(|color| text("■").size(19).color(color.color())),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
    }

    pub(in crate::connection_window) fn ssh_checkbox<'a, Message: Clone + 'a>(
        &self,
        field: StyleSwitch,
        selected: Option<bool>,
        default: bool,
        own: bool,
        edit: fn(Option<bool>) -> Message,
    ) -> Element<'a, Message> {
        let label = field.label();
        let value = if own {
            selected.unwrap_or(default)
        } else {
            default
        };
        let node = 335 + 2 * field as u64;
        let checkbox = checkbox(value)
            .label(label)
            .text_size(13)
            .style(dialog_design::form_checkbox)
            .on_toggle_maybe(own.then_some(move |value| edit(Some(value))));
        let inherit = (own && selected.is_some()).then(|| edit(None));
        row![
            accessibility::keyboard_press(
                checkbox.into(),
                node,
                accessibility::checked(Role::CheckBox, label, value),
                self.ssh_style_focus(node),
                own.then(|| edit(Some(!value))),
                false,
            ),
            inherit.map(|reset| accessibility::keyboard_press(
                button(text("Use global value").size(12))
                    .style(button::text)
                    .on_press(reset.clone())
                    .into(),
                node + 1,
                accessibility::named(
                    Role::Button,
                    &format!("Use global value for {}", label.to_ascii_lowercase())
                ),
                self.ssh_style_focus(node + 1),
                Some(reset),
                true,
            )),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
    }
}

fn field<'a>(label: &'static str, control: impl Into<Element<'a, Edit>>) -> Element<'a, Edit> {
    labeled(label, control.into())
}

fn enabled_field<'a>(
    label: &'static str,
    control: impl Into<Element<'a, Edit>>,
    enabled: bool,
) -> Element<'a, Edit> {
    labeled_enabled(label, control.into(), enabled)
}

fn labeled<'a, M: 'a>(label: &'static str, control: Element<'a, M>) -> Element<'a, M> {
    labeled_enabled(label, control, true)
}

fn labeled_enabled<'a, M: 'a>(
    label: &'static str,
    control: Element<'a, M>,
    enabled: bool,
) -> Element<'a, M> {
    row![
        text(label)
            .size(13)
            .width(LABEL_WIDTH)
            .style(move |theme| if enabled {
                text::default(theme)
            } else {
                text::secondary(theme)
            }),
        control
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

fn read_only_picker<'a>(picker: PickerControl, value: String) -> Element<'a, Edit> {
    let content = button(
        row![
            text(value.clone()).size(13).width(Length::Fill),
            text("▾").size(13)
        ]
        .align_y(Alignment::Center),
    )
    .width(FIELD_WIDTH)
    .style(dialog_design::secondary_button)
    .into();
    picker.disabled(content, &value)
}

fn font_choices(selected: Option<&str>, installed: &[String]) -> Vec<Choice<String>> {
    let mut choices: Vec<_> = JAVA_FAMILIES.into_iter().map(str::to_owned).collect();
    if let Some(selected) = selected.filter(|selected| {
        !JAVA_FAMILIES.contains(selected) && !installed.iter().any(|font| font == *selected)
    }) {
        choices.push(selected.to_owned());
    }
    choices.extend(
        installed
            .iter()
            .filter(|font| !JAVA_FAMILIES.contains(&font.as_str()))
            .cloned(),
    );
    std::iter::once(Choice(None))
        .chain(choices.into_iter().map(|font| Choice(Some(font))))
        .collect()
}

fn enum_picker<'a, T: Copy + Eq + fmt::Display + 'a, const N: usize>(
    control: PickerControl,
    values: [T; N],
    current: Option<T>,
    default: Option<T>,
    id: Id,
    own: bool,
    edit: fn(Option<T>) -> Edit,
) -> Element<'a, Edit> {
    if own {
        let choices: Vec<_> = std::iter::once(Choice(None))
            .chain(values.map(|value| Choice(Some(value))))
            .collect();
        control
            .bind(
                pick_list(choices, Some(Choice(current)), move |choice| edit(choice.0))
                    .text_size(13)
                    .width(FIELD_WIDTH)
                    .keyboard_navigation(id),
            )
            .into()
    } else {
        read_only_picker(control, Choice(default).to_string())
    }
}

#[cfg(test)]
mod tests {
    use iced::{Font, Renderer, Size};
    use iced_runtime::accessibility::{
        Action, ActionData, ActionRequest, Dispatch, NodeId, Snapshot, TreeId,
    };
    use iced_runtime::{UserInterface, user_interface::Cache};

    use super::*;

    #[test]
    fn inherited_style_is_read_only_and_optional_native_quantities_can_be_cleared() {
        let mut draft = Draft::new(&Default::default());
        draft.size = "18".into();
        let picker = Picker::default();
        let themes = Themes::default();
        let mut defaults = TerminalStyle::default();
        defaults.appearance.font_size = Some(14);
        let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
        let view = |own| -> Element<'_, form::Edit> {
            iced::widget::column![
                draft.ssh_style_view(&picker, &themes, &defaults, own),
                draft.ssh_launch_size_view().map(form::Edit::Terminal),
                draft
                    .ssh_additional_style_view(&defaults, own)
                    .map(form::Edit::Terminal),
            ]
            .into()
        };
        let mut inherited = UserInterface::build(
            view(false),
            Size::new(800.0, 1350.0),
            Cache::default(),
            &mut renderer,
        );
        let mut probe = Snapshot::default();
        inherited.operate(&renderer, &mut probe);
        let nodes = probe.finish("Terminal Settings", 1.0).nodes;
        for label in [
            "Theme",
            "Font family",
            "Font size",
            "Cursor shape",
            "Compress scrollback",
            "ANSI Black",
        ] {
            let node = &nodes
                .iter()
                .find(|(_, node)| node.label() == Some(label))
                .expect(label)
                .1;
            assert!(node.is_disabled(), "{label}");
        }
        let start_columns = &nodes
            .iter()
            .find(|(_, node)| node.label() == Some("Initial columns"))
            .unwrap()
            .1;
        assert!(!start_columns.is_disabled());
        assert_eq!(start_columns.min_numeric_value(), Some(40.0));
        drop(inherited);

        let mut own = UserInterface::build(
            view(true),
            Size::new(800.0, 1350.0),
            Cache::default(),
            &mut renderer,
        );
        let mut set = |value: &str| {
            let mut request = Dispatch::new(ActionRequest {
                action: Action::SetValue,
                target_node: NodeId(330),
                target_tree: TreeId::ROOT,
                data: Some(ActionData::Value(value.into())),
            });
            own.operate(&renderer, &mut request);
            assert!(request.finish().0);
            let mut messages = Vec::new();
            own.update(
                &[iced::Event::Window(iced::window::Event::RedrawRequested(
                    std::time::Instant::now(),
                ))],
                iced::mouse::Cursor::Unavailable,
                &mut renderer,
                &mut iced::advanced::clipboard::Null,
                &mut messages,
            );
            messages
        };
        assert!(set("200").is_empty());
        assert!(
            matches!(set("22").as_slice(), [form::Edit::Terminal(Edit::FontSize(value))] if value == "22")
        );
        assert!(
            matches!(set("").as_slice(), [form::Edit::Terminal(Edit::FontSize(value))] if value.is_empty())
        );
    }

    #[test]
    fn ssh_font_choices_keep_java_families_and_an_unavailable_saved_name() {
        let installed = ["Consolas".into(), "Menlo".into()];
        let labels = font_choices(Some("Retired Mono"), &installed)
            .into_iter()
            .map(|choice| choice.to_string())
            .collect::<Vec<_>>();
        assert_eq!(
            labels,
            [
                "Inherit",
                "Monospaced",
                "Courier New",
                "Consolas",
                "Monaco",
                "DejaVu Sans Mono",
                "Retired Mono",
                "Menlo",
            ]
        );
    }
}
