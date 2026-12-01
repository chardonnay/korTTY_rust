use std::fmt;

use iced::widget::{Id, column, pick_list, row, slider, text, text_input};
use iced::{Alignment, Element, Length};
use iced_runtime::accessibility::{self as native, Action, ActionData, NodeId, Role};

use crate::terminal_effects::{Effect, Selection, Speed};
use crate::workspace::dialog_design::accessibility;

pub(crate) struct EffectDraft {
    pub(crate) effect: Option<Effect>,
    speed: Speed,
    speed_input: String,
    speed_input_focus: Id,
}

impl Default for EffectDraft {
    fn default() -> Self {
        Self::new(None)
    }
}

impl EffectDraft {
    pub(crate) fn new(selection: Option<Selection>) -> Self {
        Self::with_default(selection, Speed::DEFAULT)
    }

    pub(crate) fn with_default(selection: Option<Selection>, default: Speed) -> Self {
        let speed = selection.map_or(default, |selection| selection.speed);
        Self {
            effect: selection.map(|selection| selection.effect),
            speed,
            speed_input: speed.to_string(),
            speed_input_focus: Id::unique(),
        }
    }

    pub(crate) fn set_speed(&mut self, value: String) {
        if value.len() <= 24
            && value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || byte == b'.')
            && value.bytes().filter(|&byte| byte == b'.').count() <= 1
        {
            if let Some(speed) = parse_speed(&value) {
                self.speed = speed;
            }
            self.speed_input = value;
        }
    }

    pub(crate) fn selection(&self) -> Option<Selection> {
        self.effect.map(|effect| Selection {
            effect,
            speed: self.speed,
        })
    }

    pub(crate) fn connection_view<M: Clone + 'static>(
        &self,
        available: &[Effect],
        picker_id: Id,
        select: fn(Option<Effect>) -> M,
        set_speed: fn(String) -> M,
    ) -> Element<'_, M> {
        let enabled = self
            .effect
            .is_some_and(|effect| available.contains(&effect));
        let choices: Vec<_> = std::iter::once(EffectChoice(None))
            .chain(available.iter().map(|&effect| EffectChoice(Some(effect))))
            .collect();
        const EFFECT_PICKER: u64 = 1 << 47;
        let picker = pick_list(choices, Some(EffectChoice(self.effect)), move |choice| {
            select(choice.0)
        })
        .text_size(13)
        .width(220)
        .keyboard_navigation(picker_id)
        .accessibility(
            NodeId(EFFECT_PICKER),
            "Terminal effect",
            NodeId(EFFECT_PICKER + 1),
            NodeId(EFFECT_PICKER + 2),
        );
        let speed = self.speed;
        let slider_value = speed.multiplier().min(10.0);
        let scale = slider(1.0..=10.0, slider_value, move |value: f64| {
            set_speed(value.to_string())
        })
        .width(180)
        .disabled(!enabled)
        .style(move |theme: &iced::Theme, status| {
            let mut style = slider::default(theme, status);
            if !enabled {
                let muted = theme.extended_palette().background.strong.color;
                style.rail.backgrounds = (muted.into(), muted.into());
                style.handle.background = muted.into();
                style.handle.border_color = muted;
            }
            style
        });
        let scale = speed_slider(scale.into(), slider_value, enabled.then_some(set_speed));
        let speed_edit = enabled.then_some(set_speed);
        let speed_input = accessibility::text_value(
            text_input("1–99", &self.speed_input)
                .id(self.speed_input_focus.clone())
                .size(13)
                .on_input_maybe(speed_edit)
                .on_submit_maybe(enabled.then(|| set_speed(speed.to_string())))
                .width(68)
                .into(),
            369,
            "Animation speed multiplier",
            self.speed_input_focus.clone(),
            &self.speed_input,
            speed_edit,
        );
        let controls = column![
            text(format!("Animation Speed: {speed:.2}x"))
                .size(12)
                .style(text::secondary),
            row![scale, speed_input,]
                .spacing(8)
                .align_y(Alignment::Center),
            (enabled && parse_speed(&self.speed_input).is_none())
                .then(|| effect_notice(370, "Enter a speed from 1 to 99.")),
        ]
        .spacing(5);
        column![
            row![text("Terminal Effect").size(13).width(100), picker]
                .spacing(8)
                .align_y(Alignment::Center),
            row![text("Animation Speed").size(13).width(100), controls]
                .spacing(8)
                .align_y(Alignment::Center),
            self.effect
                .filter(|effect| !available.contains(effect))
                .map(|_| effect_notice(371, "This saved effect is disabled.")),
        ]
        .spacing(10)
        .into()
    }

    pub(crate) fn view<M: Clone + 'static>(
        &self,
        available: &[Effect],
        select: fn(Option<Effect>) -> M,
        set_speed: fn(String) -> M,
    ) -> Element<'_, M> {
        let choices: Vec<_> = std::iter::once(EffectChoice(None))
            .chain(available.iter().map(|&effect| EffectChoice(Some(effect))))
            .collect();
        let effect = pick_list(choices, Some(EffectChoice(self.effect)), move |choice| {
            select(choice.0)
        })
        .width(Length::Fill);
        let mut section = column![effect].spacing(6);

        if let Some(effect) = self.effect {
            if available.contains(&effect) {
                let speed = self.speed;
                section = section.push(text(format!("Animation Speed · {speed:.2}x")).size(14));
                section = section.push(
                    row![
                        slider(
                            1.0..=10.0,
                            speed.multiplier().min(10.0),
                            move |speed: f64| { set_speed(speed.to_string()) }
                        ),
                        text_input("1–99", &self.speed_input)
                            .on_input(set_speed)
                            .on_submit(set_speed(speed.to_string()))
                            .width(84),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                );
                if parse_speed(&self.speed_input).is_none() {
                    section = section.push(text("Enter a speed from 1 to 99.").size(13));
                }
            } else {
                section = section.push(text("This saved effect is disabled.").size(13));
            }
        }
        section.into()
    }
}

