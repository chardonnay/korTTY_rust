use std::borrow::Cow;
use std::ops::RangeInclusive;
use std::sync::LazyLock;

use iced::advanced::text::{self as layout_text, Paragraph as _};
use iced::theme::Base as _;
use iced::{
    Alignment, Color, Element, Font, Length, Pixels, Size, Theme, border,
    widget::{
        button, checkbox, column, container, pick_list, radio, row, rule, stack, text, text_input,
    },
};
use iced_tiny_skia::font_scale::Paragraph;
use unicode_segmentation::UnicodeSegmentation;

pub(crate) use super::dialog_placement::escape::{
    on_key_operations, on_key_press, on_unhandled_key_press,
};
pub(crate) mod accessibility;
pub(crate) mod focus;
pub(crate) mod keyboard_table;
pub(crate) mod scroll;
pub(crate) mod table_sort;

pub(crate) const TAB_LABEL_SIZE: f32 = 13.0;

pub(crate) fn ui_font(weight: iced::font::Weight) -> Font {
    static FONT: LazyLock<Font> = LazyLock::new(|| {
        let preferred: &[&str] = if cfg!(target_os = "macos") {
            &["Helvetica Neue", "Helvetica", "Arial"]
        } else if cfg!(windows) {
            &["Segoe UI", "Arial", "Tahoma"]
        } else {
            &["Noto Sans", "DejaVu Sans", "Liberation Sans", "Arial"]
        };
        preferred
            .iter()
            .find_map(|name| crate::terminal_theme::installed_font(name))
            .unwrap_or(Font::DEFAULT)
    });
    // The renderer's generic sans-serif can fall back to a different family
    // for bold text when its configured default is absent on the host.
    Font { weight, ..*FONT }
}

pub(crate) fn tab_label<'a>(
    label: impl iced::widget::text::IntoFragment<'a>,
) -> iced::widget::Text<'a> {
    text(label)
        .size(TAB_LABEL_SIZE)
        .shaping(layout_text::Shaping::Advanced)
        .wrapping(layout_text::Wrapping::None)
}

pub(crate) fn tab_label_width(label: &str) -> f32 {
    label_width(label, Font::DEFAULT)
}

pub(crate) fn label_with_ellipsis(
    label: &str,
    width: f32,
    measure: impl Fn(&str) -> f32,
) -> Cow<'_, str> {
    if measure(label) <= width {
        return Cow::Borrowed(label);
    }
    const ELLIPSIS: &str = "…";
    if measure(ELLIPSIS) > width {
        return Cow::Borrowed("");
    }
    let boundaries: Vec<usize> = label
        .grapheme_indices(true)
        .map(|(index, _)| index)
        .collect();
    let mut shortened = String::new();
    let count = boundaries.partition_point(|&end| {
        shortened.clear();
        shortened.push_str(&label[..end]);
        shortened.push_str(ELLIPSIS);
        measure(&shortened) <= width
    });
    shortened.clear();
    let end = boundaries[..count].last().copied().unwrap_or(0);
    shortened.push_str(&label[..end]);
    shortened.push_str(ELLIPSIS);
    Cow::Owned(shortened)
}

pub(crate) fn label_width(label: &str, font: Font) -> f32 {
    // Measure labels inside the same font-scale scope as their actual widgets.
    Paragraph::with_text(layout_text::Text {
        content: label,
        bounds: Size::INFINITE,
        size: Pixels(TAB_LABEL_SIZE),
        line_height: layout_text::LineHeight::default(),
        font,
        align_x: layout_text::Alignment::Default,
        align_y: iced::alignment::Vertical::Top,
        shaping: layout_text::Shaping::Advanced,
        wrapping: layout_text::Wrapping::None,
    })
    .min_width()
}

const NAME: &str = "Normal Dialog";
const PAGE: Color = Color::from_rgb8(30, 30, 30);

static NORMAL: LazyLock<Theme> = LazyLock::new(|| {
    Theme::custom(
        NAME.to_owned(),
        iced::theme::Palette {
            background: Color::from_rgb8(44, 44, 44),
            text: Color::from_rgb8(230, 230, 230),
            primary: Color::from_rgb8(0, 102, 204),
            ..Theme::Dark.palette()
        },
    )
});

pub(super) fn normal_theme() -> Theme {
    NORMAL.clone()
}

pub(crate) fn is_normal(theme: &Theme) -> bool {
    theme.name() == NAME
}

