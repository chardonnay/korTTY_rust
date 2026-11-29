//! Focus and scrolling confined to one native AI Manager child window.

use crate::workspace::dialog_design;
use iced::widget::{Id, container, scrollable};
use iced::{Element, Length, Task};

pub(super) struct Navigation {
    scope: Id,
    content: Id,
    viewport: Id,
}
impl Default for Navigation {
    fn default() -> Self {
        Self {
            scope: Id::unique(),
            content: Id::unique(),
            viewport: Id::unique(),
        }
    }
}
impl Navigation {
    pub(super) fn wrap<'a, Message: 'a>(&self, view: Element<'a, Message>) -> Element<'a, Message> {
        container(view)
            .id(self.scope.clone())
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
    pub(super) fn scroll<'a, Message: 'a>(
        &self,
        view: impl Into<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        container(
            scrollable(view)
                .id(self.viewport.clone())
                .height(Length::Fill),
        )
        .id(self.content.clone())
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
    pub(super) fn viewport(&self) -> Id {
        self.viewport.clone()
    }
    pub(super) fn focus_next<Message: 'static>(&self, backwards: bool) -> Task<Message> {
        self.focus_next_in(backwards, self.content.clone(), self.viewport.clone())
    }
    pub(super) fn focus_next_in<Message: 'static>(
        &self,
        backwards: bool,
        content: Id,
        viewport: Id,
    ) -> Task<Message> {
        dialog_design::focus::cycle(self.scope.clone(), backwards)
            .chain(dialog_design::scroll::reveal_focused(content, viewport))
    }
}

pub(super) fn action<'a, Message: Clone + 'a>(
    button: iced::widget::Button<'a, Message>,
    message: Option<Message>,
) -> Element<'a, Message> {
    dialog_design::keyboard_table::action(
        button.on_press_maybe(message.clone()).into(),
        message,
        true,
    )
}
