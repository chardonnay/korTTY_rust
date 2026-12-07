use super::*;
use iced::Alignment;
use iced::font::Weight;
use iced::widget::{Row, column, row};

pub(in crate::workspace) mod java;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Program {
    Editor,
    Rsync,
}

impl Program {
    pub(super) const ALL: [Self; 2] = [Self::Editor, Self::Rsync];

    pub(super) fn setting(self) -> Setting {
        match self {
            Self::Editor => Setting::SftpExternalEditor,
            Self::Rsync => Setting::SftpRsyncProgram,
        }
    }

    fn value(self, settings: &WindowSettings) -> &str {
        match self {
            Self::Editor => &settings.sftp_external_editor,
            Self::Rsync => &settings.job_scheduler_rsync_program,
        }
    }

    pub(super) fn set(self, settings: &mut WindowSettings, path: String) {
        if path.len() <= 4096 {
            match self {
                Self::Editor => settings.sftp_external_editor = path,
                Self::Rsync => settings.job_scheduler_rsync_program = path,
            }
        }
    }

    pub(super) fn valid(self, settings: &WindowSettings) -> bool {
        WindowSettings::valid_sftp_program(self.value(settings))
    }

    fn view(self, dialog: &Dialog) -> Element<'_, Desktop> {
        let id = dialog.id;
        let setting = self.setting();
        let input = dialog.reveal_input(
            setting,
            true,
            text_input(
                match self {
                    Self::Editor => "Absolute native executable path",
                    Self::Rsync => "rsync",
                },
                self.value(&dialog.draft.preferences),
            )
            .size(13)
            .font(dialog_design::ui_font(Weight::Normal))
            .padding([7, 8])
            .on_input(move |path| Desktop::Settings(Message::SftpProgram(id, self, path)))
            .width(Length::Fill)
            .style(frame::input),
        );
        let browse_action = dialog
            .sftp_program_picker
            .is_none()
            .then_some(Desktop::Settings(Message::SftpBrowseProgram(id, self)));
        let browse = dialog_design::keyboard_table::action_with_id(
            dialog_design::secondary_action("Browse…")
                .style(frame::secondary)
                .on_press_maybe(browse_action.clone())
                .into(),
            browse_action,
            true,
            Some(widget::Id::new(match self {
                Self::Editor => "sftp-editor-browse",
                Self::Rsync => "sftp-rsync-browse",
            })),
        );
        form_row(
            dialog,
            setting,
            column![
                labeled(
                    setting,
                    row![input, browse]
                        .spacing(10)
                        .align_y(Alignment::Center)
                        .width(Length::Fill)
                ),
                (!self.valid(&dialog.draft.preferences)).then(|| input_error(
                    "Enter an absolute executable path without arguments, or leave it blank."
                )),
            ]
            .spacing(5),
        )
    }
}

pub(super) fn pick_program(
    owner: window::Id,
    program: Program,
    settings: &WindowSettings,
) -> Task<Option<std::path::PathBuf>> {
    let path = std::path::PathBuf::from(program.value(settings));
    window::run(owner, move |owner| {
        let picker = rfd::AsyncFileDialog::new()
            .set_parent(owner)
            .set_title(program.setting().label());
        let picker = if let Some(parent) = path.parent().filter(|parent| parent.is_absolute()) {
            picker.set_directory(parent)
        } else {
            picker
        };
        picker.pick_file()
    })
    .then(Task::future)
    .map(|file| file.map(|file| file.path().to_owned()))
}

#[derive(Clone, Copy, Debug)]
pub enum Number {
    Idle,
    Parallel,
    Compression,
}

impl Number {
    const ALL: [Self; 3] = [Self::Idle, Self::Parallel, Self::Compression];

    fn setting(self) -> Setting {
        match self {
            Self::Idle => Setting::SftpIdleMinutes,
            Self::Parallel => Setting::SftpParallel,
            Self::Compression => Setting::SftpArchiveCompression,
        }
    }

