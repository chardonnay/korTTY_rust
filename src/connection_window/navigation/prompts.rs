//! Each inline review owns a separate focus scope and action identity.

use super::*;
use crate::connection_window::{FolderDialog, tree_context};
use iced::widget::button;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Create,
    Rename,
    FolderDelete,
    Color,
    Isolation,
    Delete,
    Hide,
    Quick,
    Tag,
    Close,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PromptToken {
    id: Id,
    kind: Kind,
}

impl PromptToken {
    pub(in crate::connection_window) fn is_quick(&self) -> bool {
        self.kind == Kind::Quick
    }
}

pub(super) struct Prompt {
    token: PromptToken,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PromptAction {
    CommitFolder,
    CancelFolder,
    Delete(bool),
    Hide(bool),
    SaveQuick,
    CancelQuick,
    SaveTag,
    CancelTag,
    KeepEditing,
    DiscardAndClose,
}

impl PromptAction {
    fn message(self) -> Message {
        match self {
            Self::CommitFolder => Message::CommitGroup,
            Self::CancelFolder => Message::CancelGroup,
            Self::Delete(confirmed) => Message::ConfirmDelete(confirmed),
            Self::Hide(confirmed) => Message::ConfirmTeamworkHide(confirmed),
            Self::SaveQuick => Message::SaveQuick,
            Self::CancelQuick => Message::CancelQuick,
            Self::SaveTag => Message::TreeContext(tree_context::Message::SaveTag),
            Self::CancelTag => Message::TreeContext(tree_context::Message::Dismiss),
            Self::KeepEditing => Message::KeepEditing,
            Self::DiscardAndClose => Message::DiscardAndClose,
        }
    }
    fn allowed(self, kind: Kind) -> bool {
        match self {
            Self::CommitFolder | Self::CancelFolder => matches!(
                kind,
                Kind::Create | Kind::Rename | Kind::FolderDelete | Kind::Color | Kind::Isolation
            ),
            Self::Delete(_) => kind == Kind::Delete,
            Self::Hide(_) => kind == Kind::Hide,
            Self::SaveQuick | Self::CancelQuick => kind == Kind::Quick,
            Self::SaveTag | Self::CancelTag => kind == Kind::Tag,
            Self::KeepEditing | Self::DiscardAndClose => kind == Kind::Close,
        }
    }
}

impl Navigation {
    pub(in crate::connection_window) fn prompt_message(
        &self,
        action: PromptAction,
    ) -> Option<Message> {
        let token = self.prompt.as_ref()?.token.clone();
        action
            .allowed(token.kind)
            .then_some(Message::PromptAction(token, action))
    }

    pub(in crate::connection_window) fn field_id(&self, name: &str) -> Id {
        let scope = if matches!(name, "quick-name" | "quick-tag") {
            &self.scope
        } else {
            self.prompt
                .as_ref()
                .map_or(&self.scope, |prompt| &prompt.token.id)
        };
        Id::from(format!("connection-prompt-{scope:?}-{name}"))
    }

    pub(in crate::connection_window) fn prompt_button<'a>(
        &self,
        label: &'a str,
        action: PromptAction,
        enabled: bool,
    ) -> Element<'a, Message> {
        let message = self.prompt_message(action).filter(|_| enabled);
        let style = match action {
            PromptAction::CommitFolder
                if self
                    .prompt
                    .as_ref()
                    .is_some_and(|prompt| prompt.token.kind == Kind::FolderDelete) =>
            {
                button::danger
            }
            PromptAction::CancelFolder
            | PromptAction::Delete(false)
            | PromptAction::Hide(false)
            | PromptAction::CancelQuick
            | PromptAction::CancelTag
            | PromptAction::KeepEditing => button::secondary,
            PromptAction::Delete(true) | PromptAction::DiscardAndClose => button::danger,
            _ => button::primary,
        };
        keyboard_table::action_with_id(
            button(label)
                .style(style)
                .on_press_maybe(message.clone())
                .into(),
            message,
            true,
            Some(self.field_id(label)),
        )
    }

    pub(in crate::connection_window) fn prompt_root<'a>(
        &self,
        content: Element<'a, Message>,
    ) -> Element<'a, Message> {
        container(content)
            .id(self
                .prompt
                .as_ref()
                .map_or_else(|| self.field_id("idle"), |prompt| prompt.token.id.clone()))
            .width(Length::Fill)
            .into()
    }
}

