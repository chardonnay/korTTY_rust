use super::{
    AutomaticApproval, AutomationChoice, AutomationProfile, Choice, EvidenceDraft, EvidenceLimits,
    ProfileChoice, Review, Workspace,
};
use crate::session_journal::{MAX_SUMMARY_MINUTES, summary_queue::Preferences};
use iced::window;
use jiff::Timestamp;
use std::io;

#[derive(Clone, Debug, Default)]
pub(in crate::workspace) struct BasicsDraft {
    pub interval: Option<String>,
    pub max_lines: Option<String>,
    pub full_output: Option<bool>,
    pub automatic_title: Option<bool>,
    pub recording: Option<Choice>,
    pub automation: Option<AutomationChoice>,
}

pub(in crate::workspace) enum BasicsSave {
    None,
    Save(Box<Preferences>),
    Review(Box<BasicsDraft>),
}

pub(in crate::workspace) struct Catalog {
    pub recording_choices: Vec<Choice>,
    pub recording: Choice,
    pub automation_choices: Vec<AutomationChoice>,
    pub automation: AutomationChoice,
}

fn unavailable(profile: &ProfileChoice) -> Choice {
    Choice {
        profile: Some(profile.clone()),
        label: format!(
            "Unavailable · {} · {}",
            profile.display_model(),
            profile.destination
        ),
    }
}

fn recording_profile(settings: &Preferences) -> Option<&ProfileChoice> {
    settings
        .reviewed_grant()
        .map(|grant| &grant.profile)
        .or(settings.recording_profile.as_ref())
}

fn automation_matches(choice: &AutomationChoice, settings: &Preferences) -> bool {
    match (choice, &settings.automation_profile) {
        (AutomationChoice::Inherit, None)
        | (AutomationChoice::Local, Some(AutomationProfile::Local)) => true,
        (AutomationChoice::Profile(choice), Some(AutomationProfile::Selected(profile))) => {
            choice.profile.as_ref() == Some(profile)
        }
        (AutomationChoice::Profile(choice), Some(AutomationProfile::Reviewed(grant))) => {
            choice.profile.as_ref() == Some(&grant.profile)
        }
        _ => false,
    }
}

pub(in crate::workspace) fn max_lines(value: &str) -> Option<u32> {
    value
        .trim()
        .parse()
        .ok()
        .filter(|lines| *lines <= 1_000_000)
}

impl BasicsDraft {
    fn evidence_limits(
        &self,
        saved: Option<EvidenceLimits>,
    ) -> Result<Option<EvidenceLimits>, &'static str> {
        let Some(value) = &self.max_lines else {
            return Ok(saved);
        };
        let mut limits = saved.unwrap_or_default();
        limits.max_lines_per_direction =
            max_lines(value).ok_or("Enter a line limit from 0 to 1,000,000.")?;
        Ok(if saved.is_none() && limits == EvidenceLimits::default() {
            None
        } else {
            Some(limits)
        })
    }

    fn is_empty(&self) -> bool {
        self.interval.is_none()
            && self.recording.is_none()
            && self.automation.is_none()
            && self.max_lines.is_none()
            && self.full_output.is_none()
            && self.automatic_title.is_none()
    }
}

pub(in crate::workspace) fn interval(value: &str) -> Option<u16> {
    value
        .trim()
        .parse()
        .ok()
        .filter(|minutes| (1..=MAX_SUMMARY_MINUTES).contains(minutes))
}

impl Workspace {
    pub(in crate::workspace) fn journal_summary_basics_allowed(&self) -> bool {
        crate::session_journal::topic_ai_settings::allowed(&self.clipboard.policy)
            && self.ai_features_enabled()
            && !self.exiting
    }

    pub(in crate::workspace) fn journal_summary_basic_preferences(&self) -> &Preferences {
        self.journal_summaries.queue.preferences()
    }

