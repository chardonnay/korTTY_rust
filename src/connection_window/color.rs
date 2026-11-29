use iced::widget::{Id, button, checkbox, column, row, text, text_input};
use iced::{Alignment, Element};

use crate::connection_store::TabColor;

#[derive(Clone)]
pub(super) struct ColorDraft {
    enabled: bool,
    input: String,
}

impl ColorDraft {
    pub(super) fn new(saved: Option<TabColor>, inherited: Option<TabColor>) -> Self {
        Self {
            enabled: saved.is_some(),
            input: saved
                .or(inherited)
                .unwrap_or(TabColor::PRESETS[0].0)
                .to_string(),
        }
    }

    pub(super) fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub(super) fn enabled(&self) -> bool {
        self.enabled
    }

    pub(super) fn picker_color(&self) -> crate::terminal_theme::Rgb {
        TabColor::parse(&self.input)
            .unwrap_or(TabColor::PRESETS[0].0)
            .rgb()
    }

    pub(super) fn set_input(&mut self, input: String) -> bool {
        if !self.enabled {
            return false;
        }
        let input = if input.len() <= 32 {
            input
        } else {
            String::new()
        };
        if self.input == input {
            return false;
        }
        self.input = input;
        true
    }

    pub(super) fn value(&self) -> Result<Option<TabColor>, &'static str> {
        self.enabled
            .then(|| TabColor::parse(&self.input).ok_or("Enter a tab color as #RGB or #RRGGBB."))
            .transpose()
    }

    pub(super) fn view<'a, M: Clone + 'a>(
        &'a self,
        label: &'static str,
        enable: impl Fn(bool) -> M + 'a,
        input: impl Fn(String) -> M + 'a,
        ids: [Id; 2],
    ) -> Element<'a, M> {
        let presets =
            TabColor::PRESETS
                .into_iter()
                .fold(row![].spacing(4), |row, (color, label)| {
                    let message = self.enabled.then(|| input(color.to_string()));
                    let content = button(
                        row![text("●").color(color.color()), text(label).size(12)].spacing(4),
                    )
                    .style(button::secondary)
                    .on_press_maybe(message.clone())
                    .into();
                    row.push(
                        crate::workspace::dialog_design::keyboard_table::action_with_id(
                            content,
                            message,
                            true,
                            Some(Id::from(format!("{:?}-preset-{label}", ids[0]))),
                        ),
                    )
                });
        let toggle = enable(!self.enabled);
        let toggle_view = checkbox(self.enabled).label(label).on_toggle(enable).into();
        let toggle_view = crate::workspace::dialog_design::keyboard_table::action_with_id(
            toggle_view,
            Some(toggle),
            false,
            Some(ids[0].clone()),
        );
        let field = text_input("#RRGGBB", &self.input)
            .id(ids[1].clone())
            .on_input_maybe(self.enabled.then_some(input))
            .width(125);
        column![
            toggle_view,
            row![
                field,
                self.value()
                    .ok()
                    .flatten()
                    .map(|color| text("●").color(color.color())),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            presets.wrap(),
        ]
        .spacing(6)
        .into()
    }
}