pub(super) fn page_color(theme: &Theme) -> Color {
    if is_normal(theme) {
        PAGE
    } else {
        theme.palette().background
    }
}

pub(crate) fn page(theme: &Theme) -> container::Style {
    container::Style::default().background(page_color(theme))
}

pub(crate) fn sidebar(theme: &Theme) -> container::Style {
    let background = if theme.name() == NAME {
        Color::from_rgb8(37, 37, 37)
    } else {
        theme.extended_palette().background.weakest.color
    };
    container::Style::default().background(background)
}

pub(crate) fn header(theme: &Theme) -> container::Style {
    if theme.name() == NAME {
        container::Style::default().background(Color::from_rgb8(60, 60, 60))
    } else if is_primer_dark(theme) {
        container::Style::default().background(PRIMER_DARK_CONTROL)
    } else {
        container::secondary(theme)
    }
}

pub(crate) fn form_outline(theme: &Theme) -> Color {
    FormControlColors::for_theme(theme).map_or_else(
        || theme.extended_palette().background.weak.color,
        |colors| colors.outline,
    )
}

pub(crate) fn table_row(theme: &Theme, selected: bool, alternate: bool) -> container::Style {
    if theme.name() == NAME {
        let gray = match (selected, alternate) {
            (true, _) => 55,
            (false, true) => 40,
            (false, false) => 37,
        };
        container::Style::default().background(Color::from_rgb8(gray, gray, gray))
    } else if selected {
        container::secondary(theme)
    } else {
        sidebar(theme)
    }
}

pub(crate) fn table_button(theme: &Theme, status: button::Status, selected: bool) -> button::Style {
    if selected && !is_normal(theme) {
        return button::primary(theme, status);
    }
    let mut style = button::text(theme, status);
    if selected {
        style.background = table_row(theme, true, false).background;
    }
    style
}

pub(crate) fn form_input(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let mut style = text_input::default(theme, status);
    if theme.name() == NAME {
        style.background = PAGE.into();
        if !matches!(status, text_input::Status::Focused { .. }) {
            style.border.color = Color::from_rgb8(72, 72, 72);
        }
    } else if is_primer_dark(theme) {
        style.background = theme.palette().background.into();
        if matches!(
            status,
            text_input::Status::Active | text_input::Status::Disabled
        ) {
            style.border.color = form_outline(theme);
        }
    }
    style
}

pub(crate) fn form_checkbox(theme: &Theme, status: checkbox::Status) -> checkbox::Style {
    let mut style = checkbox::primary(theme, status);
    let (checked, disabled, hovered) = match status {
        checkbox::Status::Active { is_checked } => (is_checked, false, false),
        checkbox::Status::Hovered { is_checked } => (is_checked, false, true),
        checkbox::Status::Disabled { is_checked } => (is_checked, true, false),
    };
    if let Some(colors) = FormControlColors::for_theme(theme) {
        let accent = theme.palette().primary;
        let background = match (checked, disabled, hovered) {
            (true, true, _) => accent.scale_alpha(0.18),
            (true, false, _) => accent,
            (false, true, _) => colors.inactive,
            (false, false, true) => colors.hover,
            (false, false, false) => colors.surface,
        };
        style.background = background.into();
        style.border.color = if checked && !disabled {
            accent
        } else if disabled {
            colors.outline.scale_alpha(0.55)
        } else {
            colors.outline
        };
        style.icon_color = theme.extended_palette().primary.base.text;
    }
    if disabled {
        style.text_color = Some(theme.palette().text.scale_alpha(0.4));
        style.icon_color = style.icon_color.scale_alpha(0.4);
    }
    style
}

pub(crate) fn form_radio(theme: &Theme, status: radio::Status) -> radio::Style {
    let mut style = radio::default(theme, status);
    if let Some(colors) = FormControlColors::for_theme(theme) {
        let (selected, hovered) = match status {
            radio::Status::Active { is_selected } => (is_selected, false),
            radio::Status::Hovered { is_selected } => (is_selected, true),
        };
        style.background = if hovered {
            colors.hover
        } else {
            colors.surface
        }
        .into();
        style.border_color = if selected {
            theme.palette().primary
        } else {
            colors.outline
        };
        style.border_width = if selected { 3.5 } else { 1.0 };
        style.dot_color = Color::TRANSPARENT;
    }
    style
}

