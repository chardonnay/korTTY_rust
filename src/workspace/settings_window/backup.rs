use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};

use iced::keyboard::{Key, key::Named};
use iced::widget::{
    self, button, column, container, pick_list, radio, row, rule, text, text_input,
};
use iced::{Alignment, Element, Length, Task, font, window};

use crate::connection_window::CredentialChoice;
use crate::profile_backup::preferences::{
    EncryptionMode, Interval, MAX_RETENTION, Preferences, validate_directory,
};
use crate::snippets::recipients::Choice as Recipient;
use crate::vault_window::{Kind, VaultWindow};
use crate::workspace::dialog_design::{self, keyboard_table};

use super::{
    Desktop, Dialog, Message, Section, Setting, Workspace, folder_picker, frame, highlighted,
};

const MAX_DIRECTORY_BYTES: usize = 4096;
const DIRECTORY_ERROR: &str = "Enter an absolute backup folder without parent path components.";
const LABEL_WIDTH: f32 = 170.0;

#[derive(Clone, Debug)]
pub enum Edit {
    Retention(String),
    StepRetention(bool),
    Encryption(EncryptionMode),
    Credential(Option<String>),
    OpenVault,
    Recipient(Option<String>),
    OpenRecipients,
    Interval(Interval),
    Directory(String),
    Browse,
}

#[derive(Default)]
pub(super) struct Editor {
    retention: Option<String>,
    directory: Option<Result<String, &'static str>>,
}

#[derive(Clone, Eq, PartialEq)]
struct Choice {
    id: Option<String>,
    label: String,
}

impl fmt::Display for Choice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.label)
    }
}

impl Editor {
    pub(super) fn merge(
        &self,
        edit: &Preferences,
        initial: &Preferences,
        current: &Preferences,
        interval_managed: bool,
        directory_managed: bool,
    ) -> Result<Preferences, &'static str> {
        let mut next = current.clone();
        if let Some(retention) = self.retention.as_deref().map(parse_retention).transpose()?
            && retention != initial.retention
        {
            next.retention = retention;
        }
        if edit.credential != initial.credential {
            next.credential.clone_from(&edit.credential);
        }
        if edit.encryption != initial.encryption {
            next.encryption = edit.encryption;
        }
        if edit.recipient != initial.recipient {
            next.recipient.clone_from(&edit.recipient);
        }
        if !interval_managed && edit.interval != initial.interval {
            next.interval = edit.interval;
        }
        if !directory_managed && let Some(directory) = &self.directory {
            let directory = parse_directory(directory.as_deref().map_err(|error| *error)?)?;
            if directory != initial.directory {
                next.directory = directory;
            }
        }
        Ok(next)
    }

    fn retention_text(&self, current: u8) -> Cow<'_, str> {
        self.retention
            .as_deref()
            .map_or_else(|| Cow::Owned(current.to_string()), Cow::Borrowed)
    }

    fn directory_text<'a>(
        &'a self,
        draft: &'a Preferences,
        managed: Option<&'a Path>,
    ) -> Cow<'a, str> {
        if let Some(path) = managed {
            return path.to_string_lossy();
        }
        if let Some(directory) = &self.directory {
            return Cow::Borrowed(directory.as_deref().unwrap_or_default());
        }
        draft
            .directory
            .as_deref()
            .map(Path::to_string_lossy)
            .unwrap_or_default()
    }
}