impl ConnectionWindow {
    fn prompt_kind(&self) -> Option<Kind> {
        if self.busy {
            return None;
        }
        if self.confirming_close {
            return Some(Kind::Close);
        }
        if self.editor_title().is_some() {
            return None;
        }
        if !self.confirming_teamwork_hide.is_empty() {
            return Some(Kind::Hide);
        }
        if !self.confirming_delete.is_empty() {
            return Some(Kind::Delete);
        }
        if self.tree_context.has_prompt() {
            return Some(Kind::Tag);
        }
        if let Some(folder) = &self.folder {
            return Some(match folder {
                FolderDialog::Create { .. } => Kind::Create,
                FolderDialog::Rename { .. } => Kind::Rename,
                FolderDialog::Delete { .. } => Kind::FolderDelete,
                FolderDialog::Color { .. } => Kind::Color,
                FolderDialog::Isolation { .. } => Kind::Isolation,
            });
        }
        self.quick.as_ref().map(|_| Kind::Quick)
    }

    pub(in crate::connection_window) fn refresh_prompt_navigation(
        &mut self,
    ) -> Option<PromptToken> {
        let kind = self.prompt_kind();
        if self
            .navigation
            .prompt
            .as_ref()
            .map(|prompt| prompt.token.kind)
            == kind
        {
            return None;
        }
        self.navigation.prompt = kind.map(|kind| Prompt {
            token: PromptToken {
                id: Id::unique(),
                kind,
            },
        });
        self.navigation
            .prompt
            .as_ref()
            .map(|prompt| prompt.token.clone())
    }

    pub(crate) fn accept_prompt_action(
        &self,
        token: &PromptToken,
        action: PromptAction,
    ) -> Option<Message> {
        (!self.busy()
            && self.prompt_kind() == Some(token.kind)
            && self
                .navigation
                .prompt
                .as_ref()
                .is_some_and(|prompt| prompt.token == *token)
            && action.allowed(token.kind))
        .then(|| action.message())
    }

    pub(in crate::connection_window) fn prompt_focus(&self, token: &PromptToken) -> Task<Message> {
        if self.busy()
            || self.prompt_kind() != Some(token.kind)
            || !self
                .navigation
                .prompt
                .as_ref()
                .is_some_and(|prompt| prompt.token == *token)
        {
            return Task::none();
        }
        let name = match token.kind {
            Kind::Create | Kind::Rename => "folder-name",
            Kind::Tag => "tag-name",
            Kind::Color => "color-enabled",
            Kind::Isolation => "isolation",
            Kind::FolderDelete | Kind::Delete | Kind::Hide => "Cancel",
            Kind::Close => "Keep editing",
            Kind::Quick => "quick-name",
        };
        crate::settings_search::focus_if_present(self.navigation.field_id(name)).chain(
            scroll::reveal_focused(
                self.navigation.inspector_scope.clone(),
                self.navigation.inspector.clone(),
            ),
        )
    }

    pub(in crate::connection_window) fn prompt_tab_available(&self) -> bool {
        !self.busy() && self.prompt_kind().is_some()
    }

    pub(crate) fn queue_prompt_focus(&self) -> Task<Message> {
        self.navigation
            .prompt
            .as_ref()
            .map_or_else(Task::none, |prompt| {
                Task::done(Message::FocusPrompt(prompt.token.clone()))
            })
    }

    pub(in crate::connection_window) fn prompt_tab(
        &self,
        backwards: bool,
    ) -> Option<Task<Message>> {
        if !self.prompt_tab_available() {
            return None;
        }
        let prompt = self.navigation.prompt.as_ref()?;
        Some(
            focus::cycle(prompt.token.id.clone(), backwards).chain(scroll::reveal_focused(
                self.navigation.inspector_scope.clone(),
                self.navigation.inspector.clone(),
            )),
        )
    }
}
