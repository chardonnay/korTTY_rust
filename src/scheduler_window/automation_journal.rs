//! Editor for a job's separate, opt-in session journal capture and retention.

use std::fmt;

use iced::widget::{Id, button, checkbox, column, pick_list, radio, row, text, text_input};
use iced::{Element, Length};

use super::{Message, calendar};
use crate::ai_manager::JavaProfileSource;
use crate::session_journal::automation::{
    Closing, Keep, MAX_DAYS, MAX_RUNS, MAX_STORAGE_MIB, Options, Retention,
};
use crate::session_journal::summary_queue::ProfileChoice;
use crate::workspace::dialog_design::{self, keyboard_table};

mod estimate;
pub(super) use estimate::Subject;
pub(crate) use estimate::{Estimate, ModelEstimate, Request};

#[derive(Clone, Debug)]
pub enum Event {
    Enabled(bool),
    Input(bool),
    Keep(Keep),
    Closing(Closing),
    SummaryProfile(Box<SummaryProvider>),
    UseImportedProfile(Box<SummaryProvider>),
    Retention(RetentionMode),
    Days(String),
    Date(String),
    Runs(String),
    Storage(String),
    Deduplicate(bool),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SummaryProvider(
    pub(crate) Option<ProfileChoice>,
    pub(crate) String,
    pub(crate) Option<JavaProfileSource>,
);

impl fmt::Display for SummaryProvider {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.1)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RetentionMode {
    Days,
    Date,
    Forever,
}

impl fmt::Display for RetentionMode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Days => "Days after completion",
            Self::Date => "Fixed date",
            Self::Forever => "No expiry",
        })
    }
}

impl fmt::Display for Keep {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Always => "Keep all outcomes",
            Self::Failures => "Keep failed, blocked and cancelled runs",
        })
    }
}

impl fmt::Display for Closing {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Off => "Keep the original capture",
            Self::Always => "Summarize kept journals",
            Self::Failures => "Summarize kept failures",
        })
    }
}

pub(crate) struct Draft {
    options: Options,
    retention: RetentionMode,
    days: String,
    date: String,
    runs: String,
    storage: String,
    focus_scope: Id,
    pub(super) estimate: estimate::Panel,
}

#[derive(Debug)]
enum Control {
    Enabled,
    Input,
    Keep,
    Closing,
    ImportedProfile,
    SummaryProfile,
    Retention,
    RetentionDate,
    RetentionForever,
    Days,
    Date,
    Runs,
    Storage,
    Deduplicate,
}

impl Draft {
    pub(super) fn enabled(&self) -> bool {
        self.options.enabled
    }

    fn focus(&self, control: Control) -> Id {
        Id::from(format!(
            "{:?}/automation-journal/{control:?}",
            self.focus_scope
        ))
    }

    pub(crate) fn summary_profile(&self) -> Option<&ProfileChoice> {
        self.options.summary_profile.as_ref()
    }

    pub(crate) fn unresolved_summary_profile(&self) -> bool {
        self.options.unresolved_summary_profile.is_some()
    }

    fn matches_imported_profile(&self, choice: &SummaryProvider) -> bool {
        self.unresolved_summary_profile()
            && choice.0.is_some()
            && choice
                .2
                .as_ref()
                .is_some_and(|source| self.options.java_profile_source.as_ref() == Some(source))
    }

