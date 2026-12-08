//! Keyboard navigation follows the same visible tree as pointer selection.

use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::{Id, container};
use iced::{Element, Length, Task};

use super::{ConnectionWindow, Message, RowKey, selection::VisualRow};
use crate::workspace::dialog_design::{self, focus, keyboard_table, scroll};
use keyboard_table::TableKey;

mod accessibility;
mod prompts;
pub(crate) use prompts::{PromptAction, PromptToken};

pub(super) struct Navigation {
    scope: Id,
    pub(super) search: Id,
    tree: Id,
    pub(super) viewport: Id,
    pub(super) sidebar: Id,
    pub(super) sidebar_scope: Id,
    pub(super) inspector: Id,
    pub(super) inspector_scope: Id,
    pub(super) row: Id,
    pub(super) lead: Option<RowKey>,
    native_nodes: accessibility::Nodes,
    prompt: Option<prompts::Prompt>,
}

impl Default for Navigation {
    fn default() -> Self {
        Self {
            scope: Id::unique(),
            search: Id::unique(),
            tree: Id::unique(),
            viewport: Id::unique(),
            sidebar: Id::unique(),
            sidebar_scope: Id::unique(),
            inspector: Id::unique(),
            inspector_scope: Id::unique(),
            row: Id::unique(),
            lead: None,
            native_nodes: accessibility::Nodes::default(),
            prompt: None,
        }
    }
}

