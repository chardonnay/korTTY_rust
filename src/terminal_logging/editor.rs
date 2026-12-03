use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::widget::{Id, button, checkbox, column, pick_list, row, rule, space, text, text_input};
use iced::{Alignment, Element, Font, Task, window};
use iced_runtime::accessibility::{NodeId, Role, control};

use crate::workspace::dialog_design::{self, accessibility, keyboard_table, number_input};

use super::{
    DirectoryMode, Edit, Form, Format, MAX_LOG_MIB, MAX_RETENTION_DAYS, filename, valid_folder,
};

const LABEL_WIDTH: f32 = 174.0;

#[derive(Clone, Copy, Default)]
pub(crate) struct ManagedFields {
    pub(crate) include_username: Option<bool>,
    pub(crate) directory_mode: Option<DirectoryMode>,
}

impl ManagedFields {
    pub(crate) fn allows(self, edit: &Edit) -> bool {
        match edit {
            Edit::Username(_) => self.include_username.is_none(),
            Edit::Directory(_) => self.directory_mode.is_none(),
            _ => true,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Action {
    Edit(Edit),
    Browse,
}

pub(super) struct Controls {
    focus: [Id; Field::Example as usize],
    picker: Option<Arc<()>>,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            focus: std::array::from_fn(|_| Id::unique()),
            picker: None,
        }
    }
}

#[derive(Clone, Copy)]
enum Field {
    Enabled,
    Folder,
    Browse,
    Format,
    Size,
    Retention,
    Username,
    Directory,
    Daily,
    Compress,
    AdoptFolder,
    AdoptSize,
    Dismiss,
    // Keep this last. It holds the example value and needs no keyboard focus.
    Example,
}

impl Field {
    fn id(self) -> u64 {
        240 + self as u64
    }

    fn label(self) -> &'static str {
        match self {
            Self::Enabled => "Enable terminal logging",
            Self::Folder => "Log directory",
            Self::Browse => "Browse for log directory",
            Self::Format => "Format",
            Self::Size => "Maximum file size in MiB",
            Self::Retention => "Retention in days",
            Self::Username => "Include SSH username",
            Self::Directory => "Directory in log entries",
            Self::Daily => "Rotate daily",
            Self::Compress => "Compress closed logs (gzip)",
            Self::AdoptFolder => "Use suggested directory",
            Self::AdoptSize => "Use Java file size",
            Self::Dismiss => "Dismiss imported suggestion",
            Self::Example => "Example filename",
        }
    }
}

impl Controls {
    fn id(&self, field: Field) -> Id {
        self.focus[field as usize].clone()
    }
}

impl Form {
    pub(crate) fn start_folder_picker(
        &mut self,
        eligible: bool,
        profile_root: &Path,
    ) -> Option<(Arc<()>, PathBuf)> {
        if !eligible || !self.config.enabled || self.editor.picker.is_some() {
            return None;
        }
        let ticket = Arc::new(());
        self.editor.picker = Some(ticket.clone());
        Some((ticket, self.config.directory(profile_root)))
    }

    pub(crate) fn finish_folder_picker(
        &mut self,
        ticket: &Arc<()>,
        eligible: bool,
        path: Option<&Path>,
    ) -> Option<Edit> {
        if !Arc::ptr_eq(self.editor.picker.as_ref()?, ticket) {
            return None;
        }
        self.editor.picker = None;
        let path = path.filter(|path| eligible && self.config.enabled && valid_folder(path))?;
        let path = path.to_str()?;
        (path != self.config.folder && path.len() <= 4096 && !path.chars().any(char::is_control))
            .then(|| Edit::Folder(path.to_owned()))
    }

    pub(crate) fn cancel_folder_picker(&mut self) {
        self.editor.picker = None;
    }

