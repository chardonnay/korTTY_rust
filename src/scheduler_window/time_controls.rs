use std::borrow::Cow;
use std::collections::BTreeSet;
use std::ops::Bound::{Excluded, Unbounded};
use std::sync::OnceLock;

use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::{
    Id, button, column, container, pick_list, row, scrollable, text, text_input, tooltip,
};
use iced::{Alignment, Element, Length, Task};
use iced_runtime::accessibility::{self as native, NodeId, Role};
use kortty_jobs::Time;

use super::Message;
use super::form::{Field, parse_time, time_text};
use super::view::action_controls::Picker;
use crate::workspace::dialog_design::{
    self, accessibility,
    keyboard_table::{self, TableKey},
    scroll,
};

const FIXED_LIST: NodeId = NodeId(911);

#[derive(Clone, Copy)]
pub(super) enum TimeField {
    WindowStart,
    WindowEnd,
    Fixed,
}

impl TimeField {
    fn edit(self, value: String) -> Message {
        match self {
            Self::WindowStart => Message::Edit(Field::WindowStart, value),
            Self::WindowEnd => Message::Edit(Field::WindowEnd, value),
            Self::Fixed => Message::FixedTimeInput(value),
        }
    }

    fn controls(self) -> (Picker, u64, &'static str, &'static str) {
        match self {
            Self::WindowStart => (
                Picker::WindowStart,
                914,
                "Window start",
                "Window start presets",
            ),
            Self::WindowEnd => (Picker::WindowEnd, 915, "Window end", "Window end presets"),
            Self::Fixed => (Picker::FixedTime, 916, "Fixed time", "Fixed time presets"),
        }
    }

    pub(super) fn view<'a>(self, scope: &Id, value: &'a str) -> Element<'a, Message> {
        let (picker, node, label, presets_label) = self.controls();
        let focus = control_id(scope, label);
        let edit = move |value| self.edit(value);
        let is_fixed = matches!(self, Self::Fixed);
        let input = accessibility::text_value(
            text_input("HH:MM", value)
                .id(focus.clone())
                .on_input(edit)
                .on_submit_maybe(is_fixed.then_some(Message::AddFixedTimes))
                .width(if is_fixed { 145 } else { 96 })
                .style(|theme, status| {
                    let mut style = dialog_design::form_input(theme, status);
                    style.border.radius = style.border.radius.right(0);
                    style
                })
                .into(),
            node,
            label,
            focus,
            value,
            Some(edit),
        );
        let input = if is_fixed {
            tooltip(
                input,
                text("Enter HH:MM or comma-separated times.").size(13),
                tooltip::Position::Top,
            )
            .into()
        } else {
            input
        };
        let selected = parse_time(value).ok().map(time_text);
        let presets = presets(selected.as_deref());
        row![
            input,
            picker
                .bind(scope, presets_label, pick_list(presets, selected, edit))
                .style(|theme, status| {
                    let mut style = dialog_design::form_select(theme, status);
                    style.border.radius = style.border.radius.left(0);
                    style
                })
                .width(34)
                .menu_width(110)
                .menu_height(245)
                .show_value(false),
        ]
        .align_y(Alignment::Center)
        .into()
    }
}

fn presets(selected: Option<&str>) -> Cow<'static, [String]> {
    static VALUES: OnceLock<Vec<String>> = OnceLock::new();
    let values = VALUES.get_or_init(|| {
        (0..24 * 60)
            .step_by(5)
            .chain(std::iter::once(23 * 60 + 59))
            .map(|minute| format!("{:02}:{:02}", minute / 60, minute % 60))
            .collect()
    });
    if let Some(selected) = selected
        && let Err(index) = values.binary_search_by(|time| time.as_str().cmp(selected))
    {
        let mut with_selected = values.clone();
        with_selected.insert(index, selected.to_owned());
        Cow::Owned(with_selected)
    } else {
        Cow::Borrowed(values)
    }
}

