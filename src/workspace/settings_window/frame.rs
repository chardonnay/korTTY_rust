use iced::font::Weight;
use iced::widget::{
    Id, button, container, pick_list, row, rule, space, stack, text, text_input, tooltip,
};
use iced::{Alignment, Color, Element, Length, Theme, window};

use super::{Desktop, Message, Section, dialog_design};

const LIGHT_RULE: Color = Color::from_rgb8(208, 215, 222);
pub(super) const PREVIOUS_SECTION: &str = "settings-previous-section";
pub(super) const NEXT_SECTION: &str = "settings-next-section";
pub(super) const GUIDE: &str = "settings-guide";
pub(super) const PREVIOUS_ARROW: &str = "◂";
pub(super) const NEXT_ARROW: &str = "▸";

pub(super) fn header<'a>() -> Element<'a, Desktop> {
    let label = container(
        text("Global Terminal Settings")
            .size(14)
            .font(dialog_design::ui_font(Weight::Normal)),
    )
    .width(Length::Fill)
    .center_y(42)
    .padding([0, 12])
    .style(|theme| {
        if dialog_design::is_primer_light(theme) {
            container::Style::default().background(Color::from_rgb8(246, 248, 250))
        } else {
            dialog_design::header(theme)
        }
    });
    stack![label, container(divider()).align_bottom(Length::Fill)].into()
}

pub(super) fn divider<'a>() -> rule::Rule<'a> {
    rule::horizontal(1).style(|theme| {
        let mut style = rule::default(theme);
        if dialog_design::is_primer_light(theme) {
            style.color = LIGHT_RULE;
        }
        style
    })
}

pub(super) fn section_guide(
    id: window::Id,
    section: Section,
    anchor: &'static str,
    label: &'static str,
) -> Element<'static, Desktop> {
    let message = Desktop::Settings(Message::SectionGuide(id, section, anchor));
    dialog_design::keyboard_table::action_with_id(
        button(text(label).size(12).style(text::primary))
            .padding([3, 6])
            .style(button::text)
            .on_press(message.clone())
            .into(),
        Some(message),
        true,
        Some(Id::new(anchor)),
    )
}

pub(super) fn revealed_setting(theme: &Theme) -> container::Style {
    container::Style::default().background(theme.palette().primary.scale_alpha(0.10))
}

pub(super) fn input(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let mut style = dialog_design::form_input(theme, status);
    if dialog_design::is_primer_light(theme) {
        style.background = Color::WHITE.into();
        if !matches!(status, text_input::Status::Focused { .. }) {
            style.border.color = LIGHT_RULE;
        }
        style.border.radius = 4.0.into();
    }
    style
}

pub(super) fn secondary(theme: &Theme, status: button::Status) -> button::Style {
    if dialog_design::is_primer_light(theme) {
        dialog_design::form_button(theme, status)
    } else {
        dialog_design::secondary_button(theme, status)
    }
}

pub(super) fn select(theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let mut style = dialog_design::form_select(theme, status);
    if dialog_design::is_normal(theme)
        && let Some(background) = dialog_design::header(theme).background
    {
        style.background = background;
    }
    style
}

pub(super) fn navigation(id: window::Id, section: Section) -> Element<'static, Desktop> {
    let index = section.index();
    let action_at = |index: Option<usize>| {
        index
            .and_then(|index| Section::ALL.get(index).copied())
            .map(|section| Desktop::Settings(Message::Section(id, section)))
    };
    let arrow = |symbol, name, key, action: Option<Desktop>| {
        tooltip(
            dialog_design::keyboard_table::action_with_id(
                button(text(symbol).size(12).width(Length::Fill).center())
                    .width(35)
                    .padding([3, 5])
                    .style(secondary)
                    .on_press_maybe(action.clone())
                    .into(),
                action,
                true,
                Some(Id::new(key)),
            ),
            text(name).size(12),
            tooltip::Position::Bottom,
        )
    };
    let section_step = row![
        arrow(
            PREVIOUS_ARROW,
            "Previous section",
            PREVIOUS_SECTION,
            action_at(index.checked_sub(1))
        ),
        text(format!(
            "{} ({}/{})",
            section.label(),
            index + 1,
            Section::ALL.len()
        ))
        .font(dialog_design::ui_font(Weight::Normal))
        .size(12)
        .wrapping(text::Wrapping::None),
        arrow(
            NEXT_ARROW,
            "Next section",
            NEXT_SECTION,
            action_at(Some(index + 1))
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    let guide = Desktop::Settings(Message::Guide(id));
    let guide_button = dialog_design::keyboard_table::action_with_id(
        button(
            text("Manual for this page")
                .font(dialog_design::ui_font(Weight::Normal))
                .size(12)
                .style(text::primary),
        )
        .padding([3, 6])
        .style(button::text)
        .on_press(guide.clone())
        .into(),
        Some(guide),
        true,
        Some(Id::new(GUIDE)),
    );
    row![
        space::horizontal(),
        section_step,
        container(guide_button)
            .align_x(Alignment::End)
            .width(Length::Fill),
    ]
    .align_y(Alignment::Center)
    .into()
}