    fn imported_profile<'a>(&self, profiles: &'a [SummaryProvider]) -> Option<&'a SummaryProvider> {
        let mut matches = profiles
            .iter()
            .filter(|choice| self.matches_imported_profile(choice));
        let choice = matches.next()?;
        matches.next().is_none().then_some(choice)
    }

    pub(crate) fn estimate_mode(&self) -> Option<(Closing, Keep)> {
        (self.options.enabled && self.options.closing != Closing::Off)
            .then_some((self.options.closing, self.options.keep))
    }

    pub(crate) fn from_options(options: Option<&Options>) -> Self {
        let options = options.cloned().unwrap_or_default();
        let mut days = "14".to_owned();
        let mut date = String::new();
        let retention = match &options.retention {
            Retention::Days { days: count } => {
                days = count.to_string();
                RetentionMode::Days
            }
            Retention::Date { date: value } => {
                date.clone_from(value);
                RetentionMode::Date
            }
            Retention::Forever => RetentionMode::Forever,
        };
        let runs = options.max_runs.to_string();
        let storage = options.max_storage_mib.to_string();
        Self {
            options,
            retention,
            days,
            date,
            runs,
            storage,
            focus_scope: Id::unique(),
            estimate: estimate::Panel::default(),
        }
    }

    pub(crate) fn edit(&mut self, event: Event) {
        match event {
            Event::Enabled(value) => self.options.enabled = value,
            Event::Input(value) => self.options.capture_input = value,
            Event::Keep(value) => self.options.keep = value,
            Event::Closing(value) => self.options.closing = value,
            Event::SummaryProfile(choice) => self.select_summary_profile(choice.0),
            Event::UseImportedProfile(choice) if self.matches_imported_profile(&choice) => {
                self.select_summary_profile(choice.0);
            }
            Event::Retention(value) => self.retention = value,
            Event::Days(value) if value.len() <= 4 => self.days = value,
            Event::Date(value) if value.len() <= 10 => self.date = value,
            Event::Runs(value) if value.len() <= 4 => self.runs = value,
            Event::Storage(value) if value.len() <= 7 => self.storage = value,
            Event::Deduplicate(value) => self.options.deduplicate = value,
            _ => {}
        }
    }

    fn select_summary_profile(&mut self, profile: Option<ProfileChoice>) {
        self.options.summary_profile = profile;
        self.options.unresolved_summary_profile = None;
        self.options.java_profile_source = None;
    }

    pub(crate) fn build(&self) -> Result<Option<Options>, String> {
        if self.options.enabled {
            return self.build_options().map(Some);
        }
        // Disabled capture has no editable fields to correct. Keep any valid
        // edits and use the loaded value for an unfinished or invalid field.
        let mut options = self.options.clone();
        if let Ok(retention) = self.build_retention()
            && retention.valid()
        {
            options.retention = retention;
        }
        if let Ok(runs) = self.runs.trim().parse()
            && runs <= MAX_RUNS
        {
            options.max_runs = runs;
        }
        if let Ok(storage) = self.storage.trim().parse()
            && storage <= MAX_STORAGE_MIB
        {
            options.max_storage_mib = storage;
        }
        options.validate().map_err(|error| error.to_string())?;
        Ok((options != Options::default()).then_some(options))
    }

    pub(crate) fn build_options(&self) -> Result<Options, String> {
        let mut options = self.options.clone();
        options.retention = self.build_retention()?;
        options.max_runs = self
            .runs
            .trim()
            .parse()
            .map_err(|_| "Enter a maximum number of runs or zero for no limit")?;
        options.max_storage_mib = self
            .storage
            .trim()
            .parse()
            .map_err(|_| "Enter a storage limit in MiB or zero for no limit")?;
        options.validate().map_err(|error| error.to_string())?;
        Ok(options)
    }

    fn build_retention(&self) -> Result<Retention, String> {
        Ok(match self.retention {
            RetentionMode::Days => Retention::Days {
                days: self
                    .days
                    .trim()
                    .parse()
                    .map_err(|_| "Enter the number of days to keep automation journals")?,
            },
            RetentionMode::Date => Retention::Date {
                date: self.date.trim().into(),
            },
            RetentionMode::Forever => Retention::Forever,
        })
    }

    pub(super) fn expiry_date(&self) -> &str {
        &self.date
    }

    pub(super) fn uses_fixed_expiry(&self) -> bool {
        self.enabled() && self.retention == RetentionMode::Date
    }

    pub(super) fn job_view(
        &self,
        file_action: bool,
        virtual_terminal: bool,
        allowed: bool,
        profiles: Vec<SummaryProvider>,
        calendar: Option<calendar::Popup>,
    ) -> Element<'_, Message> {
        if self.enabled() && allowed {
            return self.view_with_input(
                capture_input_label(file_action),
                virtual_terminal,
                profiles,
                Some(self.job_retention(calendar)),
                Message::AutomationJournal,
            );
        }

        let retention = match self.retention {
            RetentionMode::Days => format!("{} days after completion", self.days),
            RetentionMode::Date => self.date.clone(),
            RetentionMode::Forever => self.retention.to_string(),
        };
        let retain = [
            ("Closing summary", self.options.closing.to_string()),
            ("Outcomes to keep", self.options.keep.to_string()),
            ("Retention period", retention),
            ("Maximum runs", self.runs.clone()),
            ("Storage MiB", self.storage.clone()),
        ];
        let fields = retain
            .into_iter()
            .fold(column![].spacing(6), |fields, (label, value)| {
                fields.push(
                    row![
                        text(label).size(13).width(160),
                        text_input("", &value)
                            .size(13)
                            .style(crate::workspace::dialog_design::form_input),
                    ]
                    .spacing(8)
                    .align_y(iced::Alignment::Center),
                )
            });
        Element::from(
            column![
                if allowed {
                    self.toggle(
                        Control::Enabled,
                        "Record a session journal per target",
                        false,
                        Event::Enabled,
                    )
                } else {
                    checkbox(self.enabled())
                        .label("Record a session journal per target")
                        .into()
                },
                fields,
                checkbox(self.options.deduplicate)
                    .label("Keep a single copy of identical target activity"),
                checkbox(self.options.capture_input).label(capture_input_label(file_action)),
                (!allowed).then(
                    || text("Application policy disables automation journal capture.").size(13)
                ),
            ]
            .spacing(8),
        )
        .map(Message::AutomationJournal)
    }

    pub(crate) fn swarm_view(&self, profiles: Vec<SummaryProvider>) -> Element<'_, Event> {
        self.view_with_input(
            "Include reviewed commands sent to each target",
            false,
            profiles,
            None,
            std::convert::identity,
        )
    }

    fn view_with_input<'a, M: Clone + 'a>(
        &'a self,
        capture_input_label: &'static str,
        virtual_terminal: bool,
        profiles: Vec<SummaryProvider>,
        job_retention: Option<Element<'a, M>>,
        map: fn(Event) -> M,
    ) -> Element<'a, M> {
        let job_form = job_retention.is_some();
        let mut controls = column![
            self.toggle(
                Control::Enabled,
                "Record a session journal per target",
                self.options.enabled,
                Event::Enabled,
            )
            .map(map)
        ]
        .spacing(6);
        if !self.options.enabled {
            return controls.into();
        }
        let capture_input = || {
            self.toggle(
                Control::Input,
                capture_input_label,
                self.options.capture_input,
                Event::Input,
            )
            .map(map)
        };
        if !job_form {
            controls = controls.push(capture_input());
        }
        if virtual_terminal {
            controls = controls
                .push(text("The journal includes redacted virtual terminal screenshots.").size(12));
        }
        let outcomes = || {
            journal_field(
                "Outcomes to keep",
                pick_list(
                    [Keep::Always, Keep::Failures],
                    Some(self.options.keep),
                    move |keep| map(Event::Keep(keep)),
                )
                .width(Length::Fill)
                .keyboard_navigation(self.focus(Control::Keep))
                .style(dialog_design::form_select),
                job_form,
            )
        };
        if !job_form {
            controls = controls.push(outcomes());
        }
        controls = controls.push(journal_field(
            "Closing summary",
            pick_list(
                [Closing::Off, Closing::Always, Closing::Failures],
                Some(self.options.closing),
                move |closing| map(Event::Closing(closing)),
            )
            .width(Length::Fill)
            .keyboard_navigation(self.focus(Control::Closing))
            .style(dialog_design::form_select),
            job_form,
        ));
        if self.options.closing != Closing::Off {
            let unresolved = self.unresolved_summary_profile();
            let selected = if unresolved {
                None
            } else {
                profiles
                    .iter()
                    .find(|choice| choice.0.as_ref() == self.summary_profile())
                    .cloned()
                    .or_else(|| {
                        let profile = self.summary_profile()?;
                        Some(SummaryProvider(
                            Some(profile.clone()),
                            format!("Unavailable · {} · {}", profile.model, profile.destination),
                            None,
                        ))
                    })
            };
            if let Some(choice) = self.imported_profile(&profiles) {
                let action = map(Event::UseImportedProfile(Box::new(choice.clone())));
                controls = controls
                    .push(text(format!("Imported profile · {choice}")).size(12))
                    .push(keyboard_table::action_with_id(
                        button("Use imported profile")
                            .on_press(action.clone())
                            .into(),
                        Some(action),
                        true,
                        Some(self.focus(Control::ImportedProfile)),
                    ));
            } else if unresolved {
                controls = controls.push(
                    text("Review the imported profile in AI Manager when available, or select an available profile here.")
                        .size(12),
                );
            }
            controls = controls
                .push(journal_field(
                    "Closing summary profile",
                    pick_list(profiles, selected, move |choice| {
                        map(Event::SummaryProfile(Box::new(choice)))
                    })
                    .width(Length::Fill)
                    .keyboard_navigation(self.focus(Control::SummaryProfile))
                    .placeholder("Select a profile for the imported journal")
                    .style(dialog_design::form_select),
                    job_form,
                ))
                .push(
                    text("Review outbound access for this source in Journal Summary settings.")
                        .size(12),
                );
        }
        if let Some(retention) = job_retention {
            return controls
                .push(outcomes())
                .push(journal_field("Retention period", retention, true))
                .push(journal_field(
                    "Maximum runs",
                    row![
                        self.job_number(
                            Control::Runs,
                            &self.runs,
                            0..=i64::from(MAX_RUNS),
                            Some(Event::Runs)
                        )
                        .map(map),
                        text("0 = unlimited").size(13)
                    ]
                    .spacing(8)
                    .align_y(iced::Alignment::Center),
                    true,
                ))
                .push(journal_field(
                    "Maximum storage",
                    row![
                        self.job_number(
                            Control::Storage,
                            &self.storage,
                            0..=i64::from(MAX_STORAGE_MIB),
                            Some(Event::Storage)
                        )
                        .map(map),
                        text("MiB (0 = unlimited)").size(13)
                    ]
                    .spacing(8)
                    .align_y(iced::Alignment::Center),
                    true,
                ))
                .push(self.deduplicate().map(map))
                .push(capture_input())
                .into();
        }
        controls = controls.push(text("Retention period").size(12)).push(
            pick_list(
                [
                    RetentionMode::Days,
                    RetentionMode::Date,
                    RetentionMode::Forever,
                ],
                Some(self.retention),
                move |retention| map(Event::Retention(retention)),
            )
            .width(Length::Fill)
            .keyboard_navigation(self.focus(Control::Retention)),
        );
        controls = match self.retention {
            RetentionMode::Days => controls.push(
                text_input("Days after completion", &self.days)
                    .id(self.focus(Control::Days))
                    .on_input(move |value| map(Event::Days(value))),
            ),
            RetentionMode::Date => controls.push(
                text_input("Expiry date (YYYY-MM-DD)", &self.date)
                    .id(self.focus(Control::Date))
                    .on_input(move |value| map(Event::Date(value))),
            ),
            RetentionMode::Forever => controls,
        };
        controls
            .push(
                row![
                    column![
                        text("Maximum runs · zero for no limit").size(12),
                        text_input("Maximum runs", &self.runs)
                            .id(self.focus(Control::Runs))
                            .on_input(move |value| map(Event::Runs(value)))
                    ],
                    column![
                        text("Storage MiB · zero for no limit").size(12),
                        text_input("Storage MiB", &self.storage)
                            .id(self.focus(Control::Storage))
                            .on_input(move |value| map(Event::Storage(value)))
                    ],
                ]
                .spacing(8)
                .wrap(),
            )
            .push(self.deduplicate().map(map))
            .into()
    }

    fn deduplicate(&self) -> Element<'static, Event> {
        self.toggle(
            Control::Deduplicate,
            "Keep a single copy of identical target activity",
            self.options.deduplicate,
            Event::Deduplicate,
        )
    }

    fn job_retention(&self, popup: Option<calendar::Popup>) -> Element<'_, Message> {
        let edit = Message::AutomationJournal;
        let option = |label: &'static str, mode, control| {
            let choose = move |mode| edit(Event::Retention(mode));
            keyboard_table::action_with_id(
                radio(label, mode, Some(self.retention), choose).into(),
                Some(choose(mode)),
                false,
                Some(self.focus(control)),
            )
        };
        let days = self.retention == RetentionMode::Days;
        let date = self.uses_fixed_expiry();
        let expiry = calendar::entry(
            calendar::Endpoint::JournalExpiry,
            &self.focus_scope,
            &self.date,
            popup,
            text_input("YYYY-MM-DD", &self.date)
                .id(self.focus(Control::Date))
                .on_input_maybe(date.then_some(move |value| edit(Event::Date(value))))
                .style(dialog_design::form_input)
                .into(),
            date,
        );
        column![
            row![
                option("After", RetentionMode::Days, Control::Retention),
                self.job_number(
                    Control::Days,
                    &self.days,
                    1..=i64::from(MAX_DAYS),
                    days.then_some(Event::Days)
                )
                .map(edit),
                text("days").size(13),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            row![
                option("On", RetentionMode::Date, Control::RetentionDate),
                expiry
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            option("Never", RetentionMode::Forever, Control::RetentionForever),
        ]
        .spacing(6)
        .into()
    }

    fn job_number<'a>(
        &self,
        control: Control,
        value: &str,
        bounds: std::ops::RangeInclusive<i64>,
        edit: Option<fn(String) -> Event>,
    ) -> Element<'a, Event> {
        dialog_design::number_input(
            text_input("", value)
                .id(self.focus(control))
                .on_input_maybe(edit),
            value,
            bounds,
            1,
            edit,
            80.0,
        )
    }

    fn toggle(
        &self,
        control: Control,
        label: &'static str,
        value: bool,
        edit: fn(bool) -> Event,
    ) -> Element<'static, Event> {
        keyboard_table::action_with_id(
            checkbox(value).label(label).on_toggle(edit).into(),
            Some(edit(!value)),
            false,
            Some(self.focus(control)),
        )
    }
}

