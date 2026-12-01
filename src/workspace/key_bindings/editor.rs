use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::{self, button, checkbox, column, container, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length, Task, window};

use super::{Bindings, Chord, Command, catalog, command};
use crate::workspace::dialog_design::{self, keyboard_table, keyboard_table::TableKey, scroll};
use crate::workspace::{Message as Desktop, chrome::Action, settings_window};

const FILTER_BYTES: usize = 192;
const ROW_GAP: f32 = 2.0;

#[derive(Clone, Debug)]
pub enum Edit {
    Filter(String),
    OnlyChanged(bool),
    Select(Action),
    Navigate(Action),
    RecordKey(Key, Modifiers),
    FocusTable,
    Remove,
    Reset,
    ResetAll,
}

pub(in crate::workspace) struct Editor {
    list: widget::Id,
    table: widget::Id,
    filter: String,
    only_changed: bool,
    selected: Option<Action>,
    problem: Option<&'static str>,
}

impl Default for Editor {
    fn default() -> Self {
        Self {
            list: widget::Id::unique(),
            table: widget::Id::unique(),
            filter: String::new(),
            only_changed: false,
            selected: None,
            problem: None,
        }
    }
}

impl Editor {
    pub(in crate::workspace) const RECORDER_ID: &'static str = "keyboard-shortcut-recorder";

    pub(in crate::workspace) fn update(
        &mut self,
        bindings: &mut Bindings,
        edit: Edit,
    ) -> Task<Desktop> {
        self.problem = None;
        match edit {
            Edit::Filter(mut filter) => {
                filter.truncate(filter.floor_char_boundary(FILTER_BYTES));
                self.filter = filter;
                return self.reset_filter_position(bindings);
            }
            Edit::OnlyChanged(value) => {
                self.only_changed = value;
                return self.reset_filter_position(bindings);
            }
            Edit::Select(action) => self.selected = Some(action),
            Edit::Navigate(action) => {
                self.selected = Some(action);
                return self.reveal_row(action);
            }
            Edit::RecordKey(key, modifiers) => {
                if let Some(action) = self.selected {
                    self.problem = match Chord::capture(&key, modifiers) {
                        Some(chord) => bindings.update(action, Some(chord)).err(),
                        None => Some("This key cannot be used for a shortcut."),
                    };
                    if self.problem.is_none() {
                        self.retain_visible_selection(bindings);
                        return self.focus_table();
                    }
                }
            }
            Edit::FocusTable => return self.focus_table(),
            Edit::Remove => {
                if let Some(action) = self.selected {
                    self.problem = bindings.update(action, None).err();
                }
            }
            Edit::Reset => {
                if let Some(action) = self.selected {
                    bindings.reset(action);
                }
            }
            Edit::ResetAll => bindings.reset_all(),
        }
        self.retain_visible_selection(bindings);
        Task::none()
    }