impl Workspace {
    pub(super) fn update_backup_settings(&mut self, id: window::Id, edit: Edit) -> Task<Desktop> {
        let Some(dialog) = self.settings.dialog_mut(id) else {
            return Task::none();
        };
        if dialog.section != Section::Backup
            || self.clipboard.policy.problem.is_some()
            || dialog.folder_picker.is_some()
        {
            return Task::none();
        }
        let encryption = dialog.draft.backup.encryption;
        if matches!(edit, Edit::OpenVault) && encryption == EncryptionMode::Password {
            let owner = dialog.owner;
            return self.show_vault(owner);
        }
        if matches!(edit, Edit::OpenRecipients) && encryption == EncryptionMode::OpenPgp {
            return self.show_openpgp(id);
        }
        if encryption == EncryptionMode::Password
            && let Edit::Credential(credential) = edit
        {
            if credential.as_ref().is_none_or(|id| {
                self.credential_choices(Kind::ArchivePassword)
                    .iter()
                    .any(|choice| &choice.id == id)
            }) && let Some(dialog) = self.settings.dialog_mut(id)
            {
                dialog.draft.backup.credential = credential;
                dialog.problem = None;
            }
            return Task::none();
        }
        if encryption == EncryptionMode::OpenPgp
            && let Edit::Recipient(recipient) = edit
        {
            if recipient.as_ref().is_none_or(|fingerprint| {
                self.backup_recipient_choices()
                    .iter()
                    .any(|choice| !choice.revoked() && choice.fingerprint() == fingerprint)
            }) && let Some(dialog) = self.settings.dialog_mut(id)
            {
                dialog.draft.backup.recipient = recipient;
                dialog.problem = None;
            }
            return Task::none();
        }

        let policy = &self.clipboard.policy.backup;
        match edit {
            Edit::Retention(value) => {
                dialog.backup.retention = Some(if value.len() <= 3 {
                    value
                } else {
                    String::new()
                });
            }
            Edit::StepRetention(increase) => {
                let current =
                    parse_retention(&dialog.backup.retention_text(dialog.draft.backup.retention))
                        .unwrap_or(dialog.draft.backup.retention);
                let next = if increase {
                    current.saturating_add(1).min(MAX_RETENTION)
                } else {
                    current.saturating_sub(1)
                };
                dialog.backup.retention = Some(next.to_string());
            }
            Edit::Encryption(mode) => {
                dialog.draft.backup.encryption = mode;
                dialog.problem = None;
                return widget::operation::focus(encryption_id(dialog, mode));
            }
            Edit::Interval(interval) if policy.interval.is_none() => {
                dialog.draft.backup.interval = interval;
            }
            Edit::Directory(value) if policy.directory.is_none() => {
                dialog.backup.directory = Some(if value.len() <= MAX_DIRECTORY_BYTES {
                    Ok(value)
                } else {
                    Err("Enter a backup folder path of at most 4096 UTF-8 bytes.")
                });
            }
            Edit::Browse if policy.directory.is_none() => {
                let folder =
                    parse_directory(&dialog.backup.directory_text(&dialog.draft.backup, None))
                        .ok()
                        .flatten();
                return self.pick_settings_folder(id, folder_picker::Target::Backup, folder);
            }
            _ => return Task::none(),
        }
        dialog.problem = None;
        Task::none()
    }