    pub(crate) fn folder_picker_return_focus(
        &self,
        ticket: &Arc<()>,
        eligible: bool,
    ) -> Option<Id> {
        (eligible
            && self.config.enabled
            && self
                .editor
                .picker
                .as_ref()
                .is_some_and(|pending| Arc::ptr_eq(pending, ticket)))
        .then(|| self.editor.id(Field::Browse))
    }

    pub(crate) fn accepts_editor_edit(&self, eligible: bool, edit: &Edit) -> bool {
        eligible
            && (self.config.enabled
                || matches!(
                    edit,
                    Edit::Enabled(_)
                        | Edit::UseJavaFolder
                        | Edit::UseJavaMaxSize
                        | Edit::DismissJavaReview
                ))
    }

    pub(crate) fn editor_view(
        &self,
        eligible: bool,
        managed: ManagedFields,
        connection_name: &str,
    ) -> Element<'_, Action> {
        let enabled = eligible && self.config.enabled;
        let include_username = managed
            .include_username
            .unwrap_or(self.config.include_username);
        let directory = managed.directory_mode.unwrap_or(self.config.directory_mode);
        column![
            self.check(Field::Enabled, enabled, eligible.then_some(Edit::Enabled), false),
            self.java_review_view(eligible),
            rule::horizontal(1),
            field(Field::Folder.label(), self.folder_control(enabled)),
            field(Field::Format.label(), self.format_control(enabled)),
            field(
                Field::Example.label(),
                self.example_view(connection_name),
            ),
            field("Maximum file size", self.quantity(
                Field::Size,
                &self.size,
                1..=i64::from(MAX_LOG_MIB),
                enabled.then_some(Edit::Size),
                "MiB",
            )),
            field("Retention", self.quantity(
                Field::Retention,
                &self.retention,
                0..=i64::from(MAX_RETENTION_DAYS),
                enabled.then_some(Edit::Retention),
                "days (0 = keep everything)",
            )),
            indented(managed_row(Field::Username,
                self.check(
                    Field::Username,
                    include_username,
                    (enabled && managed.include_username.is_none()).then_some(Edit::Username),
                    managed.include_username.is_some(),
                ),
                managed.include_username.is_some(),
            )),
            field(Field::Directory.label(), managed_row(Field::Directory,
                picker(
                    Field::Directory,
                    directory,
                    [DirectoryMode::None, DirectoryMode::Full, DirectoryMode::Relative],
                    Edit::Directory,
                    enabled && managed.directory_mode.is_none(),
                    self.editor.id(Field::Directory),
                    260.0,
                ),
                managed.directory_mode.is_some(),
            )),
            indented(self.check(Field::Daily, self.config.rotate_daily, enabled.then_some(Edit::Daily), false)),
            indented(self.check(Field::Compress, self.config.compress, enabled.then_some(Edit::Compress), false)),
            (!eligible).then(unavailable_text),
            text("Automatic retention applies in the private default folder. Known SSH credentials and managed patterns are masked.")
                .size(13).style(text::secondary),
        ]
        .spacing(10)
        .into()
    }

    pub(crate) fn compact_editor_view(
        &self,
        eligible: bool,
        label_width: f32,
    ) -> Element<'_, Action> {
        let enabled = eligible && self.config.enabled;
        column![
            self.check(Field::Enabled, enabled, eligible.then_some(Edit::Enabled), false),
            labeled("Log directory", self.folder_control(enabled), label_width),
            labeled("Format", self.format_control(enabled), label_width),
            row![space::horizontal().width(label_width), self.check(
                Field::Compress, self.config.compress, enabled.then_some(Edit::Compress), false,
            )].spacing(8).align_y(Alignment::Center),
            (enabled.then(|| self.config().err()).flatten())
                .map(|error| text(error.to_string()).size(13)),
            (!eligible).then(unavailable_text),
            text("Known SSH credentials and managed patterns are masked. Treat other terminal output as sensitive.")
                .size(13).style(text::secondary),
        ]
        .spacing(8)
        .into()
    }

    fn folder_control(&self, enabled: bool) -> Element<'_, Action> {
        let browse = (enabled && self.editor.picker.is_none()).then_some(Action::Browse);
        let folder = self.editor.id(Field::Folder);
        let edit = enabled.then_some(|path| Action::Edit(Edit::Folder(path)));
        row![
            accessibility::text_value(
                text_input(
                    "Default folder in the application profile",
                    &self.config.folder
                )
                .id(folder.clone())
                .width(300)
                .on_input_maybe(edit)
                .style(dialog_design::form_input)
                .into(),
                Field::Folder.id(),
                Field::Folder.label(),
                folder,
                &self.config.folder,
                edit
            ),
            self.button(
                Field::Browse,
                button("Browse…")
                    .style(dialog_design::secondary_button)
                    .on_press_maybe(browse.clone())
                    .into(),
                browse,
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
    }

    fn format_control(&self, enabled: bool) -> Element<'_, Action> {
        picker(
            Field::Format,
            self.config.format,
            [Format::Text, Format::Xml, Format::Json],
            Edit::Format,
            enabled,
            self.editor.id(Field::Format),
            200.0,
        )
    }

    fn button<'a>(
        &self,
        field: Field,
        content: Element<'a, Action>,
        action: Option<Action>,
    ) -> Element<'a, Action> {
        let focus = self.editor.id(field);
        accessibility::press(
            keyboard_table::action_with_id(content, action.clone(), true, Some(focus.clone())),
            field.id(),
            accessibility::named(Role::Button, field.label()),
            Some(focus),
            action,
        )
    }

    fn review_action(&self, field: Field, edit: Option<Edit>) -> Element<'static, Action> {
        let action = edit.map(Action::Edit);
        self.button(
            field,
            dialog_design::secondary_action(field.label())
                .on_press_maybe(action.clone())
                .into(),
            action,
        )
    }

    fn check<'a>(
        &self,
        field: Field,
        value: bool,
        edit: Option<fn(bool) -> Edit>,
        managed: bool,
    ) -> Element<'a, Action> {
        let focus = self.editor.id(field);
        let control = checkbox(value)
            .label(field.label())
            .text_size(13)
            .on_toggle_maybe(edit);
        let action = edit.map(|edit| Action::Edit(edit(!value)));
        let mut node = accessibility::checked(Role::CheckBox, field.label(), value);
        if managed {
            node.set_description("Managed by policy");
        }
        accessibility::press(
            keyboard_table::action_with_id(
                Element::from(control).map(Action::Edit),
                action.clone(),
                false,
                Some(focus.clone()),
            ),
            field.id(),
            node,
            Some(focus),
            action,
        )
    }

    fn quantity<'a>(
        &self,
        field: Field,
        value: &'a str,
        bounds: std::ops::RangeInclusive<i64>,
        edit: Option<fn(String) -> Edit>,
        unit: &'static str,
    ) -> Element<'a, Action> {
        let focus = self.editor.id(field);
        row![
            accessibility::spin(
                number_input(
                    text_input("", value).id(focus.clone()).on_input_maybe(edit),
                    value,
                    bounds.clone(),
                    1,
                    edit,
                    74.0
                ),
                field.id(),
                field.label(),
                focus,
                value,
                bounds,
                edit,
            )
            .map(Action::Edit),
            text(unit).size(13),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
    }

    fn example_view(&self, connection_name: &str) -> Element<'static, Action> {
        let example = self.filename_preview(connection_name, jiff::Zoned::now().datetime());
        let node = accessibility::named(
            Role::Label,
            &format!("{} · {example}", Field::Example.label()),
        );
        control(
            text(example)
                .font(Font::MONOSPACE)
                .size(13)
                .style(text::secondary)
                .into(),
            NodeId(Field::Example.id()),
            node,
            None,
            |_| None,
        )
    }

    fn java_review_view(&self, eligible: bool) -> Option<Element<'_, Action>> {
        let review = self.config.java_review()?;
        let mut details = column![control(
            text("Imported Java logging settings").size(14).into(),
            NodeId(255),
            accessibility::named(Role::Heading, "Imported Java logging settings"),
            None,
            |_| None
        )]
        .spacing(6);
        if review.enable_requested {
            details = details.push(accessible_text(256, "The Java profile requested logging. Enable it above to start recording on future connections.", false));
        }
        if !review.source_path.is_empty() {
            details = details.push(accessible_text(
                257,
                format!("Java log path · {}", review.source_path),
                true,
            ));
            if let Some(folder) = review.folder() {
                details = details.push(accessible_text(
                    258,
                    format!("Suggested log directory · {folder}"),
                    true,
                ));
            } else {
                details = details.push(accessible_text(
                    258,
                    "Choose a local directory to replace the Java path.",
                    false,
                ));
            }
        }
        if let Some(size) = review.source_max_mib {
            details = details.push(accessible_text(
                259,
                format!(
                    "Java maximum file size · {size} MiB. This profile uses {} MiB.",
                    self.config.max_mib
                ),
                false,
            ));
        }
        if let Some(days) = review.source_retention_days {
            details = details.push(accessible_text(
                260,
                format!(
                    "Java retention · {days} days. This profile uses {} days.",
                    self.config.retention_days
                ),
                false,
            ));
        }
        let adopt = (eligible && review.folder().is_some()).then_some(Edit::UseJavaFolder);
        let adopt_size =
            (eligible && review.usable_max_size().is_some()).then_some(Edit::UseJavaMaxSize);
        let dismiss = eligible.then_some(Edit::DismissJavaReview);
        Some(
            details
                .push(
                    row![
                        (review.folder().is_some())
                            .then(|| self.review_action(Field::AdoptFolder, adopt)),
                        (review.usable_max_size().is_some())
                            .then(|| self.review_action(Field::AdoptSize, adopt_size)),
                        self.review_action(Field::Dismiss, dismiss),
                    ]
                    .spacing(8),
                )
                .into(),
        )
    }

    fn filename_preview(&self, connection_name: &str, stamp: jiff::civil::DateTime) -> String {
        let name = filename(
            &super::slug(connection_name),
            stamp,
            1,
            1,
            self.config.format,
        );
        if self.config.compress {
            super::compressed_filename(&name)
        } else {
            name
        }
    }
}

