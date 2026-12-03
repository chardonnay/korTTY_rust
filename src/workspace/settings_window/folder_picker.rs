use std::path::PathBuf;
use std::sync::Arc;

use iced::{Element, Task, widget::button, window};

use super::{Desktop, Message, Section, Setting, Workspace, backup, logging_settings};
use crate::clipboard_policy::ClipboardPolicy;
use crate::workspace::dialog_design::keyboard_table;

pub(super) fn browse_button<'a>(message: Option<Desktop>) -> Element<'a, Desktop> {
    keyboard_table::action(
        button("Browse…")
            .style(button::secondary)
            .on_press_maybe(message.clone())
            .into(),
        message,
        true,
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Target {
    Backup,
    ApplicationLog,
    Journal,
}

impl Target {
    fn section(self) -> Section {
        match self {
            Self::Backup => Section::Backup,
            Self::ApplicationLog | Self::Journal => Section::Logging,
        }
    }

    fn setting(self) -> Setting {
        match self {
            Self::Backup => Setting::AutomaticBackup,
            Self::ApplicationLog => Setting::LogDirectory,
            Self::Journal => Setting::JournalDirectory,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Backup => "Choose backup folder",
            Self::ApplicationLog => "Choose application log folder",
            Self::Journal => "Choose journal folder",
        }
    }

    fn allowed(self, policy: &ClipboardPolicy) -> bool {
        policy.problem.is_none()
            && match self {
                Self::Backup => policy.backup.directory.is_none(),
                Self::ApplicationLog => policy.app_logging.directory().is_none(),
                Self::Journal => policy.terminal_logging.journal_directory().is_none(),
            }
    }
}

pub(super) struct Pending {
    target: Target,
    pub(super) ticket: Arc<()>,
}

impl Workspace {
    pub(super) fn pick_settings_folder(
        &mut self,
        id: window::Id,
        target: Target,
        start: Option<PathBuf>,
    ) -> Task<Desktop> {
        let Some(dialog) = self.settings.dialog_mut(id).filter(|dialog| {
            dialog.section == target.section()
                && dialog.folder_picker.is_none()
                && target.allowed(&self.clipboard.policy)
        }) else {
            return Task::none();
        };
        let ticket = Arc::new(());
        dialog.folder_picker = Some(Pending {
            target,
            ticket: ticket.clone(),
        });
        dialog.problem = None;
        crate::terminal_logging::pick_folder_with_title(
            id,
            start.filter(|path| path.is_absolute() && path.is_dir()),
            target.title(),
        )
        .map(move |folder| Desktop::Settings(Message::FolderPicked(id, ticket.clone(), folder)))
    }

    pub(super) fn finish_settings_folder(
        &mut self,
        id: window::Id,
        ticket: Arc<()>,
        folder: Option<PathBuf>,
    ) -> Task<Desktop> {
        let Some(dialog) = self.settings.dialog_mut(id).filter(|dialog| {
            dialog
                .folder_picker
                .as_ref()
                .is_some_and(|pending| Arc::ptr_eq(&pending.ticket, &ticket))
        }) else {
            return Task::none();
        };
        let target = dialog
            .folder_picker
            .take()
            .expect("matched folder picker")
            .target;
        if dialog.section != target.section() || !target.allowed(&self.clipboard.policy) {
            return Task::none();
        }
        let setting = target.setting();
        let reveal = dialog.reveal_result(setting);
        let Some(folder) = folder else {
            return reveal;
        };
        let Some(path) = folder
            .to_str()
            .filter(|value| value.len() <= 4096 && !value.chars().any(char::is_control))
            .filter(|_| {
                crate::profile_backup::preferences::validate_directory(&folder).is_ok()
                    && folder.is_dir()
            })
        else {
            dialog.problem = Some("Choose an existing folder with a valid absolute path.".into());
            return reveal;
        };
        let path = path.to_owned();
        let edit = match target {
            Target::Backup => Message::Backup(id, backup::Edit::Directory(path)),
            Target::ApplicationLog => Message::Logging(id, logging_settings::Edit::Directory(path)),
            Target::Journal => Message::Logging(id, logging_settings::Edit::JournalDirectory(path)),
        };
        self.update_settings(edit).chain(reveal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_picker_ignores_a_selection_after_policy_locks_the_folder() {
        let directory = tempfile::tempdir().unwrap();
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Backup));
        let id = workspace.settings.0.as_ref().unwrap().id;
        let _ = workspace.update_settings(Message::Backup(id, backup::Edit::Browse));
        let ticket = workspace
            .settings
            .0
            .as_ref()
            .unwrap()
            .folder_picker
            .as_ref()
            .unwrap()
            .ticket
            .clone();
        workspace.clipboard.policy.backup.directory = Some(directory.path().join("managed"));
        let _ = workspace.update_settings(Message::FolderPicked(
            id,
            ticket,
            Some(directory.path().to_owned()),
        ));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert!(dialog.folder_picker.is_none());
        let draft = dialog
            .backup
            .merge(
                &dialog.draft.backup,
                &dialog.initial.backup,
                &workspace.backup_preferences,
                false,
                false,
            )
            .unwrap();
        assert!(draft.directory.is_none());
    }
}