struct FormControlColors {
    surface: Color,
    hover: Color,
    inactive: Color,
    outline: Color,
    step: Color,
}

const PRIMER_DARK_CONTROL: Color = Color::from_rgb8(22, 27, 34);

impl FormControlColors {
    fn for_theme(theme: &Theme) -> Option<Self> {
        if theme.name() == NAME {
            Some(Self {
                surface: PAGE,
                hover: Color::from_rgb8(58, 58, 58),
                inactive: Color::from_rgb8(35, 35, 35),
                outline: Color::from_rgb8(79, 79, 79),
                step: Color::from_rgb8(49, 49, 49),
            })
        } else if is_primer_light(theme) {
            Some(Self {
                surface: Color::WHITE,
                hover: Color::from_rgb8(234, 238, 242),
                inactive: Color::from_rgb8(251, 252, 253),
                outline: Color::from_rgb8(208, 215, 222),
                step: Color::from_rgb8(246, 248, 250),
            })
        } else if is_primer_dark(theme) {
            Some(Self {
                surface: theme.palette().background,
                hover: Color::from_rgb8(33, 38, 45),
                inactive: Color::from_rgb8(16, 20, 27),
                outline: Color::from_rgb8(48, 54, 61),
                step: PRIMER_DARK_CONTROL,
            })
        } else {
            None
        }
    }
}

pub(in crate::workspace) fn is_primer_light(theme: &Theme) -> bool {
    theme.palette().background == Color::WHITE
        && theme.palette().primary == Color::from_rgb8(9, 105, 218)
}

fn is_primer_dark(theme: &Theme) -> bool {
    theme.palette().background == Color::from_rgb8(13, 17, 23)
        && theme.palette().primary == Color::from_rgb8(88, 166, 255)
}

pub(crate) fn tab(theme: &Theme, status: button::Status, selected: bool) -> button::Style {
    let mut style = button::text(theme, status);
    if selected {
        style.background = Some(page_color(theme).into());
        style.border.radius = 0.0.into();
    }
    style
}

pub(crate) fn primary_tab<'a, Message: Clone + 'a>(
    title: &'a str,
    selected: bool,
    action: Message,
) -> Element<'a, Message> {
    let label = text(title).size(13).font(ui_font(if selected {
        iced::font::Weight::Bold
    } else {
        iced::font::Weight::Normal
    }));
    let item = button(label)
        .padding([9, 15])
        .style(move |theme, status| tab(theme, status, selected))
        .on_press(action);
    if !selected {
        return item.into();
    }
    let line = rule::horizontal(3).style(|theme: &Theme| rule::Style {
        color: theme.palette().primary,
        ..rule::default(theme)
    });
    stack![item, container(line).align_bottom(Length::Fill)].into()
}

pub(crate) fn secondary_button(theme: &Theme, status: button::Status) -> button::Style {
    let mut style = button::secondary(theme, status);
    if theme.name() == NAME {
        let gray = match status {
            button::Status::Active => 62,
            button::Status::Hovered => 77,
            button::Status::Pressed => 53,
            button::Status::Disabled => 53,
        };
        style.background = Some(Color::from_rgb8(gray, gray, gray).into());
        style.text_color = if status == button::Status::Disabled {
            Color::from_rgb8(122, 122, 122)
        } else {
            theme.palette().text
        };
    }
    style
}

pub(crate) fn form_button(theme: &Theme, status: button::Status) -> button::Style {
    let mut style = secondary_button(theme, status);
    if let Some(colors) = FormControlColors::for_theme(theme) {
        style.background = Some(
            match status {
                button::Status::Active => colors.step,
                button::Status::Hovered | button::Status::Pressed => colors.hover,
                button::Status::Disabled => colors.inactive,
            }
            .into(),
        );
        style.border = border::rounded(4).width(1).color(colors.outline);
        style.text_color = if status == button::Status::Disabled {
            theme.palette().text.scale_alpha(0.42)
        } else {
            theme.palette().text
        };
    }
    style
}

pub(crate) fn form_select(theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let mut style = pick_list::default(theme, status);
    if let Some(colors) = FormControlColors::for_theme(theme) {
        style.background = colors.surface.into();
        style.border.radius = 4.0.into();
        if status == pick_list::Status::Active {
            style.border.color = colors.outline;
        }
    }
    style
}

