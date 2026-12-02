use iced::font::Weight;
use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::{
    self, button, checkbox, column, container, row, rule, scrollable, space, text, text_input,
    tooltip,
};
use iced::{Alignment, Color, Element, Font, Length, Padding, Size, Task, Theme, border, window};

use super::{Bindings, Chord, Command, catalog, command};
use crate::workspace::dialog_design::{self, keyboard_table, keyboard_table::TableKey, scroll};
use crate::workspace::{Message as Desktop, chrome::Action, settings_window};

const FILTER_BYTES: usize = 192;
const SCROLLBAR_WIDTH: f32 = 9.0;
const COLUMN_HEADINGS: [&str; 4] = ["Action", "Menu", "Shortcut", "Status"];
const LIGHT_LINE: Color = Color::from_rgb8(208, 215, 222);

#[derive(Clone, Copy)]
pub(in crate::workspace) struct TableLayout {
    pub viewport: Size,
    pub scale: f32,
    pub primer_light: bool,
}

#[derive(Clone, Debug)]
pub enum Edit {
    Filter(String),
    OnlyChanged(bool),
    Select(Action),
    Navigate(Action),
    RecordKey(Key, Modifiers),
    FocusTable,
    ScrollHorizontally(f32),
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
            Edit::ScrollHorizontally(x) => {
                return widget::operation::scroll_by(
                    self.list.clone(),
                    widget::operation::AbsoluteOffset { x, y: 0.0 },
                );
            }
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
                    .map_or_else(|| "None".to_owned(), |chord| chord.to_string());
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
        scroll::reveal_row_above_horizontal_scrollbar(
            self.list.clone(),
            Self::row_id(action),
            SCROLLBAR_WIDTH,
        )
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
        layout: TableLayout,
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
        let row_height = if layout.primer_light { 39.0 } else { 24.0 };
        let row_height = row_height + 17.0 * (layout.scale - 1.0).max(0.0);
        let header_height = if layout.primer_light {
            row_height
        } else {
            row_height + 3.0
        };
        // Let the form extend into the outer scroll area when its controls wrap.
        let form_height = 48.0 + 184.0 * layout.scale.max(1.0);
        let table_height =
            (layout.viewport.height - form_height).max(header_height + 3.0 * row_height + 1.0);
        let rows: Vec<_> = self
            .visible(bindings)
            .map(|(entry, shortcut)| {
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
                ShortcutRow {
                    command: entry,
                    values: [entry.title.into(), entry.menu.into(), shortcut, status],
                    conflict: also_used.is_some(),
                }
            })
            .collect();
        let selected_index = rows
            .iter()
            .position(|row| Some(row.command.action) == self.selected);
        let actions: Vec<_> = rows.iter().map(|row| row.command.action).collect();
        let minimums = iced_tiny_skia::font_scale::with(layout.scale, || {
            column_minimums(&rows, layout.primer_light)
        });
        let grid = widget::responsive(move |size| {
            let dividers_width = (COLUMN_HEADINGS.len() - 1) as f32;
            let column_room = (size.width - SCROLLBAR_WIDTH - dividers_width).max(0.0);
            let widths = column_widths(minimums, column_room);
            let overflowing = minimums.iter().sum::<f32>() > column_room;
            let mut items = column![].width(Length::Fill);
            for row in &rows {
                let selected = self.selected == Some(row.command.action);
                let fixed = row.command.fixed();
                let cells = grid_row(
                    row.values.each_ref().map(String::as_str),
                    widths,
                    row_height - 1.0,
                    false,
                    layout.primer_light,
                    row.conflict,
                );
                let item = button(cells)
                    .width(Length::Fill)
                    .padding(0)
                    .style(move |theme, state| grid_button(theme, state, selected, fixed))
                    .on_press(edit(Edit::Select(row.command.action)));
                let item: Element<'_, Desktop> = if row.values[3].is_empty() {
                    item.into()
                } else {
                    tooltip(
                        item,
                        text(row.values[3].clone()).size(12),
                        tooltip::Position::FollowCursor,
                    )
                    .style(container::bordered_box)
                    .into()
                };
                let divider = rule::horizontal(1).style(|theme| {
                    if dialog_design::is_primer_light(theme) {
                        grid_rule(theme)
                    } else {
                        rule::Style {
                            color: Color::TRANSPARENT,
                            ..rule::default(theme)
                        }
                    }
                });
                items = items
                    .push(container(column![item, divider]).id(Self::row_id(row.command.action)));
            }
            if rows.is_empty() {
                items = items.push(
                    container(text("No action matches the filter.").size(13))
                        .center_x(Length::Fill)
                        .padding(18),
                );
            }
            let content_width = if overflowing {
                widths.iter().sum::<f32>() + dividers_width + SCROLLBAR_WIDTH
            } else {
                size.width
            };
            let header = container(grid_row(
                COLUMN_HEADINGS,
                widths,
                header_height,
                true,
                layout.primer_light,
                false,
            ))
            .padding(Padding::ZERO.right(SCROLLBAR_WIDTH))
            .width(content_width)
            .style(grid_header);
            let scrollbar = scrollable::Scrollbar::new()
                .width(SCROLLBAR_WIDTH)
                .scroller_width(SCROLLBAR_WIDTH);
            scrollable(container(items).width(content_width).padding(
                Padding::ZERO.right(SCROLLBAR_WIDTH).bottom(if overflowing {
                    SCROLLBAR_WIDTH
                } else {
                    0.0
                }),
            ))
            .direction(scrollable::Direction::Both {
                vertical: scrollbar,
                horizontal: scrollbar,
            })
            .fixed_header(
                column![header, rule::horizontal(1).style(grid_rule)].width(content_width),
            )
            .translate_cursor_moves(true)
            .id(self.list.clone())
            .height(Length::Fill)
            .width(Length::Fill)
            .into()
        })
        .height(table_height);
        let table = keyboard_table::control_with_id(
            container(grid).padding(1).style(grid_surface).into(),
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
                    Key::Named(Named::ArrowLeft | Named::ArrowRight) => {
                        let x = if *key == Key::Named(Named::ArrowLeft) {
                            -64.0
                        } else {
                            64.0
                        };
                        return TableKey::Handled(Some(edit(Edit::ScrollHorizontally(x))));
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
            button(text("Click here, then press the keys").size(13))
                .width(240)
                .padding([7, 11])
                .style(dialog_design::form_button)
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
        let heading = text(selected.map_or_else(
            || "Select an action to change its shortcut.".into(),
            |entry| format!("Shortcut for {}", entry.title),
        ))
        .size(13)
        .font(dialog_design::ui_font(Weight::Bold));
        let default = selected.map(|entry| {
            let default = entry
                .default_chord()
                .map_or_else(|| "None".to_owned(), |chord| chord.to_string());
            text(format!("Default: {default}"))
                .size(11)
                .style(text::secondary)
        });
        let filters = row![
            crate::settings_search::mark_input(
                text_input("Filter by action, menu or shortcut", &self.filter)
                    .size(13)
                    .padding([7, 11])
                    .style(dialog_design::form_input)
                    .width(Length::Fill)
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
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        let filters_width = (layout.viewport.width - 50.0 - 100.0 * layout.scale)
            .clamp(0.0, 320.0 + 110.0 * layout.scale);
        let toolbar = row![
            container(filters).width(filters_width),
            space::horizontal(),
            editor_button(
                "Reset All",
                catalog()
                    .iter()
                    .any(|entry| bindings.changed(entry))
                    .then(|| edit(Edit::ResetAll)),
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        column![
            text("Keyboard Shortcuts")
                .size(14)
                .font(dialog_design::ui_font(Weight::Bold)),
            text("Assign or remove shortcuts for application commands. Select an action and focus the shortcut field to record a new binding. Saving applies it to all open windows.")
                .size(11)
                .style(text::secondary),
            summary,
            (unknown != 0).then(|| text(format!(
                "{unknown} stored shortcuts refer to commands unavailable in this version."
            ))
            .size(13)),
            toolbar,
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
            .spacing(10)
            .wrap(),
            default,
            self.problem
                .or_else(|| selected.and_then(|entry| bindings.problem(entry)))
                .map(|problem| text(problem).size(13).style(text::danger)),
            text("Fixed shortcuts cannot be changed. On Windows and Linux, Ctrl with a single letter stays with the shell. Set the AI completion shortcut on the Snippet Editor tab.")
                .size(10)
                .style(text::secondary),
        ]
        .spacing(10)
        .into()
    }
}

struct ShortcutRow {
    command: &'static Command,
    values: [String; 4],
    conflict: bool,
}

fn cell_padding(primer_light: bool) -> f32 {
    if primer_light { 7.0 } else { 4.0 }
}

fn column_minimums(rows: &[ShortcutRow], primer_light: bool) -> [f32; 4] {
    let bold = dialog_design::ui_font(Weight::Bold);
    let mut minimums = COLUMN_HEADINGS.map(|heading| dialog_design::label_width(heading, bold));
    for row in rows {
        for (minimum, value) in minimums.iter_mut().zip(&row.values) {
            if !value.is_empty() {
                *minimum = minimum.max(dialog_design::label_width(value, Font::DEFAULT));
            }
        }
    }
    minimums.map(|width| width.ceil() + 2.0 * cell_padding(primer_light))
}

fn column_widths(minimums: [f32; 4], room: f32) -> [f32; 4] {
    let shares = [0.30, 0.24, 0.21, 0.25];
    let surplus = std::array::from_fn::<_, 4, _>(|i| (room * shares[i] - minimums[i]).max(0.0));
    let share =
        (room - minimums.iter().sum::<f32>()).max(0.0) / surplus.iter().sum::<f32>().max(1.0);
    std::array::from_fn(|i| minimums[i] + surplus[i] * share)
}

fn grid_row<'a>(
    values: [&str; 4],
    widths: [f32; 4],
    height: f32,
    header: bool,
    primer_light: bool,
    conflict: bool,
) -> Element<'a, Desktop> {
    let mut cells = row![].width(Length::Fill).height(height);
    for (index, (value, width)) in values.into_iter().zip(widths).enumerate() {
        if index != 0 {
            cells = cells.push(rule::vertical(1).style(grid_rule));
        }
        let mut label = dialog_design::tab_label(value.to_owned()).font(Font::DEFAULT);
        if header {
            label = label.font(dialog_design::ui_font(Weight::Bold));
        } else if index == 3 && conflict {
            label = label.style(text::danger);
        }
        cells = cells.push(
            container(label)
                .width(width)
                .center_y(Length::Fill)
                .align_x(if header && !primer_light {
                    Alignment::Center
                } else {
                    Alignment::Start
                })
                .padding(Padding::ZERO.horizontal(cell_padding(primer_light)))
                .clip(true),
        );
    }
    cells.into()
}

fn grid_rule(theme: &Theme) -> rule::Style {
    let mut style = rule::default(theme);
    style.color = if dialog_design::is_primer_light(theme) {
        LIGHT_LINE
    } else if dialog_design::is_normal(theme) {
        Color::from_rgb8(120, 120, 120)
    } else {
        style.color
    };
    style
}

fn grid_header(theme: &Theme) -> container::Style {
    if dialog_design::is_primer_light(theme) {
        container::Style::default().background(Color::from_rgb8(246, 248, 250))
    } else {
        dialog_design::header(theme)
    }
}

fn grid_surface(theme: &Theme) -> container::Style {
    container::Style::default()
        .background(theme.palette().background)
        .border(border::width(1).color(grid_rule(theme).color))
}

fn grid_button(theme: &Theme, state: button::Status, selected: bool, fixed: bool) -> button::Style {
    let mut style = button::text(theme, state);
    if selected || state != button::Status::Active {
        style.background = Some(
            theme
                .palette()
                .primary
                .scale_alpha(if selected { 0.18 } else { 0.08 })
                .into(),
        );
    }
    if fixed {
        style.text_color = style.text_color.scale_alpha(0.70);
    }
    style
}

fn editor_button(label: &'static str, action: Option<Desktop>) -> Element<'static, Desktop> {
    keyboard_table::action(
        button(text(label).size(13))
            .padding([7, 11])
            .style(dialog_design::form_button)
            .on_press_maybe(action.clone())
            .into(),
        action,
        true,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::advanced::widget::{Operation, operation};
    use iced::{Rectangle, Vector};
    use iced_runtime::{UserInterface, user_interface::Cache};

    #[test]
    fn scaled_compact_keyboard_list_retains_rows_and_scrolls_to_full_columns() {
        struct ListViewport {
            id: widget::Id,
            bounds: Rectangle,
            content: Rectangle,
            translation: Vector,
        }

        impl Operation for ListViewport {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                operate(self);
            }

            fn scrollable(
                &mut self,
                id: Option<&widget::Id>,
                bounds: Rectangle,
                content: Rectangle,
                translation: Vector,
                _: &mut dyn operation::Scrollable,
            ) {
                if id == Some(&self.id) {
                    self.bounds = bounds;
                    self.content = content;
                    self.translation = translation;
                }
            }
        }

        let editor = Editor::default();
        let bindings = Bindings::default();
        let viewport = Size::new(572.0, 175.0);
        let page = editor.view(
            &bindings,
            window::Id::unique(),
            None,
            TableLayout {
                viewport,
                scale: 1.6,
                primer_light: true,
            },
        );
        let view = crate::workspace::ui_font_scale::scope(
            scrollable(page).height(Length::Fill).into(),
            1.6,
        );
        let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, 16.0.into());
        let mut interface = UserInterface::build(view, viewport, Cache::default(), &mut renderer);
        let mut list = ListViewport {
            id: editor.list.clone(),
            bounds: Rectangle::default(),
            content: Rectangle::default(),
            translation: Vector::ZERO,
        };
        interface.operate(&renderer, &mut list);
        assert!(
            list.bounds.height >= 100.0,
            "scaled list: {:?}",
            list.bounds
        );
        assert!(list.content.width > list.bounds.width);
        let mut scroll = operation::scrollable::scroll_by(
            editor.list.clone(),
            operation::scrollable::AbsoluteOffset { x: 64.0, y: 0.0 },
        );
        interface.operate(&renderer, &mut scroll);
        interface.operate(&renderer, &mut list);
        assert_eq!(list.translation, Vector::new(64.0, 0.0));
    }

    #[test]
    fn keyboard_columns_take_spare_space_before_overflowing() {
        let minimums = [260.0, 130.0, 170.0, 100.0];
        assert_eq!(column_widths(minimums, 600.0), minimums);
        let widths = column_widths(minimums, 700.0);
        assert!((widths.iter().sum::<f32>() - 700.0).abs() < 0.01);
        for (width, minimum) in widths.into_iter().zip(minimums) {
            assert!(width >= minimum);
        }
    }
}
