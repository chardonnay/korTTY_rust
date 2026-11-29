//! Keyboard actions bound to one terminal-close review and its owner.

use iced::widget::{Id, button, column, container, row, text};
use iced::{Element, window};

use super::{Message, SerialClose, dialog_design};

pub(super) fn scope(owner: window::Id, request: u64) -> Id {
    Id::from(format!("terminal-close-review-{owner:?}-{request}"))
}

fn action_id(owner: window::Id, request: u64, confirmed: bool) -> Id {
    Id::from(format!(
        "terminal-close-review-action-{owner:?}-{request}-{confirmed}"
    ))
}

pub(super) fn view(
    owner: window::Id,
    request: u64,
    action: SerialClose,
) -> Element<'static, Message> {
    let prompt = match action {
        SerialClose::Quit => "Close this window's terminal sessions before quitting?",
        SerialClose::Window => "Close this window and its terminal sessions?",
        SerialClose::Tab(_) => "Close this tab and its terminal sessions?",
        SerialClose::TabBatch(_) => "Close these tabs and their terminal sessions?",
        SerialClose::Pane { .. } => "Close this terminal session?",
    };
    let control = |label, confirmed| {
        let message = Message::ConfirmSerialClose(owner, request, confirmed);
        dialog_design::keyboard_table::action_with_id(
            button(label).on_press(message.clone()).into(),
            Some(message),
            true,
            Some(action_id(owner, request, confirmed)),
        )
    };
    let content = column![
        text(prompt).size(18),
        row![
            control("Cancel", false),
            control(
                if matches!(action, SerialClose::Quit) {
                    "Continue"
                } else {
                    "Close"
                },
                true,
            ),
        ]
        .spacing(8),
    ]
    .padding(16)
    .spacing(12);
    container(content).id(scope(owner, request)).into()
}

#[cfg(test)]
mod tests;