    pub(in crate::workspace) fn journal_summary_catalog(&self, editable: bool) -> Catalog {
        let settings = self.journal_summaries.queue.preferences();
        let mut recording_choices = vec![Choice {
            profile: None,
            label: "Use local journal profile".into(),
        }];
        if editable {
            recording_choices.extend(self.journal_summary_choices());
        }
        let recording = recording_profile(settings).map_or_else(
            || recording_choices[0].clone(),
            |profile| {
                recording_choices
                    .iter()
                    .find(|choice| choice.profile.as_ref() == Some(profile))
                    .map_or_else(|| unavailable(profile), Clone::clone)
            },
        );
        let mut automation_choices = vec![AutomationChoice::Inherit, AutomationChoice::Local];
        automation_choices.extend(
            recording_choices
                .iter()
                .skip(1)
                .cloned()
                .map(|choice| AutomationChoice::Profile(Box::new(choice))),
        );
        let automation = match &settings.automation_profile {
            None => AutomationChoice::Inherit,
            Some(AutomationProfile::Local) => AutomationChoice::Local,
            Some(
                AutomationProfile::Selected(expected)
                | AutomationProfile::Reviewed(AutomaticApproval {
                    profile: expected, ..
                }),
            ) => automation_choices
                .iter()
                .find(|candidate| automation_matches(candidate, settings))
                .cloned()
                .unwrap_or_else(|| AutomationChoice::Profile(Box::new(unavailable(expected)))),
        };
        if !self.journal_summaries_allowed() {
            recording_choices.retain(|choice| choice.reviewed().is_none());
            automation_choices.retain(|choice| match choice {
                AutomationChoice::Profile(choice) => choice.reviewed().is_none(),
                AutomationChoice::Inherit | AutomationChoice::Local => true,
            });
        }
        Catalog {
            recording_choices,
            recording,
            automation_choices,
            automation,
        }
    }