pub(crate) fn secondary_action<'a, Message: Clone + 'a>(
    label: &'a str,
) -> button::Button<'a, Message> {
    button(text(label).size(13))
        .padding([6, 10])
        .style(secondary_button)
}

pub(crate) fn number_step<'a, Message: Clone + 'a>(
    symbol: &'a str,
    action: Option<Message>,
) -> button::Button<'a, Message> {
    button(
        text(symbol)
            .size(10)
            .line_height(text::LineHeight::Absolute(13.0.into())),
    )
    .padding([0, 6])
    .width(24)
    .style(secondary_button)
    .on_press_maybe(action)
}

pub(crate) fn number_input<'a, Message: Clone + 'a>(
    input: text_input::TextInput<'a, Message>,
    value: &str,
    bounds: RangeInclusive<i64>,
    step: i64,
    on_step: Option<impl Fn(String) -> Message>,
    input_width: f32,
) -> Element<'a, Message> {
    let adjustment = |delta: i64| {
        let update = on_step.as_ref()?;
        let value: i64 = value.trim().parse().ok()?;
        if !bounds.contains(&value) {
            return None;
        }
        let next = value
            .saturating_add(delta)
            .clamp(*bounds.start(), *bounds.end());
        (next != value).then(|| update(next.to_string()))
    };
    let up = adjustment(step);
    let down = adjustment(-step);
    let input = input
        .vertical_steps(up.clone(), down.clone())
        .size(13)
        .line_height(text::LineHeight::Absolute(16.0.into()))
        .padding([7, 5])
        .width(input_width)
        .style(|theme, status| {
            let mut style = form_input(theme, status);
            style.border.radius = style.border.radius.right(0);
            if let Some(colors) = FormControlColors::for_theme(theme) {
                match status {
                    text_input::Status::Active => style.border.color = colors.outline,
                    text_input::Status::Disabled => {
                        style.background = colors.inactive.into();
                        style.border.color = colors.outline.scale_alpha(0.55);
                        style.value = theme.palette().text.scale_alpha(0.42);
                    }
                    _ => {}
                }
            }
            style
        });
    spinner(input.into(), up, down)
}

pub(in crate::workspace) fn spinner<'a, Message: Clone + 'a>(
    value: Element<'a, Message>,
    up: Option<Message>,
    down: Option<Message>,
) -> Element<'a, Message> {
    row![
        value,
        column![spinner_step(true, up), spinner_step(false, down)]
    ]
    .align_y(Alignment::Center)
    .into()
}

fn spinner_step<'a, Message: Clone + 'a>(
    increment: bool,
    action: Option<Message>,
) -> button::Button<'a, Message> {
    button(
        text(if increment { "▴" } else { "▾" })
            .size(13)
            .line_height(text::LineHeight::Absolute(13.0.into())),
    )
    .padding([1, 6])
    .width(26)
    .style(move |theme, status| {
        let mut style = secondary_button(theme, status);
        style.border.radius = if increment {
            border::top_right(style.border.radius.top_right)
        } else {
            border::bottom_right(style.border.radius.bottom_right)
        };
        if let Some(colors) = FormControlColors::for_theme(theme) {
            let disabled = status == button::Status::Disabled;
            style.background = Some(
                match status {
                    button::Status::Active => colors.step,
                    button::Status::Hovered | button::Status::Pressed => colors.hover,
                    button::Status::Disabled => colors.inactive,
                }
                .into(),
            );
            style.text_color = if disabled {
                theme.palette().text.scale_alpha(0.42)
            } else {
                theme.palette().text
            };
            style.border.width = 1.0;
            style.border.color = colors
                .outline
                .scale_alpha(if disabled { 0.55 } else { 1.0 });
        }
        style
    })
    .on_press_maybe(action)
}

pub(crate) fn segment(theme: &Theme, status: button::Status, selected: bool) -> button::Style {
    let mut style = secondary_button(theme, status);
    if theme.name() == NAME && status != button::Status::Disabled {
        let gray = match (selected, status) {
            (_, button::Status::Pressed) => 192,
            (_, button::Status::Hovered) => 238,
            (true, _) => 222,
            (false, _) => 202,
        };
        style.background = Some(Color::from_rgb8(gray, gray, gray).into());
        style.text_color = Color::from_rgb8(29, 29, 29);
    }
    if selected {
        style.border.width = 1.0;
        style.border.color = theme.palette().primary;
    }
    style
}