impl Navigation {
    pub(super) fn action<'a>(
        &self,
        label: &str,
        content: Element<'a, Message>,
        message: Option<Message>,
    ) -> Element<'a, Message> {
        self.action_with_label(label, label, content, message)
    }

    pub(super) fn action_with_label<'a>(
        &self,
        key: &str,
        label: &str,
        content: Element<'a, Message>,
        message: Option<Message>,
    ) -> Element<'a, Message> {
        let id = Id::from(format!("connection-manager-{:?}-{key}", self.scope));
        let button =
            keyboard_table::action_with_id(content, message.clone(), true, Some(id.clone()));
        dialog_design::accessibility::press(
            button,
            self.native_nodes.button(key).0,
            dialog_design::accessibility::named(iced_runtime::accessibility::Role::Button, label),
            Some(id),
            message,
        )
    }

    pub(super) fn root<'a>(
        &self,
        content: Element<'a, Message>,
        browsing: bool,
    ) -> Element<'a, Message> {
        dialog_design::on_key_press(
            container(content)
                .id(self.scope.clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
            move |key, modifiers| {
                if crate::settings_search::find_shortcut(key, modifiers) {
                    // Consume Find before a draft input can receive its text.
                    Some(Message::FocusSearch)
                } else if browsing
                    && *key == Key::Named(Named::Tab)
                    && (modifiers.is_empty() || modifiers == Modifiers::SHIFT)
                {
                    Some(Message::FocusNext(modifiers.shift()))
                } else {
                    None
                }
            },
        )
    }

    pub(super) fn focus_next(&self, backwards: bool) -> Task<Message> {
        focus::cycle(self.scope.clone(), backwards)
            .chain(scroll::reveal_focused(
                self.sidebar_scope.clone(),
                self.sidebar.clone(),
            ))
            .chain(scroll::reveal_focused(
                self.inspector_scope.clone(),
                self.inspector.clone(),
            ))
    }

    pub(super) fn focus_tree(&self) -> Task<Message> {
        crate::settings_search::focus_if_present(self.tree.clone())
    }

    pub(super) fn row<'a>(
        &self,
        key: &RowKey,
        content: Element<'a, Message>,
    ) -> Element<'a, Message> {
        if self.lead.as_ref() != Some(key) {
            return content;
        }
        container(content)
            .id(self.row.clone())
            .width(Length::Fill)
            .style(|theme: &iced::Theme| container::Style {
                border: iced::Border {
                    color: theme.palette().primary,
                    width: 1.0,
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
    }

    fn reveal(&self) -> Task<Message> {
        scroll::reveal_row_above_horizontal_scrollbar(self.viewport.clone(), self.row.clone(), 12.0)
    }
}

impl ConnectionWindow {
    #[cfg(target_os = "macos")]
    pub(crate) fn search_available(&self) -> bool {
        self.can_browse()
    }

    pub(crate) fn focus_search(&self) -> Task<Message> {
        if self.can_browse() {
            crate::settings_search::focus_if_present(self.navigation.search.clone())
        } else {
            Task::none()
        }
    }

    pub(super) fn keyboard_tree<'a>(&self, content: Element<'a, Message>) -> Element<'a, Message> {
        let rows = self.visible_rows(self.visible_entries());
        let current = self
            .navigation
            .lead
            .as_ref()
            .and_then(|lead| rows.iter().position(|row| row.key() == *lead))
            .or_else(|| {
                rows.iter()
                    .position(|row| self.selection.contains(&row.key()))
            });
        let branch = current
            .and_then(|index| rows.get(index))
            .and_then(|row| match row {
                VisualRow::Group {
                    path, collapsed, ..
                } => Some((false, (*path).to_owned(), *collapsed)),
                VisualRow::SharedGroup {
                    path, collapsed, ..
                } => Some((true, path.to_lowercase(), *collapsed)),
                _ => None,
            });
        let indents: Vec<_> = rows
            .iter()
            .map(|row| match row {
                VisualRow::Connection(_, indent)
                | VisualRow::Serial(_, indent)
                | VisualRow::Telnet(_, indent)
                | VisualRow::Local(_, indent)
                | VisualRow::Shared(_, indent)
                | VisualRow::Group { indent, .. }
                | VisualRow::SharedGroup { indent, .. } => *indent,
            })
            .collect();
        let rows: Vec<_> = rows.iter().map(VisualRow::key).collect();
        let can_collapse = self.query.trim().is_empty();
        let enabled = self.can_browse() && !rows.is_empty();
        let content = self.navigation.accessible_results(
            content,
            current.and_then(|index| rows.get(index)),
            enabled,
        );
        keyboard_table::control_with_id_enabled(
            content,
            self.navigation.tree.clone(),
            enabled,
            move |key, modifiers, repeat| {
                let Key::Named(key) = key else {
                    return TableKey::Ignored;
                };
                let focus_only = modifiers.command() && !modifiers.alt() && !modifiers.shift();
                if !(modifiers.is_empty() || modifiers == Modifiers::SHIFT || focus_only) {
                    return TableKey::Ignored;
                }
                let destination = match key {
                    Named::Home => Some(0),
                    Named::End => rows.len().checked_sub(1),
                    Named::ArrowDown => Some(current.map_or(0, |index| index + 1))
                        .filter(|index| *index < rows.len()),
                    Named::ArrowUp => current
                        .map_or_else(|| rows.len().checked_sub(1), |index| index.checked_sub(1)),
                    Named::Space if repeat => return TableKey::Handled(None),
                    Named::Space => Some(current.unwrap_or(0)),
                    Named::ArrowLeft | Named::ArrowRight if modifiers.is_empty() => {
                        let right = *key == Named::ArrowRight;
                        if let Some((shared, path, collapsed)) = &branch
                            && right == *collapsed
                            && (right || can_collapse)
                        {
                            return TableKey::Handled((!repeat).then(|| {
                                if *shared {
                                    Message::ToggleSharedGroup(path.clone())
                                } else {
                                    Message::ToggleGroup(path.clone())
                                }
                            }));
                        }
                        current.and_then(|index| {
                            if right {
                                (index + 1 < rows.len() && indents[index + 1] > indents[index])
                                    .then_some(index + 1)
                            } else {
                                (0..index)
                                    .rev()
                                    .find(|previous| indents[*previous] < indents[index])
                            }
                        })
                    }
                    _ => return TableKey::Ignored,
                };
                TableKey::Handled(destination.and_then(|index| rows.get(index)).map(|row| {
                    Message::NavigateSelection(row.clone(), modifiers, *key == Named::Space)
                }))
            },
        )
    }

    pub(super) fn navigate_selection(
        &mut self,
        row: RowKey,
        modifiers: Modifiers,
        toggle: bool,
    ) -> Task<Message> {
        if !self.can_browse() || self.network_map.visible || !self.visible_row_keys().contains(&row)
        {
            return Task::none();
        }
        let focus_only = modifiers.command() && !modifiers.shift() && !toggle;
        if !focus_only {
            if toggle
                && !modifiers.shift()
                && matches!(row, RowKey::Local(_))
                && self.selection.contains(&row)
            {
                self.selection.replace(None);
                self.badge_picker = None;
                self.dismiss_tree_context();
                self.notice = None;
                self.navigation.lead = Some(row);
                return self.navigation.reveal();
            }
            let previous = self.modifiers;
            self.modifiers = if toggle && !modifiers.shift() {
                Modifiers::COMMAND
            } else {
                modifiers
            };
            self.select_row(row.clone());
            self.modifiers = previous;
        }
        self.navigation.lead = Some(row);
        self.navigation.reveal()
    }

    pub(super) fn focus_accessible_row(&mut self, row: RowKey, focus: bool) -> Task<Message> {
        if !self.can_browse() || self.network_map.visible || !self.visible_row_keys().contains(&row)
        {
            return Task::none();
        }
        self.navigation.lead = Some(row);
        let reveal = self.navigation.reveal();
        if focus {
            self.navigation.focus_tree().chain(reveal)
        } else {
            reveal
        }
    }
}