    fn bounds(self, policy: SftpConflictPolicy) -> RangeInclusive<i64> {
        match self {
            Self::Idle => 1..=i64::from(profile::RemoteProjectTool::MAX_IDLE_MINUTES),
            Self::Parallel => 1..=i64::from(policy.parallel_cap),
            Self::Compression => 0..=9,
        }
    }

    fn editable(self, preferences: &WindowSettings, policy: SftpConflictPolicy) -> bool {
        match self {
            Self::Idle => preferences.sftp_idle_minutes.is_some(),
            Self::Parallel => policy.transfer_allowed && policy.parallel_cap > 1,
            Self::Compression => true,
        }
    }
}

#[derive(Default)]
pub(super) struct Numbers {
    invalid: [Option<String>; Number::ALL.len()],
    disabled_idle_minutes: Option<u16>,
}

impl Numbers {
    pub(super) fn clear(&mut self, number: Number) {
        self.invalid[number as usize] = None;
    }

    pub(super) fn first_problem(
        &self,
        preferences: &WindowSettings,
        policy: SftpConflictPolicy,
    ) -> Option<Setting> {
        Number::ALL.into_iter().find_map(|number| {
            (number.editable(preferences, policy) && self.invalid[number as usize].is_some())
                .then(|| number.setting())
        })
    }

    pub(super) fn update(
        &mut self,
        preferences: &mut WindowSettings,
        policy: SftpConflictPolicy,
        number: Number,
        mut input: String,
    ) {
        if !number.editable(preferences, policy) {
            return;
        }
        input.truncate(input.floor_char_boundary(16));
        let Some(value) = input
            .trim()
            .parse::<i64>()
            .ok()
            .filter(|value| number.bounds(policy).contains(value))
        else {
            self.invalid[number as usize] = Some(input);
            return;
        };
        self.clear(number);
        match number {
            Number::Idle => preferences.sftp_idle_minutes = Some(value as u16),
            Number::Parallel => preferences.sftp_parallel_transfers = value as u8,
            Number::Compression => preferences.sftp_archive.level = value as u8,
        }
    }

    pub(super) fn set_idle_enabled(&mut self, preferences: &mut WindowSettings, enabled: bool) {
        if enabled {
            preferences
                .sftp_idle_minutes
                .get_or_insert(self.disabled_idle_minutes.unwrap_or(10));
        } else if let Some(minutes) = preferences.sftp_idle_minutes.take() {
            self.disabled_idle_minutes = Some(minutes);
            self.clear(Number::Idle);
        }
    }

    fn view<'a>(
        &self,
        dialog: &'a Dialog,
        number: Number,
        policy: SftpConflictPolicy,
    ) -> Element<'a, Desktop> {
        let id = dialog.id;
        let preferences = &dialog.draft.preferences;
        let setting = number.setting();
        let enabled = number.editable(preferences, policy);
        let last_valid = match number {
            Number::Idle => preferences
                .sftp_idle_minutes
                .or(self.disabled_idle_minutes)
                .unwrap_or(10)
                .to_string(),
            Number::Parallel => preferences
                .sftp_parallel_transfers
                .min(policy.parallel_cap)
                .to_string(),
            Number::Compression => preferences.sftp_archive.level.to_string(),
        };
        let invalid = self.invalid[number as usize].as_deref().filter(|_| enabled);
        let displayed = invalid.unwrap_or(&last_valid);
        let bounds = number.bounds(policy);
        let edit = enabled
            .then_some(move |input| Desktop::Settings(Message::SftpNumber(id, number, input)));
        let input = dialog.reveal_input(
            setting,
            enabled,
            text_input("", displayed)
                .font(dialog_design::ui_font(Weight::Normal))
                .on_input_maybe(edit),
        );
        let problem = invalid.map(|_| {
            input_error(format!(
                "Enter a whole number from {} to {}.",
                bounds.start(),
                bounds.end()
            ))
        });
        let input = dialog_design::number_input(input, &last_valid, bounds, 1, edit, 54.0);
        form_row(
            dialog,
            setting,
            column![labeled(setting, input).wrap(), problem].spacing(5),
        )
    }
}