pub(super) fn fixed_times<'a>(
    scope: &Id,
    value: &'a str,
    times: &'a BTreeSet<Time>,
    selected: Option<Time>,
) -> Element<'a, Message> {
    let controls = row![
        TimeField::Fixed.view(scope, value),
        action(
            scope,
            912,
            "Add",
            (!value.trim().is_empty()).then_some(Message::AddFixedTimes),
        ),
        action(scope, 913, "Remove", selected.map(Message::RemoveFixedTime)),
    ]
    .align_y(Alignment::Center)
    .spacing(8)
    .wrap();

    let mut rows = column![];
    if times.is_empty() {
        rows = rows.push(container(text("No fixed times").size(13)).padding([6, 8]));
    }
    for &time in times {
        let label = time_text(time);
        let is_selected = Some(time) == selected;
        let message = Message::SelectFixedTime(time);
        let mut node = accessibility::named(Role::ListBoxOption, &label);
        node.set_selected(is_selected);
        let entry = button(text(label).size(14))
            .width(Length::Fill)
            .style(move |theme, status| {
                if is_selected {
                    button::primary(theme, status)
                } else {
                    dialog_design::tab(theme, status, false)
                }
            })
            .on_press(message.clone());
        let row_node = (FIXED_LIST.0 << 32) + time.hour() as u64 * 60 + time.minute() as u64;
        let entry = accessibility::press_in(
            entry.into(),
            row_node,
            node,
            None,
            Some(message),
            Some(FIXED_LIST),
        );
        rows = rows.push(
            container(entry)
                .id(fixed_row_id(scope, time))
                .width(Length::Fill),
        );
    }
    let list = native::control(
        container(scrollable(rows).id(fixed_scroll_id(scope)).spacing(4))
            .padding(1)
            .width(Length::Fill)
            .height(96)
            .style(|theme| {
                dialog_design::page(theme).border(
                    iced::border::rounded(4)
                        .width(1)
                        .color(dialog_design::form_outline(theme)),
                )
            })
            .into(),
        FIXED_LIST,
        accessibility::named(Role::ListBox, "Fixed times"),
        None,
        |_| None,
    );
    let list =
        keyboard_table::view_with_id(list, control_id(scope, "list"), move |key, modifiers, _| {
            navigate(times, selected, key, modifiers)
        });
    column![controls, list]
        .spacing(6)
        .width(Length::Fill)
        .into()
}

fn navigate(
    times: &BTreeSet<Time>,
    selected: Option<Time>,
    key: &Key,
    modifiers: Modifiers,
) -> TableKey<Message> {
    if !modifiers.is_empty() {
        return TableKey::Ignored;
    }
    let next = match *key {
        Key::Named(Named::ArrowDown) => match selected {
            Some(time) => times.range((Excluded(time), Unbounded)).next().copied(),
            None => times.first().copied(),
        },
        Key::Named(Named::ArrowUp) => match selected {
            Some(time) => times.range(..time).next_back().copied(),
            None => times.last().copied(),
        },
        Key::Named(Named::Home) => times.first().copied(),
        Key::Named(Named::End) => times.last().copied(),
        _ => return TableKey::Ignored,
    };
    TableKey::Handled(
        next.filter(|&time| Some(time) != selected)
            .map(Message::SelectFixedTime),
    )
}

pub(super) fn reveal_fixed_time<Message>(scope: &Id, selected: Option<Time>) -> Task<Message> {
    selected.map_or_else(Task::none, |time| {
        scroll::reveal_row(fixed_scroll_id(scope), fixed_row_id(scope, time))
    })
}

fn action<'a>(
    scope: &Id,
    node: u64,
    label: &'static str,
    message: Option<Message>,
) -> Element<'a, Message> {
    accessibility::keyboard_press(
        button(label)
            .style(dialog_design::form_button)
            .on_press_maybe(message.clone())
            .into(),
        node,
        accessibility::named(Role::Button, label),
        control_id(scope, label),
        message,
        true,
    )
}

fn control_id(scope: &Id, label: &str) -> Id {
    Id::from(format!("{scope:?}/schedule/{label}"))
}

fn fixed_scroll_id(scope: &Id) -> Id {
    control_id(scope, "fixed-scroll")
}

fn fixed_row_id(scope: &Id, time: Time) -> Id {
    control_id(scope, &format!("fixed-{time}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings_search::test_input;
    use iced::{Font, Renderer, Size};
    use iced_runtime::{UserInterface, user_interface::Cache};

    #[test]
    fn scheduler_fixed_time_keys_follow_the_sorted_list_and_remove_only_the_selection() {
        let parse = |value: &str| parse_time(value).unwrap();
        let first = parse("00:15");
        let off_grid = parse("08:07");
        let last = parse("23:59");
        let times = BTreeSet::from([last, off_grid, first]);
        let scope = Id::from("schedule-test");
        let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
        let mut ui = UserInterface::build(
            fixed_times(&scope, "08:07", &times, Some(off_grid)),
            Size::new(380.0, 180.0),
            Cache::default(),
            &mut renderer,
        );
        test_input::apply(
            &mut ui,
            &renderer,
            iced::widget::operation::focus(control_id(&scope, "list")),
        );
        for (key, time) in [(Named::ArrowUp, first), (Named::End, last)] {
            let messages = test_input::press(&mut ui, &mut renderer, Key::Named(key), None);
            assert!(
                matches!(messages.as_slice(), [Message::SelectFixedTime(selected)] if *selected == time)
            );
        }
        test_input::apply(
            &mut ui,
            &renderer,
            iced::widget::operation::focus(control_id(&scope, "Remove")),
        );
        let messages = test_input::press(&mut ui, &mut renderer, Key::Named(Named::Enter), None);
        assert!(
            matches!(messages.as_slice(), [Message::RemoveFixedTime(selected)] if *selected == off_grid)
        );

        let options = presets(Some("08:07"));
        let selected = options.iter().position(|time| time == "08:07").unwrap();
        assert_eq!(
            &options[selected - 1..=selected + 1],
            ["08:05", "08:07", "08:10"]
        );
        assert_eq!(options.last().map(String::as_str), Some("23:59"));
    }
}