    pub(super) fn backup_settings_page<'a>(&'a self, dialog: &'a Dialog) -> Element<'a, Desktop> {
        if self.clipboard.policy.problem.is_some() {
            return column![
                text("Backup Settings").size(19),
                text("Backups are unavailable while the managed policy cannot be loaded."),
            ]
            .spacing(12)
            .into();
        }

        let policy = &self.clipboard.policy.backup;
        let editor = &dialog.backup;
        let draft = &dialog.draft.backup;
        let id = dialog.id;
        let retention = editor.retention_text(draft.retention);
        let retained = parse_retention(&retention).ok();
        let retention: Element<'_, Desktop> = row![
            text("Maximum number of backups")
                .size(13)
                .width(LABEL_WIDTH),
            button("−").on_press_maybe(
                (retained != Some(0)).then(|| wrap(id, Edit::StepRetention(false)))
            ),
            dialog.reveal_input(
                Setting::BackupRetention,
                true,
                text_input("0–100", &retention)
                    .width(60)
                    .on_input(move |value| wrap(id, Edit::Retention(value))),
            ),
            button("+").on_press_maybe(
                (retained != Some(MAX_RETENTION)).then(|| wrap(id, Edit::StepRetention(true)))
            ),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into();

        let (protection, credential_available) = self.backup_protection(draft, dialog);

        let interval = policy.interval.unwrap_or(draft.interval);
        let directory = editor.directory_text(draft, policy.directory.as_deref());
        let interval_control: Element<'_, Desktop> = if policy.interval.is_some() {
            text(interval.to_string()).into()
        } else {
            pick_list(Interval::ALL, Some(interval), move |interval| {
                wrap(id, Edit::Interval(interval))
            })
            .keyboard_navigation(
                dialog.control_id(Setting::AutomaticBackup, policy.directory.is_some()),
            )
            .into()
        };
        let schedule = row![
            text("Schedule").size(13).width(LABEL_WIDTH),
            interval_control,
            policy
                .interval
                .is_some()
                .then(|| text("Managed by policy").size(13)),
        ]
        .spacing(6)
        .align_y(Alignment::Center);
        let folder = row![
            text("Folder").size(13).width(LABEL_WIDTH),
            dialog.reveal_input(
                Setting::AutomaticBackup,
                policy.directory.is_none(),
                text_input("Choose an existing folder", &directory).on_input_maybe(
                    policy
                        .directory
                        .is_none()
                        .then_some(move |value| wrap(id, Edit::Directory(value)))
                ),
            ),
            folder_picker::browse_button(
                (policy.directory.is_none() && dialog.folder_picker.is_none())
                    .then(|| wrap(id, Edit::Browse))
            ),
            policy
                .directory
                .is_some()
                .then(|| text("Managed by policy").size(13)),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let status = if policy.directory.is_none()
            && let Some(Err(error)) = editor.directory
        {
            Cow::Borrowed(error)
        } else {
            self.automatic_backup_status(draft, interval, &directory, credential_available)
        };
        let automatic: Element<'_, Desktop> = column![
            row![
                heading("Automatic backup"),
                frame::section_guide(id, Section::Backup, "#settings-automatic-backup", "Open in manual"),
            ].spacing(8).align_y(Alignment::Center).wrap(),
            text("kortty writes an encrypted backup on this schedule when the folder and selected encryption are available.").size(14),
            schedule,
            folder,
            text(status).size(14),
        ].spacing(8).into();
        let progress = &self.backup_progress;
        let last_backup = progress
            .last_backup
            .map_or_else(|| "No successful backup yet".to_owned(), local_timestamp);
        let last_directory = progress
            .last_directory
            .as_deref()
            .map(|path| format!("Last backup folder: {}", path.display()));
        column![
            heading("Backup Settings"),
            highlighted(dialog, Setting::BackupRetention, retention),
            text("0 = unlimited. Otherwise the oldest backups are automatically deleted.").size(13),
            heading("Encryption (Required)"),
            highlighted(dialog, Setting::BackupCredential, protection),
            rule::horizontal(1),
            highlighted(dialog, Setting::AutomaticBackup, automatic),
            rule::horizontal(1),
            text(format!("Last backup: {last_backup}")),
            last_directory.map(|directory| text(directory).size(13)),
        ]
        .spacing(10)
        .max_width(850)
        .into()
    }

    fn backup_protection(
        &self,
        draft: &Preferences,
        dialog: &Dialog,
    ) -> (Element<'static, Desktop>, bool) {
        let id = dialog.id;
        let password = credential_options(
            self.credential_choices(Kind::ArchivePassword),
            draft.credential.as_deref(),
        );
        let recipients =
            recipient_options(self.backup_recipient_choices(), draft.recipient.as_deref());
        let use_password = draft.encryption == EncryptionMode::Password;
        let (options, selected) = if use_password { &password } else { &recipients };
        let available = selected.id.is_some() && options.contains(selected);
        let help = if use_password {
            "Keep the ZIP password somewhere you can access without this backup."
        } else {
            "Keep access to the recipient’s private key to restore this backup."
        };
        (
            column![
                encryption_radio(dialog, EncryptionMode::Password, "ZIP with Password"),
                protection_field(
                    id,
                    use_password,
                    "Password credential",
                    password,
                    Edit::Credential,
                    "Open Vault…",
                    Edit::OpenVault
                ),
                encryption_radio(dialog, EncryptionMode::OpenPgp, "OpenPGP Encryption"),
                protection_field(
                    id,
                    !use_password,
                    "OpenPGP recipient",
                    recipients,
                    Edit::Recipient,
                    "Manage Recipients…",
                    Edit::OpenRecipients
                ),
                text(help).size(12).style(text::secondary),
            ]
            .spacing(8)
            .into(),
            available,
        )
    }

    fn automatic_backup_status<'a>(
        &'a self,
        draft: &Preferences,
        interval: Interval,
        directory: &str,
        credential_available: bool,
    ) -> Cow<'a, str> {
        if interval == Interval::Off {
            return "Automatic backup is off.".into();
        }
        let directory = match parse_directory(directory) {
            Ok(Some(path)) => path,
            Ok(None) => return "Choose a folder before automatic backups can run.".into(),
            Err(error) => return error.into(),
        };
        let reference = match draft.encryption {
            EncryptionMode::Password if draft.credential.is_none() => {
                return "Select a ZIP archive password from the vault.".into();
            }
            EncryptionMode::OpenPgp if draft.recipient.is_none() => {
                return "Select an enrolled OpenPGP recipient.".into();
            }
            EncryptionMode::Password => draft.credential.as_ref(),
            EncryptionMode::OpenPgp => draft.recipient.as_ref(),
        };
        let policy = &self.clipboard.policy.backup;
        let saved = &self.backup_preferences;
        let saved_interval = policy.interval.unwrap_or(saved.interval);
        let saved_directory = policy.directory.as_ref().or(saved.directory.as_ref());
        if interval != saved_interval
            || Some(&directory) != saved_directory
            || draft.encryption != saved.encryption
            || reference
                != match saved.encryption {
                    EncryptionMode::Password => saved.credential.as_ref(),
                    EncryptionMode::OpenPgp => saved.recipient.as_ref(),
                }
        {
            return "Changes take effect after Save.".into();
        }
        if !credential_available && draft.encryption == EncryptionMode::OpenPgp {
            return "The selected OpenPGP recipient is unavailable or revoked.".into();
        }
        if let Some(status) = &self.backup_status {
            return Cow::Borrowed(status);
        }
        if !credential_available {
            if self
                .vault
                .as_ref()
                .is_some_and(VaultWindow::can_manage_environments)
            {
                return "The selected ZIP archive password is unavailable in the vault.".into();
            }
            return "Waiting for the vault to be unlocked.".into();
        }
        self.backup_progress.last_auto.map_or_else(
            || "No automatic backup yet.".into(),
            |when| format!("Last automatic backup: {}", local_timestamp(when)).into(),
        )
    }
}