impl Workspace {
    pub(super) fn sftp_settings_page<'a>(&self, dialog: &'a Dialog) -> Element<'a, Desktop> {
        let id = dialog.id;
        let preferences = &dialog.draft.preferences;
        let policy = &self.clipboard.policy;
        let conflict_policy = dialog.installed_sftp_conflict_policy.restrict(policy);
        let cap = conflict_policy.parallel_cap;
        let allowed = conflict_policy.transfer_allowed;
        let effective_conflict_default = conflict_policy
            .managed
            .unwrap_or(preferences.sftp_conflict_default);
        let conflict_default: Element<'a, Desktop> = if conflict_policy.editable() {
            pick_list(
                ConflictDefault::ALL,
                Some(effective_conflict_default),
                move |value| Desktop::Settings(Message::SftpConflictDefault(id, value)),
            )
            .keyboard_navigation(dialog.control_id(Setting::SftpConflictDefault, true))
            .text_size(13)
            .font(dialog_design::ui_font(Weight::Normal))
            .style(frame::select)
            .into()
        } else {
            label(effective_conflict_default.to_string()).into()
        };
        let conflict_lock_reason = if conflict_policy.managed.is_some() {
            Some("Managed by your organization.")
        } else if !conflict_policy.editable() {
            Some("Locked by file transfer policy.")
        } else {
            None
        };
        let archive = &preferences.sftp_archive;
        let directory = dialog.reveal_input(
            Setting::SftpArchive,
            true,
            text_input("Current remote directory", &archive.remote_directory)
                .size(13)
                .font(dialog_design::ui_font(Weight::Normal))
                .padding([7, 8])
                .on_input(move |path| Desktop::Settings(Message::SftpArchiveDirectory(id, path)))
                .width(250)
                .style(frame::input),
        );
        let form = column![
            heading("SFTP Manager Settings"),
            form_row(dialog, Setting::SftpIdle,
                dialog.toggle_with(Setting::SftpIdle, preferences.sftp_idle_minutes.is_some(), Some(move |enabled| Desktop::Settings(Message::SftpIdleEnabled(id, enabled))), true, Some(13))),
            dialog.sftp_numbers.view(dialog, Number::Idle, conflict_policy),
            help("Applies to detached windows and tabs. A project timeout takes precedence. Active transfers, reviews and remote editors keep the connection open."),
            frame::divider(),
            heading("Transfers"),
            dialog.sftp_numbers.view(dialog, Number::Parallel, conflict_policy),
            form_row(dialog, Setting::SftpConflictDefault, column![
                labeled(Setting::SftpConflictDefault, conflict_default).wrap(),
                conflict_lock_reason.map(help),
            ].spacing(5)),
            form_row(dialog, Setting::SftpResume,
                dialog.toggle_with(Setting::SftpResume, preferences.sftp_resume_partial_transfers, allowed.then_some(move |enabled| Desktop::Settings(Message::SftpResume(id, enabled))), true, Some(13))),
            form_row(dialog, Setting::SftpKeepPartial,
                dialog.toggle_with(Setting::SftpKeepPartial, preferences.sftp_keep_partial_on_cancel, (allowed && preferences.sftp_resume_partial_transfers).then_some(move |enabled| Desktop::Settings(Message::SftpKeepPartial(id, enabled))), true, Some(13))),
            (!allowed).then(|| help("File transfers are disabled by policy.")),
            (allowed && cap < crate::sftp_window::parallel::MAX_PARALLEL).then(|| help(format!("Organization limit · {cap} parallel {}", if cap == 1 { "transfer" } else { "transfers" }))),
            help("Attached SSH sessions use at most two transfer lanes. Transfers to the same destination stay ordered. Turning off resume releases retained partial transfers."),
            frame::divider(),
            heading("External Editor"),
            Program::Editor.view(dialog),
            help("Choose the native program used for remote files. Review its executable and arguments in Edit in External Editor before use. Leave blank to use the editor selected there."),
            frame::divider(),
            heading("ZIP Creation Settings"),
            form_row(dialog, Setting::SftpArchive, column![
                labeled(Setting::SftpArchive, directory).wrap(),
                (!archive.valid()).then(|| input_error("Enter an absolute remote directory with ordinary path components.")),
            ].spacing(5)),
            dialog.sftp_numbers.view(dialog, Number::Compression, conflict_policy),
            help("Leave the path empty to use the current remote directory. Compression 0 stores files as-is and 9 applies the strongest compression."),
            frame::divider(),
            heading("Rsync (Scheduler)"),
            Program::Rsync.view(dialog),
            help("Used for new Scheduler jobs. Existing jobs keep their reviewed executable. Review each job's executable, SSH route and transfer before use."),
        ].spacing(10).width(Length::Fill).max_width(520);
        column![
            form,
            frame::divider(),
            dialog
                .sftp_xml
                .view(allowed, cap)
                .map(move |action| Desktop::Settings(Message::SftpXml(id, action))),
        ]
        .spacing(10)
        .max_width(540)
        .into()
    }
}