    fn visible<'a>(
        &self,
        bindings: &'a Bindings,
    ) -> impl Iterator<Item = (&'static Command, String)> + 'a {
        let query = self.filter.trim().to_ascii_lowercase();
        let only_changed = self.only_changed;
        catalog()
            .iter()
            .filter(move |entry| !only_changed || bindings.changed(entry))
            .filter_map(move |entry| {
                let shortcut = bindings
                    .shortcut(entry)
                    .map_or_else(|| "—".to_owned(), |chord| chord.to_string());
                (query.is_empty() || entry.matches_filter(&query, &shortcut))
                    .then_some((entry, shortcut))
            })
    }

    fn retain_visible_selection(&mut self, bindings: &Bindings) {
        if self.selected.is_some_and(|action| {
            !self
                .visible(bindings)
                .any(|(entry, _)| entry.action == action)
        }) {
            self.selected = None;
        }
    }

    fn reset_filter_position(&mut self, bindings: &Bindings) -> Task<Desktop> {
        self.retain_visible_selection(bindings);
        widget::operation::snap_to(self.list.clone(), widget::operation::RelativeOffset::START)
    }

    fn row_id(action: Action) -> widget::Id {
        widget::Id::from(format!("keyboard-shortcut-{}", action as u16))
    }

    fn reveal_row(&self, action: Action) -> Task<Desktop> {
        scroll::reveal_row_with_margin(self.list.clone(), Self::row_id(action), 2.0)
    }

    fn focus_table(&self) -> Task<Desktop> {
        widget::operation::focus(self.table.clone()).chain(
            self.selected
                .map_or_else(Task::none, |action| self.reveal_row(action)),
        )
    }

    pub(in crate::workspace) fn reveal(&mut self, action: Action) -> Task<Desktop> {
        self.selected = Some(action);
        self.only_changed = false;
        self.filter.clear();
        self.problem = None;
        self.focus_table()
    }

    pub(in crate::workspace) fn view<'a>(
        &'a self,
        bindings: &'a Bindings,
        id: window::Id,
        target: Option<&widget::Id>,
    ) -> Element<'a, Desktop> {
        let edit =
            move |message| Desktop::Settings(settings_window::Message::KeyBinding(id, message));
        let conflicts = bindings.conflicts();
        let summary = (!conflicts.is_empty()).then(|| {
            let shortcuts = conflicts
                .iter()
                .map(|(chord, _)| chord.to_string())
                .collect::<Vec<_>>();
            text(format!(
                "Resolve the shared shortcuts before saving · {}",
                shortcuts.join(", ")
            ))
            .size(13)
            .style(text::danger)
        });
        let unknown = bindings.unknown_count();
        let visible = self.visible(bindings).collect::<Vec<_>>();
        let mut items = column![].spacing(ROW_GAP).width(Length::Fill);
        for (entry, shortcut) in &visible {
            let also_used = conflicts.iter().find_map(|(_, actions)| {
                actions.contains(&entry.action).then(|| {
                    actions
                        .iter()
                        .filter(|&&action| action != entry.action)
                        .filter_map(|&action| command(action).map(|entry| entry.title))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
            });
            let status = if let Some(also_used) = &also_used {
                format!("Also used by {also_used}")
            } else if entry.fixed() {
                "Fixed".to_owned()
            } else if bindings.problem(entry).is_some() {
                "Not used here".to_owned()
            } else if bindings.changed(entry) {
                if bindings.shortcut(entry).is_some() {
                    "Changed"
                } else {
                    "Removed"
                }
                .to_owned()
            } else {
                String::new()
            };
            items = items.push(
                container(
                    button(
                        row![
                            text(entry.title).size(13).width(Length::FillPortion(3)),
                            text(entry.menu).size(13).width(Length::FillPortion(2)),
                            text(shortcut.clone())
                                .size(13)
                                .width(Length::FillPortion(2)),
                            text(status).size(13).width(Length::FillPortion(3)).style(
                                if also_used.is_some() {
                                    text::danger
                                } else {
                                    text::default
                                }
                            ),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([7, 8])
                    .style(if self.selected == Some(entry.action) {
                        button::secondary
                    } else {
                        button::text
                    })
                    .on_press(edit(Edit::Select(entry.action))),
                )
                .id(Self::row_id(entry.action)),
            );
        }
        if visible.is_empty() {
            items = items.push(
                container(text("No action matches the filter.").size(13))
                    .center_x(Length::Fill)
                    .padding(18),
            );
        }
        let selected_index = visible
            .iter()
            .position(|(entry, _)| Some(entry.action) == self.selected);
        let actions = visible
            .iter()
            .map(|(entry, _)| entry.action)
            .collect::<Vec<_>>();
        let table = keyboard_table::control_with_id(
            scrollable(items)
                .id(self.list.clone())
                .height(Length::Fixed(360.0))
                .into(),
            self.table.clone(),
            move |key, modifiers, _| {
                if !modifiers.is_empty() {
                    return TableKey::Ignored;
                }
                let last = actions.len().saturating_sub(1);
                let index = match key {
                    Key::Named(Named::ArrowUp) => {
                        selected_index.map_or(0, |index| index.saturating_sub(1))
                    }
                    Key::Named(Named::ArrowDown) => {
                        selected_index.map_or(0, |index| (index + 1).min(last))
                    }
                    Key::Named(Named::Home) => 0,
                    Key::Named(Named::End) => last,
                    _ => return TableKey::Ignored,
                };
                TableKey::Handled(
                    actions
                        .get(index)
                        .map(|&action| edit(Edit::Navigate(action))),
                )
            },
        );
        let selected = self.selected.and_then(command);
        let can_edit = selected.is_some_and(|entry| !entry.fixed());
        let recorder = keyboard_table::control_with_id_enabled(
            dialog_design::secondary_action("Press a shortcut here")
                .on_press_maybe(
                    selected
                        .filter(|entry| !entry.fixed())
                        .map(|entry| edit(Edit::Select(entry.action))),
                )
                .into(),
            widget::Id::new(Self::RECORDER_ID),
            can_edit,
            move |key, modifiers, repeat| {
                let message = match key {
                    Key::Named(Named::Tab)
                        if modifiers.is_empty() || modifiers == Modifiers::SHIFT =>
                    {
                        return TableKey::Ignored;
                    }
                    Key::Named(Named::Escape) if modifiers.is_empty() => Some(Edit::FocusTable),
                    Key::Named(
                        Named::Alt
                        | Named::AltGraph
                        | Named::Control
                        | Named::Shift
                        | Named::Meta
                        | Named::Super,
                    ) => None,
                    _ if repeat => None,
                    _ => Some(Edit::RecordKey(key.clone(), modifiers)),
                };
                TableKey::Handled(message.map(edit))
            },
        );
        let heading = selected.map_or_else(
            || text("Select an action to change its shortcut.").size(13),
            |entry| {
                text(format!("Shortcut for {}", entry.title))
                    .size(13)
                    .font(dialog_design::ui_font(iced::font::Weight::Bold))
            },
        );
        let default = selected.map(|entry| {
            let default = entry
                .default_chord()
                .map_or_else(|| "None".to_owned(), |chord| chord.to_string());
            text(format!("Default: {default}"))
                .size(11)
                .style(text::secondary)
        });
        column![
            text("Keyboard Shortcuts")
                .size(14)
                .font(dialog_design::ui_font(iced::font::Weight::Bold)),
            text("Select an action and focus the shortcut field to record a new binding. Saving applies it to all open windows.")
                .size(11)
                .style(text::secondary),
            summary,
            (unknown != 0).then(|| text(format!(
                "{unknown} stored shortcuts refer to commands unavailable in this version."
            ))
            .size(13)),
            row![
                crate::settings_search::mark_input(
                    text_input("Filter by action, menu or shortcut", &self.filter)
                        .size(13)
                        .style(dialog_design::form_input)
                        .width(320)
                        .on_input(move |value| edit(Edit::Filter(value))),
                    target,
                ),
                keyboard_table::action(
                    checkbox(self.only_changed)
                        .label("Only changed")
                        .size(16)
                        .text_size(13)
                        .style(dialog_design::form_checkbox)
                        .on_toggle(move |value| edit(Edit::OnlyChanged(value)))
                        .into(),
                    Some(edit(Edit::OnlyChanged(!self.only_changed))),
                    false,
                ),
                editor_button(
                    "Reset All",
                    catalog().iter().any(|entry| bindings.changed(entry)).then(|| edit(Edit::ResetAll)),
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .wrap(),
            container(
                row![
                    text("Action").size(13).width(Length::FillPortion(3)),
                    text("Menu").size(13).width(Length::FillPortion(2)),
                    text("Shortcut").size(13).width(Length::FillPortion(2)),
                    text("Status").size(13).width(Length::FillPortion(3)),
                ]
                .spacing(8),
            )
            .padding([7, 8])
            .style(dialog_design::header),
            table,
            heading,
            row![
                recorder,
                editor_button("Remove Shortcut", can_edit.then(|| edit(Edit::Remove))),
                editor_button(
                        "Reset to Default",
                        selected
                            .is_some_and(|entry| !entry.fixed() && bindings.changed(entry))
                            .then(|| edit(Edit::Reset)),
                ),
            ]
            .spacing(8)
            .wrap(),
            default,
            self.problem
                .or_else(|| selected.and_then(|entry| bindings.problem(entry)))
                .map(|problem| text(problem).size(13).style(text::danger)),
        ]
        .spacing(8)
        .into()
    }
}

fn editor_button(label: &'static str, action: Option<Desktop>) -> Element<'static, Desktop> {
    keyboard_table::action(
        dialog_design::secondary_action(label)
            .on_press_maybe(action.clone())
            .into(),
        action,
        true,
    )
}