fn heading(label: &'static str) -> widget::Text<'static> {
    text(label)
        .size(14)
        .font(dialog_design::ui_font(font::Weight::Bold))
}

fn encryption_id(dialog: &Dialog, mode: EncryptionMode) -> widget::Id {
    dialog
        .input_target(
            Setting::BackupCredential,
            dialog.draft.backup.encryption == mode,
        )
        .cloned()
        .unwrap_or_else(|| {
            widget::Id::new(match mode {
                EncryptionMode::Password => "settings-backup-password",
                EncryptionMode::OpenPgp => "settings-backup-openpgp",
            })
        })
}

fn encryption_radio(
    dialog: &Dialog,
    mode: EncryptionMode,
    label: &'static str,
) -> Element<'static, Desktop> {
    let id = dialog.id;
    let selected = dialog.draft.backup.encryption;
    let radio = radio(label, mode, Some(selected), move |mode| {
        wrap(id, Edit::Encryption(mode))
    })
    .size(16)
    .text_size(13)
    .style(dialog_design::form_radio);
    keyboard_table::control_with_id(
        radio.into(),
        encryption_id(dialog, mode),
        move |key, modifiers, repeat| {
            use keyboard_table::TableKey;
            if !modifiers.is_empty() {
                return TableKey::Ignored;
            }
            let other = match mode {
                EncryptionMode::Password => EncryptionMode::OpenPgp,
                EncryptionMode::OpenPgp => EncryptionMode::Password,
            };
            let next = match key {
                Key::Named(Named::Space | Named::Enter) => mode,
                Key::Named(
                    Named::ArrowUp | Named::ArrowDown | Named::ArrowLeft | Named::ArrowRight,
                ) => other,
                _ => return TableKey::Ignored,
            };
            TableKey::Handled(
                (!repeat && next != selected).then(|| wrap(id, Edit::Encryption(next))),
            )
        },
    )
}