fn journal_field<'a, M: 'a>(
    label: &'static str,
    control: impl Into<Element<'a, M>>,
    aligned: bool,
) -> Element<'a, M> {
    let caption = text(label).size(13);
    if aligned {
        row![caption.width(160), control.into()]
            .spacing(8)
            .align_y(iced::Alignment::Center)
            .into()
    } else {
        column![caption, control.into()].spacing(6).into()
    }
}

fn capture_input_label(file_action: bool) -> &'static str {
    if file_action {
        "Include the file action and paths for each target"
    } else {
        "Include the commands sent to each target"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai_manager::ProfileRef;
    use crate::settings_search::test_input;
    use iced::advanced::widget::operation::focusable;
    use iced::keyboard::{Key, key::Named};
    use iced::{Font, Renderer, Size};
    use iced_runtime::{Action, UserInterface, task, user_interface::Cache};

    #[test]
    fn automation_journal_keyboard_controls_edit_their_own_draft_settings() {
        let mut draft = Draft::from_options(None);
        assert!(draft.build().unwrap().is_none());
        let edit = |draft: &Draft, control, keys: &[Named]| {
            let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
            let mut ui = UserInterface::build(
                draft.job_view(false, false, true, Vec::new(), None),
                Size::new(440.0, 620.0),
                Cache::default(),
                &mut renderer,
            );
            test_input::apply(
                &mut ui,
                &renderer,
                task::effect(Action::widget(focusable::focus(draft.focus(control)))),
            );
            keys.iter()
                .flat_map(|key| test_input::press(&mut ui, &mut renderer, Key::Named(*key), None))
                .map(|message| match message {
                    Message::AutomationJournal(edit) => edit,
                    _ => panic!("expected journal edit"),
                })
                .collect::<Vec<_>>()
        };

        let enabled = edit(&draft, Control::Enabled, &[Named::Space]);
        assert!(matches!(enabled.as_slice(), [Event::Enabled(true)]));
        draft.edit(enabled.into_iter().next().unwrap());
        assert!(
            edit(
                &draft,
                Control::Keep,
                &[Named::Space, Named::End, Named::Escape],
            )
            .is_empty()
        );
        assert_eq!(draft.build_options().unwrap().keep, Keep::Always);

        let keep = edit(
            &draft,
            Control::Keep,
            &[Named::Space, Named::End, Named::Enter],
        );
        assert!(matches!(keep.as_slice(), [Event::Keep(Keep::Failures)]));
        draft.edit(keep.into_iter().next().unwrap());
        let closing = edit(
            &draft,
            Control::Closing,
            &[Named::Space, Named::End, Named::Enter],
        );
        assert!(matches!(
            closing.as_slice(),
            [Event::Closing(Closing::Failures)]
        ));
        draft.edit(closing.into_iter().next().unwrap());
        let retention = edit(&draft, Control::RetentionForever, &[Named::Space]);
        assert!(matches!(
            retention.as_slice(),
            [Event::Retention(RetentionMode::Forever)]
        ));
        draft.edit(retention.into_iter().next().unwrap());
        let runs = edit(&draft, Control::Runs, &[Named::ArrowUp]);
        assert!(matches!(runs.as_slice(), [Event::Runs(value)] if value == "1"));
        draft.edit(runs.into_iter().next().unwrap());
        let deduplicate = edit(&draft, Control::Deduplicate, &[Named::Space]);
        assert!(matches!(
            deduplicate.as_slice(),
            [Event::Deduplicate(false)]
        ));
        draft.edit(deduplicate.into_iter().next().unwrap());

        let options = draft.build_options().unwrap();
        assert_eq!(options.retention, Retention::Forever);
        assert_eq!(options.keep, Keep::Failures);
        assert_eq!(options.closing, Closing::Failures);
        assert_eq!(options.max_runs, 1);
        assert!(!options.deduplicate);
    }

    #[test]
    fn an_exact_imported_profile_is_offered_without_selecting_it() {
        let source = |fingerprint: u8| -> JavaProfileSource {
            let fingerprint = [fingerprint; 32];
            serde_json::from_value(serde_json::json!({
                "id": "legacy-summary-profile",
                "fingerprint": fingerprint,
            }))
            .unwrap()
        };
        let profile = |id| ProfileChoice {
            id: ProfileRef::Numeric(id),
            model: "fixture".into(),
            destination: "127.0.0.1:11434".into(),
            policy_model_fingerprint: None,
            https: None,
            cli: None,
        };
        let imported = Options {
            enabled: true,
            closing: Closing::Always,
            unresolved_summary_profile: Some("legacy-summary-profile".into()),
            java_profile_source: Some(source(1)),
            ..Options::default()
        };
        let matching = SummaryProvider(Some(profile(1)), "Team profile".into(), Some(source(1)));
        let wrong = SummaryProvider(Some(profile(2)), "Team profile".into(), Some(source(2)));
        let existing = SummaryProvider(Some(profile(3)), "Team profile".into(), None);
        let other_copy = SummaryProvider(Some(profile(4)), "Team profile".into(), Some(source(1)));
        let default = SummaryProvider(None, "Use the automation journal profile".into(), None);
        let mut draft = Draft::from_options(Some(&imported));

        assert!(
            draft
                .imported_profile(&[wrong.clone(), existing.clone()])
                .is_none()
        );
        assert!(
            draft
                .imported_profile(&[matching.clone(), other_copy])
                .is_none()
        );
        let choices = [wrong.clone(), existing, matching.clone()];
        assert_eq!(draft.imported_profile(&choices), Some(&matching));
        assert_eq!(draft.build_options().unwrap(), imported);

        draft.edit(Event::UseImportedProfile(Box::new(wrong)));
        assert_eq!(draft.build_options().unwrap(), imported);

        draft.edit(Event::UseImportedProfile(Box::new(matching)));
        let selected = draft.build_options().unwrap();
        assert_eq!(selected.summary_profile, Some(profile(1)));
        assert!(selected.unresolved_summary_profile.is_none());
        assert!(selected.java_profile_source.is_none());
        assert!(draft.imported_profile(&choices).is_none());

        let mut draft = Draft::from_options(Some(&imported));
        draft.edit(Event::SummaryProfile(Box::new(default)));
        let selected = draft.build_options().unwrap();
        assert!(selected.summary_profile.is_none());
        assert!(selected.unresolved_summary_profile.is_none());
        assert!(selected.java_profile_source.is_none());
    }
}