fn effect_notice<M: 'static>(id: u64, label: &'static str) -> Element<'static, M> {
    native::control(
        text(label).size(12).into(),
        NodeId(id),
        accessibility::named(Role::Label, label),
        None,
        |_| None,
    )
}

fn speed_slider<'a, M: 'a>(
    content: Element<'a, M>,
    value: f64,
    edit: Option<fn(String) -> M>,
) -> Element<'a, M> {
    let mut node = accessibility::named(Role::Slider, "Animation speed slider");
    node.set_numeric_value(value);
    node.set_min_numeric_value(1.0);
    node.set_max_numeric_value(10.0);
    node.set_numeric_value_step(1.0);
    if edit.is_some() {
        node.add_action(Action::SetValue);
        if value < 10.0 {
            node.add_action(Action::Increment);
        }
        if value > 1.0 {
            node.add_action(Action::Decrement);
        }
    } else {
        node.set_disabled();
    }
    native::control(content, NodeId(368), node, None, move |request| {
        let next = match (request.action, request.data) {
            (Action::Increment, _) => (value + 1.0).min(10.0),
            (Action::Decrement, _) => (value - 1.0).max(1.0),
            (Action::SetValue, Some(ActionData::NumericValue(value))) => value,
            (Action::SetValue, Some(ActionData::Value(value))) => value.parse().ok()?,
            _ => return None,
        };
        let edit = edit?;
        (1.0..=10.0).contains(&next).then(|| edit(next.to_string()))
    })
}