fn protection_field(
    id: window::Id,
    enabled: bool,
    label: &'static str,
    (options, selected): (Vec<Choice>, Choice),
    select: fn(Option<String>) -> Edit,
    manage: &'static str,
    manage_edit: Edit,
) -> Element<'static, Desktop> {
    let field: Element<'_, Desktop> = if enabled {
        pick_list(options, Some(selected), move |choice| {
            wrap(id, select(choice.id))
        })
        .width(Length::Fill)
        .text_size(13)
        .keyboard_navigation(widget::Id::new("settings-backup-credential"))
        .into()
    } else {
        button(row![
            text(selected.label)
                .size(13)
                .width(Length::Fill)
                .wrapping(text::Wrapping::None),
            text("▾").size(13),
        ])
        .width(Length::Fill)
        .style(dialog_design::secondary_button)
        .into()
    };
    let open = enabled.then(|| wrap(id, manage_edit));
    row![
        text(label).size(13).width(LABEL_WIDTH).style(if enabled {
            text::default
        } else {
            text::secondary
        }),
        container(field).width(Length::Fill).max_width(300),
        keyboard_table::action(
            dialog_design::secondary_action(manage)
                .on_press_maybe(open.clone())
                .into(),
            open,
            true,
        ),
    ]
    .align_y(Alignment::Center)
    .spacing(8)
    .into()
}

fn parse_retention(value: &str) -> Result<u8, &'static str> {
    value
        .parse::<u8>()
        .ok()
        .filter(|&value| value <= MAX_RETENTION)
        .ok_or("Enter a maximum backup count from 0 to 100.")
}

fn parse_directory(value: &str) -> Result<Option<PathBuf>, &'static str> {
    if value.trim().is_empty() {
        return Ok(None);
    }
    let path = Path::new(value);
    validate_directory(path).map_err(|_| DIRECTORY_ERROR)?;
    Ok(Some(path.to_path_buf()))
}

fn credential_options(
    available: Vec<CredentialChoice>,
    current: Option<&str>,
) -> (Vec<Choice>, Choice) {
    let mut label_counts = HashMap::new();
    for credential in &available {
        *label_counts
            .entry(credential.label.as_str())
            .or_insert(0usize) += 1;
    }
    let mut choices = vec![Choice {
        id: None,
        label: "No stored password".into(),
    }];
    choices.extend(available.iter().map(|credential| {
        let label = if label_counts.get(credential.label.as_str()).copied() == Some(1) {
            credential.label.clone()
        } else {
            format!("{} ({})", credential.label, credential.id)
        };
        Choice {
            id: Some(credential.id.clone()),
            label,
        }
    }));
    choices[1..].sort_by(|first, second| first.label.cmp(&second.label));
    let selected = choices
        .iter()
        .find(|choice| choice.id.as_deref() == current)
        .cloned()
        .unwrap_or_else(|| Choice {
            id: current.map(str::to_owned),
            label: "Saved vault password (locked or unavailable)".into(),
        });
    (choices, selected)
}

fn recipient_options(available: Vec<Recipient>, current: Option<&str>) -> (Vec<Choice>, Choice) {
    let mut choices = vec![Choice {
        id: None,
        label: "No recipient selected".into(),
    }];
    choices.extend(
        available
            .into_iter()
            .filter(|recipient| !recipient.revoked())
            .map(|recipient| Choice {
                id: Some(recipient.fingerprint().into()),
                label: recipient.to_string(),
            }),
    );
    choices[1..].sort_by(|first, second| first.label.cmp(&second.label));
    let selected = choices
        .iter()
        .find(|choice| choice.id.as_deref() == current)
        .cloned()
        .unwrap_or_else(|| Choice {
            id: current.map(str::to_owned),
            label: "Saved OpenPGP recipient (unavailable)".into(),
        });
    (choices, selected)
}