fn unavailable_text() -> Element<'static, Action> {
    accessible_text(
        254,
        "Terminal logging is unavailable for this session.",
        false,
    )
}

fn accessible_text(id: u64, label: impl Into<String>, wrap: bool) -> Element<'static, Action> {
    let label = label.into();
    let node = accessibility::named(Role::Label, &label);
    let mut content = text(label).size(13);
    if wrap {
        content = content.wrapping(text::Wrapping::Glyph);
    }
    control(content.into(), NodeId(id), node, None, |_| None)
}

fn field<'a>(label: &'static str, control: impl Into<Element<'a, Action>>) -> Element<'a, Action> {
    labeled(label, control.into(), LABEL_WIDTH)
}

fn labeled<'a>(
    label: &'static str,
    control: Element<'a, Action>,
    width: f32,
) -> Element<'a, Action> {
    row![text(label).size(14).width(width), control]
        .align_y(Alignment::Center)
        .spacing(8)
        .into()
}

fn indented(control: Element<'_, Action>) -> Element<'_, Action> {
    row![space::horizontal().width(LABEL_WIDTH), control]
        .align_y(Alignment::Center)
        .spacing(8)
        .into()
}

fn managed_row(field: Field, editor: Element<'_, Action>, managed: bool) -> Element<'_, Action> {
    row![
        editor,
        managed.then(|| control(
            text("Managed by policy")
                .size(13)
                .style(text::secondary)
                .into(),
            NodeId(261 + u64::from(matches!(field, Field::Directory))),
            accessibility::named(
                Role::Label,
                &format!("{} is managed by policy", field.label())
            ),
            None,
            |_| None,
        )),
    ]
    .align_y(Alignment::Center)
    .spacing(8)
    .wrap()
    .into()
}

fn picker<'a, T: Copy + Eq + std::fmt::Display + 'a>(
    field: Field,
    value: T,
    options: [T; 3],
    edit: fn(T) -> Edit,
    enabled: bool,
    id: Id,
    width: f32,
) -> Element<'a, Action> {
    let node = (32 + u64::from(matches!(field, Field::Directory))) << 32;
    if enabled {
        pick_list(options, Some(value), move |value| Action::Edit(edit(value)))
            .width(width)
            .keyboard_navigation(id)
            .accessibility(
                NodeId(node),
                field.label(),
                NodeId(node + 1),
                NodeId(node + 2),
            )
            .into()
    } else {
        let value = value.to_string();
        let mut semantics = accessibility::named(Role::ComboBox, field.label());
        semantics.set_value(value.clone());
        semantics.set_disabled();
        control(
            button(text(value))
                .width(width)
                .style(dialog_design::secondary_button)
                .into(),
            NodeId(node),
            semantics,
            None,
            |_| None,
        )
    }
}

pub(crate) fn pick_folder(owner: window::Id, directory: PathBuf) -> Task<Option<PathBuf>> {
    pick_folder_with_title(owner, Some(directory), "Choose terminal log directory")
}

pub(crate) fn pick_folder_with_title(
    owner: window::Id,
    directory: Option<PathBuf>,
    title: &'static str,
) -> Task<Option<PathBuf>> {
    window::run(owner, move |owner| {
        let dialog = rfd::AsyncFileDialog::new()
            .set_parent(owner)
            .set_title(title);
        match directory {
            Some(directory) => dialog.set_directory(directory),
            None => dialog,
        }
        .pick_folder()
    })
    .then(Task::future)
    .map(|folder| folder.map(|folder| folder.path().to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previews_each_writer_extension_and_archive_suffix() {
        let mut form = Form::new(Default::default());
        let stamp = "2026-01-15T09:30:00".parse().unwrap();
        let connection = " Edge / west__2 ";
        for (format, extension) in [
            (Format::Text, "log"),
            (Format::Xml, "xml"),
            (Format::Json, "json"),
        ] {
            form.update(Edit::Format(format));
            let example = format!("2026-01-15-09-30-00-Edge_west_2_1.{extension}");
            form.update(Edit::Compress(false));
            assert_eq!(form.filename_preview(connection, stamp), example);
            form.update(Edit::Compress(true));
            assert_eq!(
                form.filename_preview(connection, stamp),
                format!("{example}.gz")
            );
        }
    }

    #[test]
    fn chooser_only_updates_the_enabled_draft_with_the_matching_ticket() {
        let root = std::env::temp_dir();
        let folder = root.join("korTTY logs");
        let mut form = Form::new(Default::default());
        assert!(form.start_folder_picker(true, &root).is_none());
        form.update(Edit::Enabled(true));
        assert!(form.start_folder_picker(false, &root).is_none());
        let (cancelled, directory) = form.start_folder_picker(true, &root).unwrap();
        assert_eq!(directory, root.join("terminal-logs"));
        assert!(form.start_folder_picker(true, &root).is_none());
        assert!(form.folder_picker_return_focus(&cancelled, true).is_some());
        assert!(form.folder_picker_return_focus(&cancelled, false).is_none());
        assert!(form.finish_folder_picker(&cancelled, true, None).is_none());
        let (current, _) = form.start_folder_picker(true, &root).unwrap();
        assert!(form.folder_picker_return_focus(&cancelled, true).is_none());
        assert!(
            form.finish_folder_picker(&cancelled, true, Some(&folder))
                .is_none()
        );
        assert!(form.config.custom_folder().is_none());
        let edit = form
            .finish_folder_picker(&current, true, Some(&folder))
            .unwrap();
        assert!(form.config.custom_folder().is_none());
        form.update(edit);
        assert_eq!(
            form.config().unwrap().custom_folder(),
            Some(folder.as_path())
        );
    }

    #[test]
    fn policy_values_lock_only_the_managed_fields() {
        let rule =
            "[logging]\nterminal-include-username = false\nterminal-directory-mode = 'relative'"
                .parse::<toml_edit::DocumentMut>()
                .unwrap();
        let mut policy = super::super::Policy::default();
        policy.read_rule(rule.as_table()).unwrap();
        let managed = policy.managed_terminal_fields();
        assert_eq!(managed.include_username, Some(false));
        assert_eq!(managed.directory_mode, Some(DirectoryMode::Relative));
        assert!(!managed.allows(&Edit::Username(true)));
        assert!(!managed.allows(&Edit::Directory(DirectoryMode::Full)));
        assert!(managed.allows(&Edit::Format(Format::Xml)));
    }

    #[test]
    fn native_logging_tree_exposes_availability_policy_limits_and_imported_values() {
        use iced_runtime::accessibility::{Action as NativeAction, Snapshot, Toggled};
        use iced_runtime::{UserInterface, user_interface::Cache};

        let suggested = std::env::temp_dir().join("logging-fixture.log");
        let mut form = Form::new(super::super::Config {
            java_review: Some(super::super::JavaReview {
                enable_requested: true,
                source_path: suggested.to_string_lossy().into_owned(),
                source_max_mib: Some(75),
                source_retention_days: None,
            }),
            ..Default::default()
        });
        let managed = ManagedFields {
            include_username: Some(true),
            directory_mode: Some(DirectoryMode::Relative),
        };
        let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, 16.0.into());
        let mut snapshot = |form: &Form, eligible| {
            let mut ui = UserInterface::build(
                form.editor_view(eligible, managed, "Fixture"),
                iced::Size::new(640.0, 430.0),
                Cache::default(),
                &mut renderer,
            );
            let mut probe = Snapshot::default();
            ui.operate(&renderer, &mut probe);
            probe.finish("Logging", 1.0)
        };
        let find = |tree: &iced_runtime::accessibility::TreeUpdate, field: Field| {
            tree.nodes
                .iter()
                .find(|(_, node)| node.label() == Some(field.label()))
                .unwrap()
                .1
                .clone()
        };
        let disabled = snapshot(&form, true);
        assert!(find(&disabled, Field::Enabled).supports_action(NativeAction::Click));
        assert!(find(&disabled, Field::Format).is_disabled());
        assert!(find(&disabled, Field::AdoptSize).supports_action(NativeAction::Click));
        assert!(disabled.nodes.iter().any(|(_, node)| {
            node.label()
                .is_some_and(|value| value.starts_with("Java maximum file size · 75 MiB"))
        }));

        form.update(Edit::Enabled(true));
        form.update(Edit::Format(Format::Json));
        let enabled = snapshot(&form, true);
        assert!(find(&enabled, Field::Browse).supports_action(NativeAction::Click));
        assert!(enabled.nodes.iter().any(|(id, node)| {
            *id == NodeId(Field::Example.id())
                && node
                    .label()
                    .is_some_and(|label| label.ends_with(".json.gz"))
        }));
        let size = find(&enabled, Field::Size);
        assert_eq!(size.max_numeric_value(), Some(1000.0));
        assert_eq!(size.min_numeric_value(), Some(1.0));
        let username = find(&enabled, Field::Username);
        assert!(username.is_disabled());
        assert_eq!(username.toggled(), Some(Toggled::True));
        let directory = find(&enabled, Field::Directory);
        assert!(directory.is_disabled());
        assert_eq!(
            directory.value(),
            Some("Relative to first reported directory")
        );

        let incognito = snapshot(&form, false);
        assert!(find(&incognito, Field::Enabled).is_disabled());
        assert!(find(&incognito, Field::Browse).is_disabled());
        assert!(find(&incognito, Field::Dismiss).is_disabled());
    }
}
