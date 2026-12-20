//! Responsive rule-set library, editor and local terminal preview.

use iced::widget::{
    button, checkbox, column, container, pick_list, responsive, row, rule, scrollable, space, text,
    text_editor, text_input,
};
use iced::{Alignment, Element, Font, Length, Size};

use super::*;
use crate::workspace::dialog_design;

impl Workspace {
    pub(in crate::workspace) fn highlight_view(
        &self,
        id: window::Id,
    ) -> Option<Element<'_, Desktop>> {
        let dialog = self.highlight.dialogs.get(&id)?;
        let send = move |edit| Desktop::Highlight(Message::Edit(id, edit));
        if dialog.confirm_close {
            return Some(
                column![
                    text("Discard unsaved highlighting changes?").size(14),
                    row![
                        space::horizontal(),
                        dialog_design::secondary_action("Keep editing").on_press(send(Edit::Keep)),
                        button("Discard").on_press(send(Edit::Discard))
                    ],
                ]
                .padding(20)
                .spacing(12)
                .into(),
            );
        }
        Some(responsive(move |size| self.highlight_editor(id, dialog, size)).into())
    }

    fn highlight_editor<'a>(
        &'a self,
        id: window::Id,
        dialog: &'a Dialog,
        size: Size,
    ) -> Element<'a, Desktop> {
        let send = move |edit| Desktop::Highlight(Message::Edit(id, edit));
        let compact = size.width < 740.0 || size.height < 625.0;
        let body: Element<'_, Desktop> = if dialog.show_options {
            scrollable(container(self.highlight_options(id, dialog)).padding([0, 10]))
                .height(Length::Fill)
                .into()
        } else if compact {
            let sets = set_picker(id, dialog);
            let form = self.highlight_form(id, dialog, size.width - 40.0);
            let preview = self.highlight_preview(id, dialog, size.width < 620.0);
            scrollable(container(column![sets, form, preview].spacing(10)).padding([0, 8]))
                .height(Length::Fill)
                .into()
        } else {
            let sets = set_library(id, dialog);
            let form = scrollable(
                container(self.highlight_form(id, dialog, size.width - 300.0)).padding([0, 8]),
            )
            .height(Length::Fill);
            column![
                row![sets, form].spacing(6).height(Length::Fill),
                rule::horizontal(1),
                self.highlight_preview(id, dialog, false)
            ]
            .spacing(8)
            .height(Length::Fill)
            .into()
        };
        column![
            body,
            rule::horizontal(1),
            row![
                dialog_design::secondary_action(if dialog.show_options {
                    "Rule sets"
                } else {
                    "Preferences and import/export"
                })
                .on_press(send(Edit::Options(!dialog.show_options))),
                space::horizontal(),
                dialog_design::secondary_action("Cancel").on_press(send(Edit::Close)),
                button(text("Save").size(13))
                    .padding([6, 12])
                    .on_press_maybe(dialog.problem().is_none().then(|| send(Edit::Save))),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .wrap(),
            dialog.problem().map(|problem| text(problem).size(12)),
            dialog.notice.as_ref().map(|notice| text(notice).size(12)),
        ]
        .padding(12)
        .spacing(7)
        .height(Length::Fill)
        .into()
    }

    fn highlight_form<'a>(
        &'a self,
        id: window::Id,
        dialog: &'a Dialog,
        width: f32,
    ) -> Element<'a, Desktop> {
        let send = move |edit| Desktop::Highlight(Message::Edit(id, edit));
        let Some(set) = dialog.selected() else {
            return text("Select a rule set.").size(13).into();
        };
        let editable = !set.id.starts_with("builtin.");
        let mut rows = column![].spacing(1);
        for (index, item) in set.rules.iter().enumerate() {
            let check = dialog.preview.rule(index);
            let status = if check.is_some_and(|check| check.problem.is_some()) {
                "Invalid"
            } else if !item.enabled {
                "Off"
            } else {
                "OK"
            };
            let action = match item.action {
                Action::None => "—",
                Action::Notify => "Notify",
                Action::RunSnippet(_) => "Snippet",
            };
            let appearance = dialog.session.map_or_else(
                || self.terminal_base_appearance(None),
                |session| self.pane_appearance(session),
            );
            let label = text(&item.pattern)
                .font(Font::MONOSPACE)
                .size(12)
                .width(Length::Fill)
                .wrapping(text::Wrapping::None);
            let color = item.foreground.as_deref().and_then(|value| {
                if let Some(index) = value
                    .strip_prefix("ansi:")
                    .and_then(|value| value.parse::<u8>().ok())
                {
                    let [r, g, b] = appearance.palette.rgb(index);
                    Some(iced::Color::from_rgb8(r, g, b))
                } else {
                    None
                }
            });
            rows = rows.push(
                button(
                    row![
                        text(if item.enabled { "✓" } else { "" }).size(13).width(30),
                        container(if let Some(color) = color {
                            label.color(color)
                        } else {
                            label
                        })
                        .width(Length::Fill)
                        .clip(true),
                        text(if item.whole_line { "Line" } else { "Match" })
                            .size(12)
                            .width(65),
                        text(action).size(12).width(60),
                        text(check.map_or(0, |check| check.hits)).size(12).width(34),
                        text(status).size(12).width(45),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([4, 6])
                .style(move |theme, state| {
                    dialog_design::table_button(theme, state, dialog.rule == index)
                })
                .on_press(send(Edit::Rule(index))),
            );
        }
        let header = container(
            row![
                heading("On", 30),
                text("Pattern")
                    .size(13)
                    .font(dialog_design::ui_font(iced::font::Weight::Bold))
                    .width(Length::Fill),
                heading("Applies to", 65),
                heading("Action", 60),
                heading("Hits", 34),
                heading("Check", 45)
            ]
            .spacing(5),
        )
        .padding([5, 6])
        .width(Length::Fill)
        .style(dialog_design::header);
        let grid = column![header, scrollable(rows).height(145)].width(Length::Fill);
        let table: Element<'_, Desktop> = if width < 510.0 {
            scrollable(container(grid).width(510))
                .direction(scrollable::Direction::Horizontal(
                    scrollable::Scrollbar::new().width(8).scroller_width(8),
                ))
                .height(175)
                .width(Length::Fill)
                .into()
        } else {
            grid.into()
        };
        let mut form = column![
            row![
                text("Rule set name:").size(13).width(110),
                text_input("Rule set name", &set.name)
                    .size(13)
                    .padding([5, 8])
                    .style(dialog_design::form_input)
                    .on_input_maybe(editable.then_some(move |value| send(Edit::Name(value))))
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            (!editable)
                .then(
                    || text("Built-in rule sets are read-only. Duplicate to edit a copy.").size(12)
                ),
            text("Rules")
                .size(13)
                .font(dialog_design::ui_font(iced::font::Weight::Bold)),
            table,
            row![
                dialog_design::secondary_action("Add rule").on_press_maybe(
                    (editable && set.rules.len() < engine::MAX_RULES).then(|| send(Edit::AddRule))
                ),
                dialog_design::secondary_action("Remove rule").on_press_maybe(
                    (editable && !set.rules.is_empty()).then(|| send(Edit::DeleteRule))
                ),
                dialog_design::secondary_action("Move up").on_press_maybe(
                    (editable && dialog.rule > 0).then(|| send(Edit::MoveRule(true)))
                ),
                dialog_design::secondary_action("Move down").on_press_maybe(
                    (editable && dialog.rule + 1 < set.rules.len())
                        .then(|| send(Edit::MoveRule(false)))
                ),
            ]
            .spacing(5)
            .wrap(),
            text("Rules apply from top to bottom. The upper rule wins when two rules match.")
                .size(12),
        ]
        .spacing(7);
        if let Some(item) = set.rules.get(dialog.rule) {
            let flag = |which, label, value| {
                checkbox(value)
                    .label(label)
                    .size(15)
                    .text_size(13)
                    .style(dialog_design::form_checkbox)
                    .on_toggle_maybe(
                        editable.then_some(move |value| send(Edit::Flag(which, value))),
                    )
            };
            let action = match &item.action {
                Action::None => TriggerAction::None,
                Action::Notify => TriggerAction::Notify,
                Action::RunSnippet(_) => TriggerAction::Snippet,
            };
            let action_field: Element<'_, Desktop> = if editable {
                pick_list(
                    [
                        TriggerAction::None,
                        TriggerAction::Notify,
                        TriggerAction::Snippet,
                    ],
                    Some(action),
                    move |value| send(Edit::Action(value)),
                )
                .text_size(13)
                .padding([5, 8])
                .style(dialog_design::form_select)
                .into()
            } else {
                text(action.to_string()).size(13).into()
            };
            let input = |label: &'static str, value: &'a str, event: fn(String) -> Edit| {
                text_input(label, value)
                    .size(13)
                    .padding([5, 8])
                    .style(dialog_design::form_input)
                    .on_input_maybe(editable.then_some(move |value| send(event(value))))
            };
            form = form
                .push(
                    row![
                        text("Pattern:").size(13).width(100),
                        input(
                            "Literal text or regular expression",
                            &item.pattern,
                            Edit::Pattern
                        )
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .push(
                    row![
                        flag(Flag::Enabled, "Enabled", item.enabled),
                        flag(
                            Flag::Regex,
                            if item.regex && item.java_regex {
                                "Java regular expression"
                            } else {
                                "Regular expression"
                            },
                            item.regex
                        ),
                        flag(Flag::IgnoreCase, "Ignore case", item.ignore_case),
                        flag(Flag::WholeWord, "Whole word", item.whole_word)
                    ]
                    .spacing(10)
                    .wrap(),
                )
                .push(flag(
                    Flag::WholeLine,
                    "Entire logical line",
                    item.whole_line,
                ))
                .push(
                    row![
                        text("Text color:").size(13).width(100),
                        input(
                            "ansi:1 or #RRGGBB",
                            item.foreground.as_deref().unwrap_or(""),
                            Edit::Foreground
                        )
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .push(
                    row![
                        text("Background:").size(13).width(100),
                        input(
                            "Unchanged",
                            item.background.as_deref().unwrap_or(""),
                            Edit::Background
                        )
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .push(
                    row![
                        text("Style:").size(13).width(100),
                        flag(Flag::Bold, "Bold", item.bold),
                        flag(Flag::Italic, "Italic", item.italic),
                        flag(Flag::Underline, "Underline", item.underline)
                    ]
                    .spacing(8)
                    .wrap(),
                )
                .push(
                    row![
                        text("Action:").size(13).width(100),
                        action_field,
                        flag(
                            Flag::NotifyWithText,
                            "Include matched text",
                            item.notify_with_text
                        )
                    ]
                    .spacing(8)
                    .wrap(),
                );
            if let Action::RunSnippet(snippet) = &item.action {
                form = form.push(
                    row![
                        text("Snippet:").size(13).width(100),
                        input("Snippet ID to review", snippet, Edit::Snippet)
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                );
            }
            form = form.push(
                row![
                    text("Rule name:").size(13).width(100),
                    input(
                        "Shown in notifications and confirmations",
                        &item.name,
                        Edit::RuleName
                    )
                ]
                .spacing(7)
                .align_y(Alignment::Center),
            );
        }
        if let Some(problem) = dialog
            .preview
            .rule(dialog.rule)
            .and_then(|check| check.problem.as_deref())
        {
            form = form.push(text(problem).size(13));
        }
        form.into()
    }

    fn highlight_preview<'a>(
        &'a self,
        id: window::Id,
        dialog: &'a Dialog,
        stacked: bool,
    ) -> Element<'a, Desktop> {
        let send = move |edit| Desktop::Highlight(Message::Edit(id, edit));
        let appearance = dialog
            .session
            .filter(|session| self.sessions.contains_key(session))
            .map_or_else(
                || self.terminal_base_appearance(None),
                |session| self.pane_appearance(session),
            );
        let input = column![
            text("Test text:").size(13),
            text_editor(&dialog.preview.input)
                .font(Font::MONOSPACE)
                .size(13)
                .height(145)
                .on_action(move |action| send(Edit::Preview(action)))
        ]
        .spacing(5)
        .width(Length::Fill);
        let result = column![
            text("Preview:").size(13),
            dialog
                .preview
                .view(appearance)
                .map(|preview| scrollable(preview).height(145).width(Length::Fill)),
            dialog.preview.warning.map(|warning| text(warning).size(12)),
            dialog
                .preview
                .truncated()
                .then(|| text("Preview shows the first 100 terminal rows.").size(12))
        ]
        .spacing(5)
        .width(Length::Fill);
        if stacked {
            column![input, result].spacing(8).into()
        } else {
            row![input, result].spacing(8).into()
        }
    }

    fn highlight_options<'a>(&'a self, id: window::Id, dialog: &'a Dialog) -> Element<'a, Desktop> {
        let send = move |edit| Desktop::Highlight(Message::Edit(id, edit));
        let defaults = dialog.choices(true);
        let mut body = column![].spacing(9);
        if !dialog.from_settings {
            let default = defaults
                .iter()
                .find(|choice| Some(choice.id.as_str()) == dialog.draft.default_set.as_deref())
                .cloned()
                .or_else(|| defaults.first().cloned());
            body = body
                .push(
                    checkbox(dialog.draft.enabled)
                        .label("Enable terminal highlighting")
                        .size(15)
                        .text_size(13)
                        .style(dialog_design::form_checkbox)
                        .on_toggle(move |value| send(Edit::Enabled(value))),
                )
                .push(
                    checkbox(dialog.draft.alternate_screen)
                        .label("Highlight full-screen applications")
                        .size(15)
                        .text_size(13)
                        .style(dialog_design::form_checkbox)
                        .on_toggle(move |value| send(Edit::Alternate(value))),
                )
                .push(
                    checkbox(dialog.draft.triggers_enabled)
                        .label("Allow rule notifications and reviewed snippet requests")
                        .size(15)
                        .text_size(13)
                        .style(dialog_design::form_checkbox)
                        .on_toggle_maybe(
                            self.clipboard
                                .policy
                                .terminal_triggers_allowed
                                .then_some(move |value| send(Edit::Triggers(value))),
                        ),
                )
                .push(
                    row![
                        text("Default set").size(13).width(100),
                        pick_list(defaults.clone(), default, move |choice: Choice| send(
                            Edit::Default(choice.id)
                        ))
                        .text_size(13)
                        .padding([5, 8])
                        .style(dialog_design::form_select)
                    ]
                    .spacing(8),
                );
        }
        if let Some(session) = dialog.session {
            let choice = self
                .highlight
                .panes
                .get(&session)
                .and_then(|pane| pane.choice.as_deref())
                .unwrap_or("");
            let selected = defaults
                .iter()
                .find(|row| row.id == choice)
                .cloned()
                .or_else(|| defaults.first().cloned());
            body = body.push(
                row![
                    text("This pane").size(13).width(100),
                    pick_list(defaults, selected, move |choice: Choice| send(Edit::Pane(
                        choice.id
                    )))
                    .text_size(13)
                    .padding([5, 8])
                    .style(dialog_design::form_select)
                ]
                .spacing(8),
            );
        }
        if self
            .highlight
            .panes
            .values()
            .any(|pane| pane.missed_history)
        {
            body = body.push(text("Some output exceeded the highlighting scan limit. Trigger coverage was reset at that point.").size(13));
        }
        body.push(rule::horizontal(1)).push(text("Import native JSON or Java globalSettings XML into the draft for review. Export creates a new file.").size(13))
            .push(text_input("Absolute import or export path", &dialog.path).size(13).padding([5, 8]).style(dialog_design::form_input).on_input(move |value| send(Edit::Path(value))))
            .push(row![pick_list([FileFormat::Json, FileFormat::Java], Some(dialog.format), move |format| send(Edit::Format(format))).text_size(13).padding([5, 8]).style(dialog_design::form_select), dialog_design::secondary_action("Import draft").on_press(send(Edit::Import)), dialog_design::secondary_action("Export draft").on_press(send(Edit::Export))].spacing(8).wrap()).into()
    }
}

fn heading(label: &'static str, width: u16) -> iced::widget::Text<'static> {
    text(label)
        .size(13)
        .font(dialog_design::ui_font(iced::font::Weight::Bold))
        .width(f32::from(width))
}

fn set_actions(id: window::Id, dialog: &Dialog) -> Element<'_, Desktop> {
    let send = move |edit| Desktop::Highlight(Message::Edit(id, edit));
    row![
        dialog_design::secondary_action("New").on_press(send(Edit::New)),
        dialog_design::secondary_action("Duplicate").on_press(send(Edit::Duplicate)),
        dialog_design::secondary_action("Delete")
            .on_press_maybe((!dialog.selected.starts_with("builtin.")).then(|| send(Edit::Delete)))
    ]
    .spacing(5)
    .wrap()
    .into()
}

fn set_picker(id: window::Id, dialog: &Dialog) -> Element<'_, Desktop> {
    let choices: Vec<_> = dialog
        .choices(false)
        .into_iter()
        .filter(|choice| choice.id != "none")
        .collect();
    let selected = choices
        .iter()
        .find(|choice| choice.id == dialog.selected)
        .cloned();
    column![
        row![
            text("Rule sets")
                .size(13)
                .font(dialog_design::ui_font(iced::font::Weight::Bold)),
            pick_list(choices, selected, move |choice: Choice| Desktop::Highlight(
                Message::Edit(id, Edit::Select(choice.id))
            ))
            .text_size(13)
            .padding([5, 8])
            .style(dialog_design::form_select)
            .width(Length::Fill)
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        set_actions(id, dialog)
    ]
    .spacing(7)
    .into()
}

fn set_library(id: window::Id, dialog: &Dialog) -> Element<'_, Desktop> {
    let rows = column(dialog.builtins.iter().chain(&dialog.draft.sets).map(|set| {
        let selected = set.id == dialog.selected;
        let name = if set.id.starts_with("builtin.") {
            format!("{} · built-in", set.name)
        } else {
            set.name.clone()
        };
        button(text(name).size(13).wrapping(text::Wrapping::None))
            .padding([5, 8])
            .width(Length::Fill)
            .style(move |theme, state| dialog_design::table_button(theme, state, selected))
            .on_press(Desktop::Highlight(Message::Edit(
                id,
                Edit::Select(set.id.clone()),
            )))
            .into()
    }))
    .spacing(1);
    container(
        column![
            text("Rule sets")
                .size(13)
                .font(dialog_design::ui_font(iced::font::Weight::Bold)),
            scrollable(rows).height(Length::Fill),
            set_actions(id, dialog)
        ]
        .spacing(6),
    )
    .padding(8)
    .width(245)
    .height(Length::Fill)
    .style(dialog_design::page)
    .into()
}
