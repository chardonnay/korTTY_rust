use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::{Id, button, column, container, row, space, svg, text, tooltip};
use iced::{Alignment, Border, Element, Length, Shadow, Theme, Vector};
use iced_runtime::accessibility::Role;
use jiff::Span;
use kortty_jobs::Date;

use super::Message;
use super::form::{Draft, Field};
use crate::workspace::dialog_design::{self, accessibility};
use crate::workspace::{ToolIcon, native_popup};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Endpoint {
    From,
    Until,
    JournalExpiry,
}

impl Endpoint {
    pub(super) fn edit(self, value: String) -> Message {
        match self {
            Self::From => Message::Edit(Field::From, value),
            Self::Until => Message::Edit(Field::Until, value),
            Self::JournalExpiry => {
                Message::AutomationJournal(super::automation_journal::Event::Date(value))
            }
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::From => "Active from",
            Self::Until => "Active until",
            Self::JournalExpiry => "Expiry date",
        }
    }

    fn trigger_label(self) -> &'static str {
        match self {
            Self::From => "Choose active from date",
            Self::Until => "Choose active until date",
            Self::JournalExpiry => "Choose journal expiry date",
        }
    }

    fn trigger_id(self, scope: &Id) -> Id {
        Id::from(format!("{scope:?}/calendar/{self:?}"))
    }

    fn allows(self, date: Date) -> bool {
        self != Self::JournalExpiry
            || crate::session_journal::automation::Retention::valid_fixed_date(date)
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Step {
    Days(i8),
    Months(i8),
    Years(i8),
    Today,
}

#[derive(Clone, Copy)]
pub(crate) enum Event {
    Toggle(Endpoint),
    Move(Endpoint, Step),
    Choose(Endpoint, Date),
    Dismiss(Endpoint),
}

impl Event {
    pub(super) fn endpoint(self) -> Endpoint {
        match self {
            Self::Toggle(endpoint)
            | Self::Move(endpoint, _)
            | Self::Choose(endpoint, _)
            | Self::Dismiss(endpoint) => endpoint,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Popup {
    endpoint: Endpoint,
    cursor: Date,
    today: Date,
}

impl Popup {
    pub(super) fn is_for(self, endpoint: Endpoint) -> bool {
        self.endpoint == endpoint
    }

    fn next(self, step: Step) -> Option<Date> {
        let span = match step {
            Step::Days(days) => Span::new().days(days),
            Step::Months(months) => Span::new().months(months),
            Step::Years(years) => Span::new().years(years),
            Step::Today => return Some(self.today),
        };
        self.cursor.checked_add(span).ok()
    }

    fn keyboard(self, key: &Key, modifiers: Modifiers) -> Option<Message> {
        let step = match (key, modifiers) {
            (Key::Named(Named::Tab), mods) if (mods - Modifiers::SHIFT).is_empty() => {
                return Some(Message::Traverse(mods.shift()));
            }
            (Key::Named(Named::PageUp), Modifiers::CTRL) => Step::Years(-1),
            (Key::Named(Named::PageDown), Modifiers::CTRL) => Step::Years(1),
            _ if !modifiers.is_empty() => return None,
            (Key::Named(Named::ArrowLeft), _) => Step::Days(-1),
            (Key::Named(Named::ArrowRight), _) => Step::Days(1),
            (Key::Named(Named::ArrowUp), _) => Step::Days(-7),
            (Key::Named(Named::ArrowDown), _) => Step::Days(7),
            (Key::Named(Named::PageUp), _) => Step::Months(-1),
            (Key::Named(Named::PageDown), _) => Step::Months(1),
            (Key::Named(Named::Home), _) => Step::Today,
            (Key::Named(Named::Enter | Named::Space), _) => {
                return Some(Message::Calendar(Event::Choose(self.endpoint, self.cursor)));
            }
            _ => return None,
        };
        Some(Message::Calendar(Event::Move(self.endpoint, step)))
    }

    fn navigation(self, arrow: &'static str, step: Step) -> Element<'static, Message> {
        button(text(arrow).size(22))
            .style(button::subtle)
            .padding([0, 5])
            .on_press_maybe(
                self.next(step)
                    .map(|_| Message::Calendar(Event::Move(self.endpoint, step))),
            )
            .into()
    }

    fn view(self, selected: Option<Date>) -> Element<'static, Message> {
        let month = self.cursor.first_of_month();
        let heading = row![
            self.navigation("‹", Step::Months(-1)),
            text(month.strftime("%B").to_string()).size(16),
            self.navigation("›", Step::Months(1)),
            space::horizontal().width(Length::Fill),
            self.navigation("‹", Step::Years(-1)),
            text(month.year().to_string()).size(16),
            self.navigation("›", Step::Years(1)),
        ]
        .spacing(5)
        .height(42)
        .align_y(Alignment::Center);
        let weekday = |label| {
            container(text(label).size(13))
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .into()
        };
        let weekdays =
            row(["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"].map(weekday)).height(27);
        let offset = i64::from(month.weekday().to_sunday_zero_offset());
        let mut calendar = column![heading, weekdays].spacing(2);
        for week in 0..6 {
            let mut days = row![].height(Length::Fill);
            for day in 0..7 {
                let date = month.checked_add(Span::new().days(week * 7 + day - offset));
                days = match date {
                    Ok(date) => days.push(self.day(date, selected)),
                    Err(_) => days.push(space::horizontal().width(Length::Fill)),
                };
            }
            calendar = calendar.push(days);
        }
        container(calendar.height(Length::Fill))
            .padding(8)
            .width(306)
            .height(350)
            .style(|theme: &Theme| {
                container::Style::default()
                    .background(theme.palette().background)
                    .border(
                        Border::default()
                            .rounded(4)
                            .width(1)
                            .color(dialog_design::form_outline(theme)),
                    )
                    .shadow(Shadow {
                        color: iced::Color::BLACK.scale_alpha(0.35),
                        offset: Vector::new(0.0, 3.0),
                        blur_radius: 8.0,
                    })
            })
            .into()
    }

    fn day(self, date: Date, selected: Option<Date>) -> Element<'static, Message> {
        button(container(text(date.day().to_string()).size(14)).center(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(0)
            .style(move |theme, status| {
                if Some(date) == selected || (selected.is_none() && date == self.cursor) {
                    return button::primary(theme, status);
                }
                let mut style = button::subtle(theme, status);
                if date.month() != self.cursor.month() {
                    style.text_color = style.text_color.scale_alpha(0.54);
                }
                if date == self.cursor || date == self.today {
                    style.border = Border::default()
                        .rounded(3)
                        .width(1)
                        .color(theme.palette().primary);
                }
                style
            })
            .on_press_maybe(
                self.endpoint
                    .allows(date)
                    .then_some(Message::Calendar(Event::Choose(self.endpoint, date))),
            )
            .into()
    }
}

fn parse(value: &str) -> Option<Date> {
    value.trim().parse().ok()
}

pub(super) fn update(
    popup: &mut Option<Popup>,
    draft: &Draft,
    event: Event,
    today: impl FnOnce() -> Date,
) -> Option<Message> {
    if let Event::Toggle(endpoint) = event {
        *popup = if popup.is_some_and(|open| open.endpoint == endpoint) {
            None
        } else {
            let today = today();
            Some(Popup {
                endpoint,
                today,
                cursor: parse(draft.date_text(endpoint)).unwrap_or(today),
            })
        };
        return None;
    }
    let open = popup.as_mut()?;
    match event {
        Event::Move(endpoint, step) if open.endpoint == endpoint => {
            if let Some(date) = open.next(step) {
                open.cursor = date;
            }
        }
        Event::Choose(endpoint, date) if open.endpoint == endpoint && endpoint.allows(date) => {
            *popup = None;
            let value = date.to_string();
            return (value != draft.date_text(endpoint)).then(|| endpoint.edit(value));
        }
        Event::Dismiss(endpoint) if open.endpoint == endpoint => *popup = None,
        _ => {}
    }
    None
}

pub(super) fn entry<'a>(
    endpoint: Endpoint,
    scope: &Id,
    value: &str,
    popup: Option<Popup>,
    input: Element<'a, Message>,
    enabled: bool,
) -> Element<'a, Message> {
    let popup = popup.filter(|popup| enabled && popup.is_for(endpoint));
    let label = endpoint.trigger_label();
    let message = Message::Calendar(Event::Toggle(endpoint));
    let mut node = accessibility::named(Role::Button, label);
    node.set_expanded(popup.is_some());
    let icon = ToolIcon::Calendar
        .widget(true, 16, None)
        .style(|theme, _| svg::Style {
            color: Some(theme.palette().text),
        });
    let trigger = accessibility::keyboard_press(
        button(icon)
            .style(dialog_design::form_button)
            .padding([5, 8])
            .on_press_maybe(enabled.then(|| message.clone()))
            .into(),
        match endpoint {
            Endpoint::From => 890,
            Endpoint::Until => 891,
            Endpoint::JournalExpiry => 910,
        },
        node,
        endpoint.trigger_id(scope),
        enabled.then_some(message),
        true,
    );
    let trigger = tooltip(trigger, text(label).size(12), tooltip::Position::Top);
    native_popup::popover_with_keyboard(
        container(row![input, trigger].align_y(Alignment::Center))
            .width(242)
            .into(),
        popup.map(|open| open.view(parse(value))),
        Message::Calendar(Event::Dismiss(endpoint)),
        move |key, modifiers| popup.and_then(|open| open.keyboard(key, modifiers)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(
        popup: &mut Option<Popup>,
        draft: &mut Draft,
        event: Event,
        today: impl FnOnce() -> Date,
    ) -> bool {
        match update(popup, draft, event, today) {
            Some(Message::Edit(field, value)) => draft.set(field, value),
            Some(Message::AutomationJournal(event)) => draft.automation_journal.edit(event),
            None => return false,
            _ => panic!("expected date edit"),
        }
        true
    }

    #[test]
    fn calendar_navigation_keeps_the_date_draft_until_a_day_is_chosen() {
        let today = || Date::constant(2026, 12, 6);
        let mut draft = Draft::default();
        draft.set(Field::From, "2028-02-29".into());
        let mut popup = None;
        assert!(!apply(
            &mut popup,
            &mut draft,
            Event::Toggle(Endpoint::From),
            today
        ));
        let open = popup.unwrap();
        assert_eq!(open.cursor, Date::constant(2028, 2, 29));
        assert_eq!(
            open.next(Step::Years(-1)),
            Some(Date::constant(2027, 2, 28))
        );
        assert!(matches!(
            open.keyboard(&Key::Named(Named::Tab), Modifiers::SHIFT),
            Some(Message::Traverse(true))
        ));
        let Some(Message::Calendar(event)) =
            open.keyboard(&Key::Named(Named::ArrowLeft), Modifiers::empty())
        else {
            panic!("expected keyboard date navigation");
        };
        assert!(!apply(&mut popup, &mut draft, event, today));
        assert_eq!(popup.unwrap().cursor, Date::constant(2028, 2, 28));
        assert_eq!(draft.date_text(Endpoint::From), "2028-02-29");
        assert!(!apply(
            &mut popup,
            &mut draft,
            Event::Dismiss(Endpoint::From),
            today
        ));
        assert!(popup.is_none());

        assert!(!apply(
            &mut popup,
            &mut draft,
            Event::Toggle(Endpoint::Until),
            today
        ));
        assert_eq!(popup.unwrap().cursor, today());
        assert!(!apply(
            &mut popup,
            &mut draft,
            Event::Choose(Endpoint::From, today()),
            today
        ));
        assert_eq!(draft.date_text(Endpoint::Until), "");
        assert!(apply(
            &mut popup,
            &mut draft,
            Event::Choose(Endpoint::Until, Date::constant(2028, 4, 15)),
            today
        ));
        assert!(popup.is_none());
        assert_eq!(draft.date_text(Endpoint::From), "2028-02-29");
        assert_eq!(draft.date_text(Endpoint::Until), "2028-04-15");
        assert!(!apply(
            &mut popup,
            &mut draft,
            Event::Toggle(Endpoint::Until),
            today
        ));
        let Some(Message::Calendar(event)) = popup
            .unwrap()
            .keyboard(&Key::Named(Named::Enter), Modifiers::empty())
        else {
            panic!("expected keyboard date selection");
        };
        assert!(!apply(&mut popup, &mut draft, event, today));
        assert!(popup.is_none());
        assert_eq!(
            Popup {
                cursor: Date::MIN,
                ..open
            }
            .next(Step::Days(-1)),
            None
        );
        assert_eq!(
            Popup {
                cursor: Date::MAX,
                ..open
            }
            .next(Step::Months(1)),
            None
        );
    }
}