fn parse_speed(value: &str) -> Option<Speed> {
    Speed::try_from(value.parse::<f64>().ok()?).ok()
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct EffectChoice(Option<Effect>);

impl fmt::Display for EffectChoice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0.map_or("None", Effect::name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::advanced::clipboard;
    use iced::{Event, Font, Point, Renderer, Size, mouse};
    use iced_runtime::{UserInterface, user_interface::Cache};

    #[test]
    fn native_speed_controls_require_an_available_effect_and_keep_distinct_ranges() {
        use iced_runtime::accessibility::{ActionRequest, Dispatch, Snapshot, TreeId};

        let draft = EffectDraft {
            effect: Some(Effect::DigitalRain),
            ..EffectDraft::default()
        };
        let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
        for allowed in [false, true] {
            let effects: &[_] = if allowed { &[Effect::DigitalRain] } else { &[] };
            let mut interface = UserInterface::build(
                draft.connection_view(effects, Id::unique(), |_| String::new(), |value| value),
                Size::new(490.0, 190.0),
                Cache::default(),
                &mut renderer,
            );
            let mut snapshot = Snapshot::default();
            interface.operate(&renderer, &mut snapshot);
            let nodes = snapshot.finish("Terminal effect", 1.0).nodes;
            let slider = nodes
                .iter()
                .find(|(_, node)| node.label() == Some("Animation speed slider"))
                .unwrap();
            let value = nodes
                .iter()
                .find(|(_, node)| node.label() == Some("Animation speed multiplier"))
                .unwrap();
            assert_eq!(slider.1.max_numeric_value(), Some(10.0));
            assert_eq!(slider.1.is_disabled(), !allowed);
            assert_eq!(value.1.is_disabled(), !allowed);
            let notice = nodes
                .iter()
                .find(|(_, node)| node.label() == Some("This saved effect is disabled."));
            assert_eq!(
                notice.and_then(|(_, node)| node.value()),
                (!allowed).then_some("This saved effect is disabled.")
            );

            for (target_node, data, expected) in [
                (slider.0, ActionData::NumericValue(8.0), Some("8")),
                (slider.0, ActionData::NumericValue(11.0), None),
                (value.0, ActionData::Value("42.5".into()), Some("42.5")),
            ] {
                let mut dispatch = Dispatch::new(ActionRequest {
                    action: Action::SetValue,
                    target_node,
                    data: Some(data),
                    target_tree: TreeId::ROOT,
                });
                interface.operate(&renderer, &mut dispatch);
                assert_eq!(dispatch.finish().0, allowed);
                let mut messages = Vec::new();
                interface.update(
                    &[Event::Window(iced::window::Event::RedrawRequested(
                        std::time::Instant::now(),
                    ))],
                    mouse::Cursor::Unavailable,
                    &mut renderer,
                    &mut clipboard::Null,
                    &mut messages,
                );
                assert_eq!(
                    messages.first().map(String::as_str),
                    if allowed { expected } else { None }
                );
            }
        }
    }

    #[test]
    fn disabled_speed_slider_ignores_input_and_enabled_slider_changes_value() {
        for disabled in [true, false] {
            let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
            let control: slider::Slider<'_, f64, f64, iced::Theme> =
                slider(1.0..=10.0, 1.0, |value: f64| value)
                    .width(180)
                    .disabled(disabled);
            let mut interface: UserInterface<'_, f64, iced::Theme, Renderer> = UserInterface::build(
                control,
                Size::new(180.0, 30.0),
                Cache::default(),
                &mut renderer,
            );
            let mut messages = Vec::new();
            interface.update(
                &[
                    Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                    Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
                ],
                mouse::Cursor::Available(Point::new(160.0, 10.0)),
                &mut renderer,
                &mut clipboard::Null,
                &mut messages,
            );
            if disabled {
                assert!(messages.is_empty());
            } else {
                assert!(messages.iter().any(|value| *value > 1.0));
            }
        }
    }

    #[test]
    fn connection_effect_picker_can_be_opened_and_selected_with_the_keyboard() {
        use crate::settings_search::test_input;
        use iced::advanced::widget::operation::focusable;
        use iced::keyboard::{Key, key::Named};
        use iced_runtime::{Action, task};
        #[derive(Clone, Debug)]
        enum Event {
            Select(Option<Effect>),
            Speed,
        }
        let draft = EffectDraft::default();
        let id = Id::unique();
        let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
        let mut interface = UserInterface::build(
            draft.connection_view(&Effect::ALL, id.clone(), Event::Select, |_| Event::Speed),
            Size::new(450.0, 180.0),
            Cache::default(),
            &mut renderer,
        );
        test_input::apply(
            &mut interface,
            &renderer,
            task::effect(Action::widget(focusable::focus(id))),
        );
        assert!(
            test_input::press(
                &mut interface,
                &mut renderer,
                Key::Named(Named::Space),
                None
            )
            .is_empty()
        );
        assert!(
            test_input::press(
                &mut interface,
                &mut renderer,
                Key::Named(Named::ArrowDown),
                None
            )
            .is_empty()
        );
        let messages = test_input::press(
            &mut interface,
            &mut renderer,
            Key::Named(Named::Enter),
            None,
        );
        assert!(matches!(
            messages.as_slice(),
            [Event::Select(Some(Effect::AmberCrt90))]
        ));
    }
}
