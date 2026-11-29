//! Keyboard actions bound to the current unsaved-file decision.

use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::{Id, button, column, row, text};
use iced::{Element, Task};

use super::{Discard, EditorWindow, Message, ReviewChoice};
use crate::workspace::dialog_design::{focus, keyboard_table};

impl EditorWindow {
    pub(super) fn request_discard(&mut self, discard: Discard) {
        if self.discard.as_ref() != Some(&discard) {
            self.discard_request += 1;
            self.discard = Some(discard);
        }
    }

    pub(crate) fn resolve_review_choice(&self, message: Message) -> Option<Message> {
        let Message::ReviewChoice(request, choice) = message else {
            return Some(message);
        };
        if request != self.discard_request || self.discard.is_none() || self.busy {
            return None;
        }
        match choice {
            ReviewChoice::KeepEditing => Some(Message::DecideDiscard(false)),
            ReviewChoice::Discard => Some(Message::DecideDiscard(true)),
            ReviewChoice::Save
                if self.close_decision_available()
                    && self.writable()
                    && (self.document.is_some() || !self.path.is_empty()) =>
            {
                Some(Message::SaveAndClose)
            }
            ReviewChoice::Save => None,
        }
    }

    pub(super) fn close_review_scope(&self) -> Id {
        Id::from(format!(
            "file-editor-review-{:?}-{}",
            self.editor_id, self.discard_request
        ))
    }

    fn review_action_id(&self, choice: ReviewChoice) -> Id {
        Id::from(format!(
            "file-editor-review-action-{:?}-{}-{choice:?}",
            self.editor_id, self.discard_request
        ))
    }

    pub(crate) fn close_review_key(
        &self,
        key: &Key,
        modifiers: Modifiers,
    ) -> Option<Task<Message>> {
        self.discard.as_ref()?;
        if self.busy {
            return None;
        }
        match key {
            Key::Named(Named::Tab) if modifiers.is_empty() || modifiers == Modifiers::SHIFT => {
                Some(focus::cycle(self.close_review_scope(), modifiers.shift()))
            }
            Key::Named(Named::Escape) if modifiers.is_empty() => Some(Task::done(
                Message::ReviewChoice(self.discard_request, ReviewChoice::KeepEditing),
            )),
            // Unfocused activation never supplies a default destructive choice.
            Key::Named(Named::Enter | Named::Space) if modifiers.is_empty() => Some(Task::none()),
            _ => None,
        }
    }

    pub(super) fn close_review_view(&self) -> Option<Element<'_, Message>> {
        let discard = self.discard.as_ref()?;
        let (question, action) = match discard {
            Discard::Open(_) => (
                "Discard unsaved changes and open the selected file?",
                "Discard and open",
            ),
            Discard::Close => (
                "Save changes before closing the editor?",
                "Discard and close",
            ),
        };
        let control = |label, choice, enabled: bool| {
            let message = enabled.then_some(Message::ReviewChoice(self.discard_request, choice));
            keyboard_table::action_with_id(
                button(label).on_press_maybe(message.clone()).into(),
                message,
                true,
                Some(self.review_action_id(choice)),
            )
        };
        let mut actions = row![
            control("Keep editing", ReviewChoice::KeepEditing, !self.busy),
            control(action, ReviewChoice::Discard, !self.busy),
        ];
        if matches!(discard, Discard::Close) && self.writable() {
            actions = actions.push(control(
                "Save and close",
                ReviewChoice::Save,
                !self.busy && (self.document.is_some() || !self.path.is_empty()),
            ));
        }
        Some(
            column![text(question), actions.spacing(8).wrap()]
                .spacing(6)
                .into(),
        )
    }
}

#[cfg(test)]
mod tests;