    pub(in crate::workspace) fn plan_journal_summary_basics(
        &self,
        draft: &BasicsDraft,
    ) -> Result<BasicsSave, &'static str> {
        if draft.is_empty() || !self.journal_summary_basics_allowed() {
            return Ok(BasicsSave::None);
        }
        let saved = self.journal_summaries.queue.preferences();
        let mut next = saved.clone();
        if let Some(value) = &draft.interval {
            next.interval_minutes =
                interval(value).ok_or("Enter a valid default summary interval.")?;
        }
        next.evidence_limits = draft.evidence_limits(saved.evidence_limits)?;
        if let Some(full_output) = draft.full_output {
            next.full_output = full_output;
        }
        if let Some(automatic_title) = draft.automatic_title
            && self.journal_rename_allowed()
        {
            next.automatic_title = automatic_title;
        }
        let evidence_changed =
            next.evidence_limits != saved.evidence_limits || next.full_output != saved.full_output;
        let has_reviewed_profile =
            saved.reviewed_grant().is_some() || saved.automation_grant().is_some();
        let recording = draft
            .recording
            .as_ref()
            .filter(|choice| choice.profile.as_ref() != recording_profile(saved));
        let automation = draft
            .automation
            .as_ref()
            .filter(|choice| !automation_matches(choice, saved));
        if recording.is_some() || automation.is_some() {
            let catalog = self.journal_summary_catalog(true);
            if recording.is_some_and(|choice| !catalog.recording_choices.contains(choice)) {
                return Err("The recording journal profile changed. Select it again.");
            }
            if automation.is_some_and(|choice| !catalog.automation_choices.contains(choice)) {
                return Err("The automation journal profile changed. Select it again.");
            }
        }
        if (evidence_changed && has_reviewed_profile)
            || recording.is_some_and(|choice| choice.reviewed().is_some())
            || automation.is_some_and(|choice| match choice {
                AutomationChoice::Profile(choice) => choice.reviewed().is_some(),
                AutomationChoice::Inherit => {
                    recording.is_none() && saved.reviewed_grant().is_some()
                }
                AutomationChoice::Local => false,
            })
        {
            return Ok(BasicsSave::Review(Box::new(draft.clone())));
        }
        if let Some(recording) = recording {
            next.recording_profile = recording.profile.clone();
            next.https = None;
            next.cli = None;
        }
        if let Some(automation) = automation {
            next.automation_profile = match automation {
                AutomationChoice::Inherit => None,
                AutomationChoice::Local => Some(AutomationProfile::Local),
                AutomationChoice::Profile(choice) => {
                    choice.profile.clone().map(AutomationProfile::Selected)
                }
            };
            next.automation_inherited_since =
                next.automation_profile.is_none().then(Timestamp::now);
        }
        Ok(if next == *saved {
            BasicsSave::None
        } else {
            BasicsSave::Save(Box::new(next))
        })
    }

    pub(in crate::workspace) fn open_journal_summary_settings(
        &mut self,
        id: window::Id,
        draft: Option<&BasicsDraft>,
    ) {
        self.initialize_scheduler(id, true);
        let settings = self.journal_summaries.queue.preferences();
        let Catalog {
            recording_choices,
            mut recording,
            automation_choices,
            mut automation,
        } = self.journal_summary_catalog(true);
        if draft.is_none()
            && !settings.enabled
            && recording.profile.is_none()
            && let Some(suggested) = self.preferred_journal_summary_cli(&recording_choices)
        {
            recording = suggested.clone();
        }
        let mut interval = settings.interval_minutes.to_string();
        let mut full_output = settings.full_output;
        let mut automatic_title = settings.automatic_title;
        let mut evidence_limits = settings.evidence_limits;
        let mut recording_title_request = settings
            .reviewed_grant()
            .is_some_and(|grant| grant.title_since.is_some());
        let mut automation_title_request = matches!(
            &settings.automation_profile,
            Some(AutomationProfile::Reviewed(grant)) if grant.title_since.is_some()
        );
        let mut automation_edited = false;
        if let Some(draft) = draft {
            if let Some(value) = &draft.interval {
                interval.clone_from(value);
            }
            if let Ok(limits) = draft.evidence_limits(evidence_limits) {
                evidence_limits = limits;
            }
            full_output = draft.full_output.unwrap_or(full_output);
            if self.journal_rename_allowed() {
                automatic_title = draft.automatic_title.unwrap_or(automatic_title);
            }
            if let Some(choice) = &draft.recording {
                recording_title_request &= recording == *choice;
                recording = choice.clone();
            }
            if let Some(choice) = &draft.automation {
                automation_edited = automation != *choice;
                automation_title_request &= !automation_edited;
                automation = choice.clone();
            }
            self.journal_summaries.status = None;
        }
        self.journal_summaries.reviews.insert(
            id,
            Review::Settings {
                enabled: settings.enabled,
                interval,
                imported_preferences: None,
                automatic_title,
                recording_title_request,
                automation_title_request,
                full_output,
                evidence_limits: EvidenceDraft::new(evidence_limits),
                choices: recording_choices,
                selected: recording,
                automation_choices,
                automation,
                automation_edited,
                imported_recording: false,
                imported_automation: false,
                from_logging: draft.is_some(),
                automation_source: None,
                source_profile: None,
                source_full_output: false,
                source_title_request: false,
            },
        );
    }

    pub(in crate::workspace) fn commit_journal_summary_preferences(
        &mut self,
        settings: Preferences,
    ) -> io::Result<()> {
        self.journal_summaries.queue.set_preferences(settings)?;
        let queue = &self.journal_summaries.queue;
        self.journal_summaries
            .live
            .retain(|live| queue.pending().contains(&live.receipt));
        self.revalidate_journal_summary();
        self.invalidate_automation_summary_estimates();
        if !self.journal_summaries.queue.preferences().enabled {
            self.journal_summaries.live.clear();
            if let Some(active) = &mut self.journal_summaries.active
                && active.receipt.mode == super::PassMode::Closing
            {
                active.cancel();
            }
        }
        Ok(())
    }
}
