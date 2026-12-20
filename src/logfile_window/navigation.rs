//! Scoped keyboard navigation for logfile tools and their confirmations.

use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::{Id, container};
use iced::{Element, Length, Task};

use super::{Manager, Message, Mode, Prompt, Window};
use crate::workspace::dialog_design::{focus, keyboard_table, scroll, secondary_action};
use keyboard_table::TableKey;

pub(super) struct Navigation {
    scope: Id,
    prompt: Id,
    pub(super) filter: Id,
    pub(super) prompt_input: Id,
    pub(super) selectors: [Id; 3],
    pub(super) table: Id,
    pub(super) lead: Id,
    pub(super) viewer_find: Id,
    pub(super) viewer_line: Id,
    pub(super) viewer_style: Id,
    pub(super) export_format: Id,
    pub(super) export_packing: Id,
}

impl Default for Navigation {
    fn default() -> Self {
        Self {
            scope: Id::unique(),
            prompt: Id::unique(),
            filter: Id::unique(),
            prompt_input: Id::unique(),
            selectors: std::array::from_fn(|_| Id::unique()),
            table: Id::unique(),
            lead: Id::unique(),
            viewer_find: Id::unique(),
            viewer_line: Id::unique(),
            viewer_style: Id::unique(),
            export_format: Id::unique(),
            export_packing: Id::unique(),
        }
    }
}

impl Navigation {
    pub(super) fn action_id(&self, label: &str) -> Id {
        Id::from(format!("logfile-manager-{:?}-{label}", self.scope))
    }

    pub(super) fn action<'a>(
        &self,
        label: &'a str,
        message: Message,
        enabled: bool,
    ) -> Element<'a, Message> {
        let message = enabled.then_some(message);
        keyboard_table::action_with_id(
            secondary_action(label)
                .on_press_maybe(message.clone())
                .into(),
            message,
            true,
            Some(self.action_id(label)),
        )
    }

    pub(super) fn root<'a>(&self, content: Element<'a, Message>) -> Element<'a, Message> {
        container(content)
            .id(self.scope.clone())
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    pub(super) fn toggle<'a>(
        &self,
        label: &str,
        content: Element<'a, Message>,
        message: Option<Message>,
    ) -> Element<'a, Message> {
        keyboard_table::action_with_id(content, message, false, Some(self.action_id(label)))
    }

    pub(super) fn prompt<'a>(&self, content: Element<'a, Message>) -> Element<'a, Message> {
        container(content).id(self.prompt.clone()).into()
    }

    pub(super) fn table<'a>(
        &self,
        content: Element<'a, Message>,
        manager: &Manager,
        enabled: bool,
    ) -> Element<'a, Message> {
        let rows: Vec<_> = manager
            .page_entries()
            .map(|entry| entry.path.clone())
            .collect();
        let current = manager
            .lead
            .as_ref()
            .and_then(|path| rows.iter().position(|row| row == path));
        let selected = manager
            .selected()
            .is_some_and(|entry| manager.lead.as_ref() == Some(&entry.path));
        keyboard_table::control_with_id_enabled(
            content,
            Id::from(format!("logfile-manager-list-{:?}", self.scope)),
            enabled && !rows.is_empty(),
            move |key, modifiers, repeat| {
                if modifiers.command()
                    && !modifiers.alt()
                    && !modifiers.shift()
                    && matches!(key, Key::Character(value) if value.eq_ignore_ascii_case("a"))
                {
                    return TableKey::Handled((!repeat).then_some(Message::SelectAll));
                }
                let Key::Named(key) = key else {
                    return TableKey::Ignored;
                };
                if *key == Named::Enter && modifiers.is_empty() {
                    return TableKey::Handled((!repeat && selected).then_some(Message::View));
                }
                let toggle = *key == Named::Space;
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
                    Named::Space => {
                        if repeat {
                            return TableKey::Handled(None);
                        }
                        Some(current.unwrap_or(0))
                    }
                    _ => return TableKey::Ignored,
                };
                TableKey::Handled(
                    destination
                        .and_then(|index| rows.get(index))
                        .map(|path| Message::NavigateSelection(path.clone(), modifiers, toggle)),
                )
            },
        )
    }

    pub(super) fn reveal_lead(&self) -> Task<Message> {
        scroll::reveal_row_above_horizontal_scrollbar(self.table.clone(), self.lead.clone(), 12.0)
    }
}

impl Window {
    pub(crate) fn search_available(&self) -> bool {
        self.badge_close.is_none() && self.pending.is_none() && self.prompt.is_none()
    }

    pub(crate) fn keyboard(&self, key: &Key, modifiers: Modifiers) -> Option<Task<Message>> {
        if crate::settings_search::find_shortcut(key, modifiers) {
            return Some(if self.search_available() {
                self.focus_search()
            } else {
                Task::none()
            });
        }
        if self.badge_close.is_none()
            && self.pending.is_none()
            && let Some(Prompt::Badges(editor)) = &self.prompt
        {
            return editor.keyboard(key, modifiers);
        }
        if *key == Key::Named(Named::Tab) && (modifiers.is_empty() || modifiers == Modifiers::SHIFT)
        {
            let in_prompt =
                self.badge_close.is_some() || self.pending.is_none() && self.prompt.is_some();
            let scope = if in_prompt {
                self.navigation.prompt.clone()
            } else {
                self.navigation.scope.clone()
            };
            let traversal = focus::cycle(scope, modifiers.shift());
            return Some(if !in_prompt && matches!(self.mode, Mode::Manager(_)) {
                traversal.chain(scroll::reveal_focused_in_table(
                    self.navigation.scope.clone(),
                    self.navigation.table.clone(),
                ))
            } else {
                traversal
            });
        }
        None
    }

    pub(super) fn focus_search(&self) -> Task<Message> {
        crate::settings_search::focus_if_present(match &self.mode {
            Mode::Manager(_) => self.navigation.filter.clone(),
            Mode::Viewer(_) => self.navigation.viewer_find.clone(),
        })
    }

    pub(super) fn navigate_selection(
        &mut self,
        path: std::path::PathBuf,
        modifiers: Modifiers,
        toggle: bool,
    ) -> Task<Message> {
        if self.pending.is_some() || self.prompt.is_some() {
            return Task::none();
        }
        let Mode::Manager(manager) = &mut self.mode else {
            return Task::none();
        };
        if !manager.page_entries().any(|entry| entry.path == path) {
            return Task::none();
        }
        if toggle && !modifiers.shift() {
            if !manager.selected.remove(&path) {
                manager.selected.insert(path.clone());
            }
            manager.selection_anchor = Some(path.clone());
            manager.lead = Some(path);
        } else if modifiers.command() && !modifiers.shift() {
            manager.lead = Some(path);
        } else if modifiers.shift() {
            let previous = manager.modifiers;
            manager.modifiers = modifiers;
            manager.select(path, None);
            manager.modifiers = previous;
        } else {
            manager.selected.clear();
            manager.selected.insert(path.clone());
            manager.selection_anchor = Some(path.clone());
            manager.lead = Some(path);
        }
        self.navigation.reveal_lead()
    }
}

#[cfg(test)]
mod tests;