fn local_timestamp(when: jiff::Timestamp) -> String {
    when.to_zoned(jiff::tz::TimeZone::system())
        .strftime("%d.%m.%Y %H:%M:%S")
        .to_string()
}

fn wrap(id: window::Id, edit: Edit) -> Desktop {
    Desktop::Settings(Message::Backup(id, edit))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::settings_window::search_matches;

    fn settings() -> (Workspace, window::Id) {
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Backup));
        let id = workspace.settings.0.as_ref().unwrap().id;
        (workspace, id)
    }

    fn edit(workspace: &mut Workspace, id: window::Id, edit: Edit) {
        let _ = workspace.update_settings(Message::Backup(id, edit));
    }

    #[test]
    fn backup_settings_are_searchable_and_cancel_discards_drafts() {
        assert_eq!(
            &Section::ALL[4..12],
            &[
                Section::Terminal,
                Section::Messaging,
                Section::Video,
                Section::Backup,
                Section::Logging,
                Section::Export,
                Section::Updates,
                Section::Window,
            ],
        );
        assert_eq!(
            search_matches("backup retention").collect::<Vec<_>>(),
            [Setting::BackupRetention],
        );
        let (mut workspace, id) = settings();
        assert!(workspace.settings_view(id).is_some());
        let defaults = Preferences::default();
        assert_eq!(defaults.retention, 10);
        assert_eq!(defaults.interval, Interval::Weekly);

        edit(&mut workspace, id, Edit::Retention("0".into()));
        edit(&mut workspace, id, Edit::Interval(Interval::Daily));
        edit(
            &mut workspace,
            id,
            Edit::Directory("relative/folder".into()),
        );
        edit(&mut workspace, id, Edit::Credential(Some("a".repeat(32))));
        let _ = workspace.update_settings(Message::FontSize(id, 42));
        let _ = workspace.save_settings_to(id, |_| panic!("invalid backup reached persistence"));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert_eq!(dialog.section, Section::Backup);
        assert_eq!(dialog.problem.as_deref(), Some(DIRECTORY_ERROR));
        assert_eq!(dialog.draft.backup.credential, None);

        let _ = workspace.update_settings(Message::Cancel(id));
        assert!(workspace.settings.title(id).is_none());
        assert_eq!(workspace.backup_preferences, defaults);
        assert_eq!(
            workspace.window_settings,
            super::super::WindowSettings::default()
        );
    }

    #[test]
    fn backup_settings_managed_fields_are_independently_locked_on_update_and_save() {
        let (mut workspace, id) = settings();
        let local_folder = std::env::temp_dir().join("local-folder");
        let managed_folder = std::env::temp_dir().join("managed-folder");
        workspace.clipboard.policy.backup.interval = Some(Interval::Monthly);
        edit(&mut workspace, id, Edit::Interval(Interval::Off));
        edit(
            &mut workspace,
            id,
            Edit::Directory(local_folder.to_str().unwrap().to_owned()),
        );
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert_eq!(dialog.draft.backup.interval, Interval::Weekly);
        let editable_directory = dialog
            .backup
            .merge(
                &dialog.draft.backup,
                &dialog.initial.backup,
                &workspace.backup_preferences,
                true,
                false,
            )
            .unwrap();
        assert_eq!(editable_directory.directory, Some(local_folder));
        assert_eq!(editable_directory.interval, Interval::Weekly);

        workspace.clipboard.policy.backup.interval = None;
        workspace.clipboard.policy.backup.directory = Some(managed_folder.clone());
        edit(&mut workspace, id, Edit::Directory("stale input".into()));
        edit(&mut workspace, id, Edit::Browse);
        edit(&mut workspace, id, Edit::Interval(Interval::Off));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert!(dialog.folder_picker.is_none());
        assert_eq!(
            dialog
                .backup
                .directory_text(&dialog.draft.backup, Some(&managed_folder)),
            managed_folder.to_string_lossy(),
        );
        let editable_interval = dialog
            .backup
            .merge(
                &dialog.draft.backup,
                &dialog.initial.backup,
                &workspace.backup_preferences,
                false,
                true,
            )
            .unwrap();
        assert_eq!(editable_interval.directory, None);
        assert_eq!(editable_interval.interval, Interval::Off);
    }

    #[test]
    fn backup_settings_retention_and_oversized_directory_are_validated_before_save() {
        let defaults = Preferences::default();
        let editor = Editor {
            retention: Some("100".into()),
            directory: Some(Err("path too long")),
        };
        assert_eq!(
            editor.merge(&defaults, &defaults, &defaults, false, false),
            Err("path too long"),
        );
        let managed = editor
            .merge(&defaults, &defaults, &defaults, false, true)
            .unwrap();
        assert_eq!(managed.retention, 100);
        assert!(parse_retention("101").is_err());
        assert!(parse_retention("").is_err());
    }

    #[test]
    fn backup_settings_switches_encryption_and_retains_the_inactive_reference() {
        let initial = Preferences {
            credential: Some("a".repeat(32)),
            recipient: Some("A".repeat(40)),
            ..Preferences::default()
        };
        let mut workspace = Workspace {
            backup_preferences: initial.clone(),
            ..Workspace::default()
        };
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Backup));
        let id = workspace.settings.0.as_ref().unwrap().id;

        edit(
            &mut workspace,
            id,
            Edit::Encryption(EncryptionMode::OpenPgp),
        );
        edit(&mut workspace, id, Edit::Credential(None));
        edit(&mut workspace, id, Edit::Recipient(Some("B".repeat(40))));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert_eq!(dialog.draft.backup.credential, initial.credential);
        assert_eq!(dialog.draft.backup.recipient, initial.recipient);
        let next = dialog
            .backup
            .merge(
                &dialog.draft.backup,
                &dialog.initial.backup,
                &workspace.backup_preferences,
                false,
                false,
            )
            .unwrap();
        assert_eq!(next.encryption, EncryptionMode::OpenPgp);
        assert!(workspace.settings_view(id).is_some());
        assert_eq!(workspace.backup_preferences, initial);

        edit(&mut workspace, id, Edit::Recipient(None));
        edit(
            &mut workspace,
            id,
            Edit::Encryption(EncryptionMode::Password),
        );
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert!(dialog.draft.backup.recipient.is_none());
        assert_eq!(dialog.draft.backup.credential, initial.credential);
        let _ = workspace.update_settings(Message::Cancel(id));
        assert_eq!(workspace.backup_preferences, initial);
    }

    #[test]
    fn backup_settings_openpgp_manager_keeps_the_settings_draft_and_owner_open() {
        let (mut workspace, settings) = settings();
        let owner = workspace.settings.0.as_ref().unwrap().owner;
        edit(
            &mut workspace,
            settings,
            Edit::Encryption(EncryptionMode::OpenPgp),
        );
        edit(&mut workspace, settings, Edit::OpenRecipients);

        let recipients = workspace.openpgp_for_source(settings).unwrap();
        assert_ne!(recipients, settings);
        assert_eq!(workspace.owner_dialog(owner).unwrap().0, recipients);
        assert!(workspace.snippets.is_empty());
        let _ =
            workspace.save_settings_to(settings, |_| panic!("modal settings reached persistence"));
        let _ = workspace.update_settings(Message::Cancel(settings));
        let _ = workspace.update(Desktop::Window(owner, window::Event::CloseRequested));

        assert!(workspace.windows.contains_key(&owner));
        let draft = &workspace.settings.0.as_ref().unwrap().draft;
        assert_eq!(draft.backup.encryption, EncryptionMode::OpenPgp);
    }
}