fn form_row<'a>(
    dialog: &Dialog,
    setting: Setting,
    content: impl Into<Element<'a, Desktop>>,
) -> Element<'a, Desktop> {
    highlight_setting(dialog, setting, container(content).width(Length::Fill)).into()
}

fn labeled<'a>(setting: Setting, field: impl Into<Element<'a, Desktop>>) -> Row<'a, Desktop> {
    let title = match setting {
        Setting::SftpIdleMinutes => "Timeout (minutes):",
        Setting::SftpParallel => "Parallel transfers:",
        Setting::SftpConflictDefault => "When the target already exists:",
        Setting::SftpExternalEditor => "Editor executable:",
        Setting::SftpRsyncProgram => "Rsync binary path:",
        Setting::SftpArchive => "Default ZIP path:",
        Setting::SftpArchiveCompression => "Default compression (0–9):",
        _ => setting.label(),
    };
    row![label(title), field.into()]
        .align_y(Alignment::Center)
        .spacing(10)
}

fn label<'a>(title: impl iced::widget::text::IntoFragment<'a>) -> widget::Text<'a> {
    text(title)
        .size(13)
        .font(dialog_design::ui_font(Weight::Normal))
}

fn heading(title: &'static str) -> Element<'static, Desktop> {
    text(title)
        .size(14)
        .font(dialog_design::ui_font(Weight::Bold))
        .into()
}

fn help(value: impl Into<String>) -> Element<'static, Desktop> {
    container(label(value.into()).size(11).style(text::secondary))
        .max_width(400)
        .into()
}

