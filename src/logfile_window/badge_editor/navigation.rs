//! Focus and keyboard actions for the scrollable badge draft.

use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::Id;
use iced::{Element, Task};

use super::super::Message;
use crate::workspace::dialog_design::{focus, keyboard_table, scroll};
use keyboard_table::TableKey;

pub(in crate::logfile_window) struct Controls {
    pub(in crate::logfile_window) scope: Id,
    pub(in crate::logfile_window) scroll: Id,
    pub(in crate::logfile_window) name: Id,
    pub(in crate::logfile_window) color: Id,
    pub(in crate::logfile_window) style: Id,
    pub(in crate::logfile_window) components: [Id; 3],
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            scope: Id::unique(),
            scroll: Id::unique(),
            name: Id::unique(),
            color: Id::unique(),
            style: Id::unique(),
            components: std::array::from_fn(|_| Id::unique()),
        }
    }
}

impl Controls {
    pub(in crate::logfile_window) fn id(&self, tag: &str) -> Id {
        Id::from(format!("logfile-badges-{:?}-{tag}", self.scope))
    }
    pub(super) fn action<'a>(
        &self,
        tag: &str,
        content: Element<'a, Message>,
        message: Option<Message>,
        enter: bool,
    ) -> Element<'a, Message> {
        keyboard_table::action_with_id(content, message, enter, Some(self.id(tag)))
    }
    pub(super) fn component<'a>(
        &self,
        index: usize,
        value: u8,
        content: Element<'a, Message>,
    ) -> Element<'a, Message> {
        keyboard_table::control_with_id(
            content,
            self.components[index].clone(),
            move |key, modifiers, _repeat| {
                if !modifiers.is_empty() {
                    return TableKey::Ignored;
                }
                let next = match key {
                    Key::Named(Named::ArrowLeft | Named::ArrowDown) => value.saturating_sub(1),
                    Key::Named(Named::ArrowRight | Named::ArrowUp) => value.saturating_add(1),
                    Key::Named(Named::Home) => 0,
                    Key::Named(Named::End) => 255,
                    _ => return TableKey::Ignored,
                };
                TableKey::Handled(
                    (next != value)
                        .then_some(Message::Badge(super::Message::Component(index, next))),
                )
            },
        )
    }
    pub(super) fn keyboard(&self, key: &Key, modifiers: Modifiers) -> Option<Task<Message>> {
        (*key == Key::Named(Named::Tab) && (modifiers.is_empty() || modifiers == Modifiers::SHIFT))
            .then(|| {
                focus::cycle(self.scope.clone(), modifiers.shift()).chain(scroll::reveal_focused(
                    self.scope.clone(),
                    self.scroll.clone(),
                ))
            })
    }
    pub(super) fn root<'a>(
        &self,
        content: iced::widget::Container<'a, Message>,
    ) -> Element<'a, Message> {
        content.id(self.scope.clone()).into()
    }
}
