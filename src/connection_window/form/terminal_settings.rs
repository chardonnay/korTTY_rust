use super::*;
use iced::widget::{column, container};

const TAB_COLOR_LABEL: &str = "Mark this connection's tabs with a color";

impl Draft {
    pub(super) fn settings_page<'a>(
        &'a self,
        choices: &ViewChoices<'_>,
        inherited: Option<(&str, IsolationLevel)>,
    ) -> Element<'a, Message> {
        let (level, source) = if self.protocol() == ProtocolKind::Local {
            self.protocols.local.protocol_isolation().resolve(
                choices.local_isolation_default,
                inherited,
                choices.isolation.1,
            )
        } else {
            resolve_isolation(
                choices.isolation.0,
                inherited,
                self.isolation.0,
                None,
                false,
                choices.isolation.1,
            )
        };
        let isolation: Element<'_, Message> = if self.protocol() == ProtocolKind::Local {
            PickerControl::SessionIsolation
                .bind(
                    pick_list(
                        crate::session_security::LocalIsolation::ALL,
                        Some(self.protocols.local.protocol_isolation()),
                        |value| Message::Local(super::super::local::Edit::Isolation(value)),
                    )
                    .width(280)
                    .text_size(13)
                    .keyboard_navigation(self.ids.behavior_isolation.clone()),
                )
                .into()
        } else {
            PickerControl::SessionIsolation
                .bind(
                    pick_list(IsolationChoice::ALL, Some(self.isolation), |value| {
                        Message::Edit(Edit::Isolation(value))
                    })
                    .width(280)
                    .text_size(13)
                    .keyboard_navigation(self.ids.behavior_isolation.clone()),
                )
                .into()
        };
        let paste_choice = |mode| PasteChoice {
            mode,
            default: choices.default_paste_warning,
        };
        let paste_choices: Vec<_> = std::iter::once(None)
            .chain(PasteWarningMode::ALL.map(Some))
            .map(paste_choice)
            .collect();
        let paste_warning = PickerControl::PasteWarning.bind(
            pick_list(
                paste_choices,
                Some(paste_choice(self.paste_warning)),
                |choice| Message::Edit(Edit::PasteWarning(choice.mode)),
            )
            .width(280)
            .text_size(13)
            .keyboard_navigation(self.ids.behavior_paste.clone()),
        );
        let own = self.own_terminal_settings;
        let defaults = &choices.terminal_style;
        let terminal_edit = |edit| Message::Edit(Edit::Terminal(edit));
        let additional = Message::Edit(Edit::ShowAdditionalTerminalSettings(
            !self.show_additional_terminal_settings,
        ));
        let additional_label = if self.show_additional_terminal_settings {
            "Hide additional terminal settings"
        } else {
            "Show additional terminal settings"
        };
        let mut additional_node = accessibility::named(Role::Button, additional_label);
        additional_node.set_expanded(self.show_additional_terminal_settings);
        let incognito = choices
            .incognito_allowed
            .then(|| Message::Edit(Edit::Incognito(!self.incognito)));
        let mut incognito_node =
            accessibility::checked(Role::CheckBox, "Incognito session", self.incognito);
        if !choices.incognito_allowed {
            incognito_node.set_description("Disabled by managed policy");
        }
        let incognito = accessibility::keyboard_press(
            checkbox(self.incognito)
                .label(if choices.incognito_allowed {
                    "Incognito session"
                } else {
                    "Incognito session · managed policy"
                })
                .text_size(13)
                .style(dialog_design::form_checkbox)
                .on_toggle_maybe(
                    choices
                        .incognito_allowed
                        .then_some(|value| Message::Edit(Edit::Incognito(value))),
                )
                .into(),
            323,
            incognito_node,
            self.ids.behavior_incognito.clone(),
            incognito,
            false,
        );
        let tab_color_enabled = self.tab_color.enabled();
        let tab_color = accessibility::keyboard_press(
            checkbox(tab_color_enabled)
                .label(TAB_COLOR_LABEL)
                .text_size(13)
                .style(dialog_design::form_checkbox)
                .on_toggle(|enabled| Message::Edit(Edit::UseTabColor(enabled)))
                .into(),
            320,
            accessibility::checked(Role::CheckBox, TAB_COLOR_LABEL, tab_color_enabled),
            self.ids.behavior_tab_color.clone(),
            Some(Message::Edit(Edit::UseTabColor(!tab_color_enabled))),
            false,
        );
        let style = container(
            column![
                self.terminal
                    .ssh_style_view(&self.color_picker, choices.themes, defaults, own)
                    .map(Message::Edit),
                rule::horizontal(1),
                self.terminal
                    .ssh_close_confirmation_view(defaults, own)
                    .map(terminal_edit),
                self.terminal.ssh_checkbox(
                    terminal_overrides::ssh_style::StyleSwitch::Timestamps,
                    self.command_timestamps,
                    defaults.command_timestamps.unwrap_or(false),
                    own,
                    |value| Message::Edit(Edit::CommandTimestamps(value)),
                ),
            ]
            .spacing(10),
        )
        .padding(10)
        .max_width(330);
        let behavior = container(column![
            behavior_row("Tab color", row![
                tooltip(
                    tab_color, text("Hover over the tab to see its color."), tooltip::Position::Bottom,
                ),
                self.color_picker.view(ColorTarget::Tab, Some(self.tab_color.picker_color()), tab_color_enabled)
                    .map(|edit| Message::Edit(Edit::ColorPicker(edit))),
            ].spacing(10).align_y(Alignment::Center).width(Length::Fill).wrap()),
            behavior_row("Keyword highlighting",
                container(self.terminal.ssh_highlight_picker(&choices.highlighting, self.ids.behavior_highlight.clone()).map(terminal_edit)).width(280)),
            behavior_row("Warn about multi-line pastes",
                tooltip(paste_warning,
                text("Use the default follows Settings → Terminal → Paste Protection. Off also turns off control-character warnings."), tooltip::Position::Bottom)),
            (choices.minimum_paste_warning != PasteWarningMode::Off).then(|| {
                text(format!("Organization minimum · {}", choices.minimum_paste_warning)).size(12)
            }),
            self.terminal.ssh_paste_delay_view(choices.default_paste_line_delay_ms).map(terminal_edit),
            heading("Session isolation"),
            behavior_row("Isolation", isolation),
            row![iced::widget::space::horizontal().width(160), text(format!("Effective isolation · {level} · {source}")).size(12)].spacing(8),
            self.terminal.strict_mode_view().map(terminal_edit),
            row![iced::widget::space::horizontal().width(160), incognito].spacing(8),
        ].spacing(10)).padding(10);
        let mut editor = column![
            self.terminal_settings_source(defaults),
            text("These settings override the global settings only for this connection.").size(13),
            style,
            rule::horizontal(1),
            heading("Terminal behavior"),
            behavior,
        ]
        .spacing(15);
        if let Some(effects) = choices.terminal_effects {
            editor = editor.push(
                column![
                    rule::horizontal(1),
                    heading("Terminal Effect"),
                    container(self.terminal_effect.connection_view(
                        effects,
                        self.ids.behavior_effect.clone(),
                        |effect| Message::Edit(Edit::TerminalEffect(effect)),
                        |speed| Message::Edit(Edit::TerminalEffectSpeed(speed)),
                    ))
                    .padding(10),
                ]
                .spacing(6),
            );
        }
        editor = editor
            .push(rule::horizontal(1))
            .push(accessibility::keyboard_press(
                button(additional_label)
                    .style(dialog_design::secondary_button)
                    .on_press(additional.clone())
                    .into(),
                324,
                additional_node,
                self.ids.behavior_additional.clone(),
                Some(additional),
                true,
            ))
            .push(self.show_additional_terminal_settings.then(|| {
                container(
                    column![
                        self.terminal.ssh_launch_size_view().map(terminal_edit),
                        self.terminal
                            .ssh_additional_style_view(defaults, own)
                            .map(terminal_edit),
                    ]
                    .spacing(10),
                )
                .padding(10)
            }));
        editor.into()
    }

    fn terminal_settings_source(&self, defaults: &TerminalStyle) -> Element<'_, Message> {
        use crate::workspace::dialog_design::accessibility;
        use iced::keyboard::{Key, key::Named};
        use iced_runtime::accessibility::Role;
        use keyboard_table::TableKey;

        let own = self.own_terminal_settings;
        let global = Message::Edit(Edit::UseOwnTerminalSettings(None));
        let custom = Message::Edit(Edit::UseOwnTerminalSettings(Some(Box::new(
            defaults.clone(),
        ))));
        let global_radio = radio("Use the global terminal settings", false, Some(own), {
            let global = global.clone();
            move |_| global.clone()
        })
        .text_size(13)
        .style(dialog_design::form_radio)
        .size(16);
        let custom_radio = radio("Own settings for this connection", true, Some(own), {
            let custom = custom.clone();
            move |_| custom.clone()
        })
        .text_size(13)
        .style(dialog_design::form_radio)
        .size(16);
        let group = self.ids.terminal_settings_source.clone();
        let global_radio = accessibility::press(
            global_radio.into(),
            20,
            accessibility::checked(Role::RadioButton, "Use the global terminal settings", !own),
            (!own).then(|| group.clone()),
            Some(global.clone()),
        );
        let custom_radio = accessibility::press(
            custom_radio.into(),
            21,
            accessibility::checked(Role::RadioButton, "Own settings for this connection", own),
            own.then(|| group.clone()),
            Some(custom.clone()),
        );
        keyboard_table::view_with_id(
            column![global_radio, custom_radio].spacing(15).into(),
            group,
            move |key, modifiers, _| {
                if !modifiers.is_empty() {
                    return TableKey::Ignored;
                }
                match key {
                    Key::Named(Named::ArrowDown | Named::ArrowRight) => {
                        TableKey::Handled(Some(custom.clone()))
                    }
                    Key::Named(Named::ArrowUp | Named::ArrowLeft) => {
                        TableKey::Handled(Some(global.clone()))
                    }
                    Key::Named(Named::Space) => TableKey::Handled(None),
                    _ => TableKey::Ignored,
                }
            },
        )
    }
}

fn heading(label: &'static str) -> Element<'static, Message> {
    text(label)
        .size(13)
        .font(dialog_design::ui_font(iced::font::Weight::Bold))
        .into()
}

fn behavior_row<'a>(
    label: &'static str,
    control: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    row![text(label).size(13).width(160), control.into()]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
}