fn input_error(value: impl Into<String>) -> Element<'static, Desktop> {
    label(value.into()).size(12).style(text::danger).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_transfer_export_reveals_success_and_write_failure_in_compact_settings()
    -> std::io::Result<()> {
        use iced::advanced::widget::{Operation, operation};
        use iced::futures::{StreamExt, executor::block_on};
        use iced::{Font, Rectangle, Renderer, Vector};
        use iced_runtime::{Action, UserInterface, task, user_interface::Cache};

        struct PagePosition {
            id: widget::Id,
            scroll: Option<(f32, f32)>,
        }

        impl Operation for PagePosition {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                operate(self);
            }

            fn scrollable(
                &mut self,
                id: Option<&widget::Id>,
                viewport: Rectangle,
                content: Rectangle,
                translation: Vector,
                _: &mut dyn operation::Scrollable,
            ) {
                if id == Some(&self.id) {
                    self.scroll = Some((translation.y, content.height - viewport.height));
                }
            }
        }

        let scratch = crate::snippets::tests::Profile::new();
        let path = scratch.0.join("global-settings.xml");
        let mut workspace = Workspace::default();
        workspace.window_settings.appearance.ui_font_scale_percent = Some(160);
        workspace.window_settings.appearance.ui_font_scale_auto = Some(false);
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Sftp));
        let dialog = workspace.settings.0.as_mut().unwrap();
        dialog.draft.preferences.sftp_parallel_transfers = 7;
        let id = dialog.id;

        for expected_success in [true, false] {
            let _ = workspace
                .update_settings(Message::SftpXml(id, java::Action::Open(java::Mode::Export)));
            let _ = workspace.update_settings(Message::SftpXml(
                id,
                java::Action::Path(path.to_str().unwrap().into()),
            ));
            let work = workspace.update_settings(Message::SftpXml(id, java::Action::Start));
            assert!(workspace.settings.0.as_ref().unwrap().saving());
            let mut messages = task::into_stream(work).unwrap();
            let Some(Action::Output(Desktop::Settings(finished))) = block_on(messages.next())
            else {
                panic!("expected a Java transfer export result");
            };
            assert!(matches!(
                &finished,
                Message::SftpXml(_, java::Action::Finished(_, result))
                    if result.is_ok() == expected_success
            ));
            let reveal = workspace.update_settings(finished);
            let dialog = workspace.settings.0.as_ref().unwrap();
            assert!(!dialog.saving());
            assert_eq!(dialog.draft.preferences.sftp_parallel_transfers, 7);
            let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
            let mut ui = UserInterface::build(
                workspace.settings_view(id).unwrap(),
                Size::new(620.0, 450.0),
                Cache::default(),
                &mut renderer,
            );
            crate::settings_search::test_input::apply(&mut ui, &renderer, reveal);
            let mut position = PagePosition {
                id: dialog.page_scroll.clone(),
                scroll: None,
            };
            ui.operate(&renderer, &mut position);
            let (offset, end) = position.scroll.unwrap();
            assert!(
                offset > 0.0 && (offset - end).abs() <= 1.0,
                "{offset} of {end}"
            );
            let xml = std::fs::read_to_string(&path)?;
            assert!(xml.contains("<sftpParallelTransfers>3</sftpParallelTransfers>"));
        }

        let _ = workspace.update_settings(Message::Cancel(id));
        assert!(workspace.settings.0.is_none());
        Ok(())
    }

    #[test]
    fn sftp_executable_settings_search_cancel_save_reopen_and_picker_tickets() -> std::io::Result<()>
    {
        let scratch = crate::snippets::tests::Profile::new();
        let path = scratch.0.join("window-settings.json");
        let editor = if cfg!(windows) {
            r"C:\Editors\native.exe"
        } else {
            "/Applications/Editor.app/Contents/MacOS/editor"
        };
        let rsync = if cfg!(windows) {
            r"C:\Tools\rsync.exe"
        } else {
            "/opt/local/bin/rsync"
        };
        let mut workspace = Workspace::default();
        workspace.window_settings.save(&path)?;
        let original = std::fs::read(&path)?;
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Font));
        let dialog = workspace.settings.0.as_mut().unwrap();
        let id = dialog.id;
        for (query, setting) in [
            ("external editor executable", Setting::SftpExternalEditor),
            ("rsync executable", Setting::SftpRsyncProgram),
        ] {
            dialog.search = query.into();
            assert_eq!(
                dialog
                    .search_results(true, &workspace.clipboard.policy)
                    .next(),
                Some(SearchTarget::Setting(setting))
            );
        }
        let _ = dialog.reveal_result(Setting::SftpExternalEditor);
        assert_eq!(dialog.section, Section::Sftp);
        let _ = workspace.update_settings(Message::SftpProgram(id, Program::Editor, editor.into()));
        let _ = workspace.update_settings(Message::Cancel(id));
        assert_eq!(std::fs::read(&path)?, original);
        assert!(workspace.window_settings.sftp_external_editor.is_empty());

        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Sftp));
        let id = workspace.settings.0.as_ref().unwrap().id;
        let ticket = std::sync::Arc::new(());
        workspace.settings.0.as_mut().unwrap().sftp_program_picker =
            Some((Program::Rsync, ticket.clone()));
        let _ = workspace.update_settings(Message::SftpProgramPicked(id, ticket.clone(), None));
        assert!(
            workspace
                .settings
                .0
                .as_ref()
                .unwrap()
                .draft
                .preferences
                .job_scheduler_rsync_program
                .is_empty()
        );
        // A result from a cancelled chooser must not replace a later manual edit.
        let _ = workspace.update_settings(Message::SftpProgram(id, Program::Rsync, rsync.into()));
        let _ = workspace.update_settings(Message::SftpProgramPicked(
            id,
            ticket,
            Some(std::path::PathBuf::from(editor)),
        ));
        let _ = workspace.update_settings(Message::SftpProgram(
            id,
            Program::Editor,
            "relative-editor".into(),
        ));
        let _ = workspace.save_settings_to(id, |_| panic!("relative executable must not save"));
        assert_eq!(
            workspace.settings.0.as_ref().unwrap().revealed,
            Some(Setting::SftpExternalEditor)
        );
        let _ = workspace.update_settings(Message::SftpProgram(id, Program::Editor, editor.into()));
        let _ = workspace.save_settings_to(id, |settings| settings.save(&path));
        workspace.window_settings = WindowSettings::read(&path)?;
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Sftp));
        let settings = &workspace.settings.0.as_ref().unwrap().draft.preferences;
        assert_eq!(settings.sftp_external_editor, editor);
        assert_eq!(settings.job_scheduler_rsync_program, rsync);
        assert!(!scratch.0.join("sftp-external-editor.json").exists());
        assert!(!scratch.0.join("job-rsync-reviews.json").exists());
        Ok(())
    }

    #[test]
    fn sftp_executable_settings_merge_preserves_concurrent_changes() {
        let initial = Draft {
            preferences: WindowSettings::default(),
            restore: None,
            backup: BackupPreferences::default(),
        };
        let mut edited = initial.clone();
        edited.preferences.sftp_external_editor = "chosen editor".into();
        let mut current = initial.preferences.clone();
        current.job_scheduler_rsync_program = "concurrent rsync choice".into();
        let merged = edited.merge_preferences(&initial, current, &ClipboardPolicy::default());
        assert_eq!(merged.sftp_external_editor, "chosen editor");
        assert_eq!(
            merged.job_scheduler_rsync_program,
            "concurrent rsync choice"
        );
    }

    #[test]
    fn sftp_archive_preferences_merge_independent_fields_and_validate_on_save() {
        let initial = Draft {
            preferences: WindowSettings::default(),
            restore: None,
            backup: BackupPreferences::default(),
        };
        let mut edited = initial.clone();
        edited.preferences.sftp_archive.level = 3;
        let mut current = initial.preferences.clone();
        current.sftp_archive.remote_directory = "/var/tmp/archives".into();
        let merged = edited.merge_preferences(&initial, current, &ClipboardPolicy::default());
        assert_eq!(merged.sftp_archive.level, 3);
        assert_eq!(merged.sftp_archive.remote_directory, "/var/tmp/archives");
        assert!(merged.sftp_archive.valid());
        assert_eq!(
            search_matches("archive compression").collect::<Vec<_>>(),
            [Setting::SftpArchiveCompression]
        );
    }

    #[test]
    fn sftp_settings_merge_changed_fields_only_and_obey_parallel_policy_caps() {
        let initial = Draft {
            preferences: WindowSettings::default(),
            restore: None,
            backup: BackupPreferences::default(),
        };
        let mut edited = initial.clone();
        edited.preferences.sftp_idle_minutes = Some(7);
        let mut current = initial.preferences.clone();
        current.sftp_parallel_transfers = 5;
        let policy = ClipboardPolicy::default();
        let merged = edited.merge_preferences(&initial, current.clone(), &policy);
        assert_eq!(merged.sftp_parallel_transfers, 5);
        assert_eq!(merged.sftp_idle_minutes, Some(7));
        edited.preferences.sftp_parallel_transfers = 8;
        let mut managed = policy;
        managed.sftp_max_parallel = Some(1);
        assert_eq!(
            edited
                .merge_preferences(&initial, current.clone(), &managed)
                .sftp_parallel_transfers,
            5
        );
        managed.sftp_max_parallel = Some(2);
        assert_eq!(
            edited
                .merge_preferences(&initial, current.clone(), &managed)
                .sftp_parallel_transfers,
            2
        );
        managed.file_transfer_allowed = false;
        assert_eq!(
            edited
                .merge_preferences(&initial, current, &managed)
                .sftp_parallel_transfers,
            5
        );
        assert_eq!(
            search_matches("sftp inactivity").collect::<Vec<_>>(),
            [Setting::SftpIdle]
        );
        assert_eq!(
            search_matches("parallel transfers").collect::<Vec<_>>(),
            [Setting::SftpParallel]
        );
    }

    #[test]
    fn sftp_conflict_default_preserves_current_preferences_under_policy() {
        let initial = Draft {
            preferences: WindowSettings::default(),
            restore: None,
            backup: BackupPreferences::default(),
        };
        let mut edited = initial.clone();
        edited.preferences.sftp_conflict_default = ConflictDefault::Overwrite;
        let mut current = initial.preferences.clone();
        current.sftp_conflict_default = ConflictDefault::Skip;
        let mut policy = ClipboardPolicy::default();
        assert_eq!(
            initial
                .merge_preferences(&initial, current.clone(), &policy)
                .sftp_conflict_default,
            ConflictDefault::Skip
        );
        assert_eq!(
            edited
                .merge_preferences(&initial, current.clone(), &policy)
                .sftp_conflict_default,
            ConflictDefault::Overwrite
        );

        policy.sftp_conflict_default = Some(ConflictDefault::Ask);
        assert_eq!(
            edited
                .merge_preferences(&initial, current.clone(), &policy)
                .sftp_conflict_default,
            ConflictDefault::Skip
        );
        policy.sftp_conflict_default = None;
        policy.file_transfer_allowed = false;
        assert_eq!(
            edited
                .merge_preferences(&initial, current, &policy)
                .sftp_conflict_default,
            ConflictDefault::Skip
        );
        assert_eq!(
            search_matches("sftp conflict").collect::<Vec<_>>(),
            [Setting::SftpConflictDefault]
        );
    }

    #[test]
    fn sftp_number_search_opens_the_exact_field_and_preserves_valid_drafts() {
        use crate::settings_search::test_input;
        use iced_runtime::{UserInterface, user_interface::Cache};

        let mut workspace = Workspace::default();
        workspace.window_settings.sftp_idle_minutes = Some(17);
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Font));
        let dialog = workspace.settings.0.as_mut().unwrap();
        let id = dialog.id;
        for (query, expected) in [
            ("sftp timeout minutes", Setting::SftpIdleMinutes),
            ("keep partial cancellation", Setting::SftpKeepPartial),
            ("default zip path", Setting::SftpArchive),
            ("archive compression", Setting::SftpArchiveCompression),
        ] {
            dialog.search = query.into();
            assert_eq!(
                dialog
                    .search_results(true, &workspace.clipboard.policy)
                    .next(),
                Some(SearchTarget::Setting(expected))
            );
        }
        let _ = dialog.reveal_result(Setting::SftpIdleMinutes);
        assert_eq!(dialog.section, Section::Sftp);
        assert_eq!(dialog.revealed, Some(Setting::SftpIdleMinutes));

        let _ = workspace.update_settings(Message::SftpNumber(id, Number::Idle, "37".into()));
        let _ = workspace.update_settings(Message::SftpIdleEnabled(id, false));
        let _ = workspace.update_settings(Message::SftpIdleEnabled(id, true));
        let _ = workspace.update_settings(Message::SftpNumber(id, Number::Compression, "8".into()));
        let _ =
            workspace.update_settings(Message::SftpNumber(id, Number::Compression, "10".into()));
        let _ = workspace.apply_settings_to(
            id,
            |_| panic!("invalid numbers must keep the Settings draft open"),
            &mut None,
            || panic!("highlighting was not edited"),
        );
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert_eq!(dialog.draft.preferences.sftp_idle_minutes, Some(37));
        assert_eq!(dialog.revealed, Some(Setting::SftpArchiveCompression));

        workspace.clipboard.policy.sftp_max_parallel = Some(2);
        let parallel = dialog.draft.preferences.sftp_parallel_transfers;
        let _ = workspace.update_settings(Message::SftpNumber(id, Number::Parallel, "3".into()));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert_eq!(dialog.draft.preferences.sftp_parallel_transfers, parallel);
        assert_eq!(
            dialog.sftp_numbers.invalid[Number::Parallel as usize].as_deref(),
            Some("3")
        );
        workspace.clipboard.policy.sftp_max_parallel = Some(1);
        let _ = workspace.update_settings(Message::SftpNumber(id, Number::Parallel, "1".into()));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert_eq!(dialog.draft.preferences.sftp_parallel_transfers, parallel);
        let _ = workspace.update_settings(Message::Search(id, "archive compression".into()));
        let focus = workspace.update_settings(Message::SearchChoose(id));
        let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, 16.0.into());
        let step = {
            let mut interface = UserInterface::build(
                workspace.settings_view(id).unwrap(),
                Size::new(620.0, 450.0),
                Cache::default(),
                &mut renderer,
            );
            test_input::apply(&mut interface, &renderer, focus);
            let [step] = test_input::press(
                &mut interface,
                &mut renderer,
                Key::Named(Named::ArrowUp),
                None,
            )
            .try_into()
            .expect("the focused spinner should step from the last valid value");
            step
        };
        assert!(matches!(
            &step,
            Desktop::Settings(Message::SftpNumber(target, Number::Compression, value))
                if *target == id && value == "9"
        ));
        let _ = workspace.update(step);
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert_eq!(dialog.draft.preferences.sftp_archive.level, 9);
        let policy = SftpConflictPolicy::from_policy(&workspace.clipboard.policy);
        assert_eq!(
            dialog
                .sftp_numbers
                .first_problem(&dialog.draft.preferences, policy),
            None
        );
    }

    #[test]
    fn sftp_settings_rejects_queued_edits_and_saves_after_policy_locks_the_default() {
        let mut workspace = Workspace::default();
        workspace.window_settings.sftp_conflict_default = ConflictDefault::Skip;
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Sftp));
        let id = workspace.settings.0.as_ref().unwrap().id;
        let _ = workspace.update_settings(Message::SftpConflictDefault(id, ConflictDefault::Ask));
        workspace.clipboard.policy.sftp_conflict_default = Some(ConflictDefault::Overwrite);
        let _ =
            workspace.update_settings(Message::SftpConflictDefault(id, ConflictDefault::Overwrite));
        assert_eq!(
            workspace
                .settings
                .0
                .as_ref()
                .unwrap()
                .draft
                .preferences
                .sftp_conflict_default,
            ConflictDefault::Ask
        );
        let _ = workspace.apply_settings_to(
            id,
            |_| panic!("managed conflict defaults must not be saved"),
            &mut None,
            || panic!("highlighting was not edited"),
        );
        assert_eq!(
            workspace.window_settings.sftp_conflict_default,
            ConflictDefault::Skip
        );
    }
}
