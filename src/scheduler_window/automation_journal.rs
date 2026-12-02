//! Editor for a job's separate, opt-in session journal capture and retention.

use std::fmt;

use iced::widget::{Id, button, checkbox, column, pick_list, row, text, text_input};
use iced::{Element, Length};

use crate::ai_manager::JavaProfileSource;
use crate::session_journal::automation::{
    Closing, Keep, MAX_RUNS, MAX_STORAGE_MIB, Options, Retention,
};
use crate::session_journal::summary_queue::ProfileChoice;
use crate::workspace::dialog_design::keyboard_table;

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
    Days,
    Date,
    Runs,
    Storage,
    Deduplicate,
}

impl Draft {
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
        // Disabled capture has no visible inputs to correct. Keep any valid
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

    pub(super) fn view(
        &self,
        file_action: bool,
        virtual_terminal: bool,
        profiles: Vec<SummaryProvider>,
    ) -> Element<'_, Event> {
        self.view_with_input(
            Some(if file_action {
                "Include the file action and paths for each target"
            } else {
                "Include the commands sent to each target"
            }),
            virtual_terminal,
            profiles,
        )
    }

    pub(crate) fn swarm_view(&self, profiles: Vec<SummaryProvider>) -> Element<'_, Event> {
        self.view_with_input(
            Some("Include reviewed commands sent to each target"),
            false,
            profiles,
        )
    }

    fn view_with_input(
        &self,
        capture_input_label: Option<&'static str>,
        virtual_terminal: bool,
        profiles: Vec<SummaryProvider>,
    ) -> Element<'_, Event> {
        let mut controls = column![self.toggle(
            Control::Enabled,
            "Record a session journal per target",
            self.options.enabled,
            Event::Enabled,
        )]
        .spacing(6);
        if !self.options.enabled {
            return controls.into();
        }
        if let Some(label) = capture_input_label {
            controls = controls.push(self.toggle(
                Control::Input,
                label,
                self.options.capture_input,
                Event::Input,
            ));
        }
        if virtual_terminal {
            controls = controls
                .push(text("The journal includes redacted virtual terminal screenshots.").size(12));
        }
        controls = controls
            .push(text("Outcomes to keep").size(12))
            .push(
                pick_list(
                    [Keep::Always, Keep::Failures],
                    Some(self.options.keep),
                    Event::Keep,
                )
                .width(Length::Fill)
                .keyboard_navigation(self.focus(Control::Keep)),
            )
            .push(text("Closing summary").size(12))
            .push(
                pick_list(
                    [Closing::Off, Closing::Always, Closing::Failures],
                    Some(self.options.closing),
                    Event::Closing,
                )
                .width(Length::Fill)
                .keyboard_navigation(self.focus(Control::Closing)),
            );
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
            controls = controls.push(text("Closing summary profile").size(12));
            if let Some(choice) = self.imported_profile(&profiles) {
                let action = Event::UseImportedProfile(Box::new(choice.clone()));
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
                .push(
                    pick_list(profiles, selected, |choice| {
                        Event::SummaryProfile(Box::new(choice))
                    })
                    .width(Length::Fill)
                    .keyboard_navigation(self.focus(Control::SummaryProfile))
                    .placeholder("Select a profile for the imported journal"),
                )
                .push(
                    text("Review outbound access for this source in Journal Summary settings.")
                        .size(12),
                );
        }
        controls = controls.push(text("Retention period").size(12)).push(
            pick_list(
                [
                    RetentionMode::Days,
                    RetentionMode::Date,
                    RetentionMode::Forever,
                ],
                Some(self.retention),
                Event::Retention,
            )
            .width(Length::Fill)
            .keyboard_navigation(self.focus(Control::Retention)),
        );
        controls = match self.retention {
            RetentionMode::Days => controls.push(
                text_input("Days after completion", &self.days)
                    .id(self.focus(Control::Days))
                    .on_input(Event::Days),
            ),
            RetentionMode::Date => controls.push(
                text_input("Expiry date (YYYY-MM-DD)", &self.date)
                    .id(self.focus(Control::Date))
                    .on_input(Event::Date),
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
                            .on_input(Event::Runs)
                    ],
                    column![
                        text("Storage MiB · zero for no limit").size(12),
                        text_input("Storage MiB", &self.storage)
                            .id(self.focus(Control::Storage))
                            .on_input(Event::Storage)
                    ],
                ]
                .spacing(8)
                .wrap(),
            )
            .push(self.toggle(
                Control::Deduplicate,
                "Keep a single copy of identical target activity",
                self.options.deduplicate,
                Event::Deduplicate,
            ))
            .into()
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
                draft.view(false, false, Vec::new()),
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
        let retention = edit(
            &draft,
            Control::Retention,
            &[Named::Space, Named::End, Named::Enter],
        );
        assert!(matches!(
            retention.as_slice(),
            [Event::Retention(RetentionMode::Forever)]
        ));
        draft.edit(retention.into_iter().next().unwrap());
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
