//! Per-job desktop notices derived from committed run records.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use iced::widget::{Id, checkbox, column, row, text};
use iced::{Element, Task};
use kortty_jobs::{JobId, RunOutcome, RunRecord, RunTrigger};
use serde::{Deserialize, Serialize};

use super::{Message, Page, SchedulerView, SchedulerWindow, webhooks};
use crate::workspace::dialog_design::keyboard_table;

const COOLDOWN: Duration = Duration::from_secs(60);
const MAX_PENDING: usize = 128;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Settings {
    desktop: bool,
    failed: bool,
    blocked: bool,
    recovered: bool,
    success: bool,
    cancelled: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Field {
    Desktop,
    Failed,
    Blocked,
    Recovered,
    Success,
    Cancelled,
}

impl Field {
    fn label(self) -> &'static str {
        match self {
            Self::Desktop => "Show a desktop notification",
            Self::Failed => "Fails",
            Self::Blocked => "Is blocked",
            Self::Recovered => "Recovers after a failure",
            Self::Success => "Succeeds",
            Self::Cancelled => "Is cancelled",
        }
    }

    fn value(self, settings: &mut Settings) -> &mut bool {
        match self {
            Self::Desktop => &mut settings.desktop,
            Self::Failed => &mut settings.failed,
            Self::Blocked => &mut settings.blocked,
            Self::Recovered => &mut settings.recovered,
            Self::Success => &mut settings.success,
            Self::Cancelled => &mut settings.cancelled,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Edit {
    Setting(Field, bool),
    Add(String),
    Format(String, webhooks::Format),
    Remove(String),
}

#[derive(Clone, Copy)]
pub(super) enum Control<'a> {
    Setting(Field),
    Target(&'a str),
    Format(&'a str),
    Remove(&'a str),
    Vault,
}

impl Control<'_> {
    pub(super) fn focus(self, scope: &Id) -> Id {
        let (control, detail) = match self {
            Self::Setting(field) => ("outcome", field.label()),
            Self::Target(id) => ("target", id),
            Self::Format(id) => ("format", id),
            Self::Remove(id) => ("remove", id),
            Self::Vault => ("vault", ""),
        };
        Id::from(format!(
            "{scope:?}/scheduler-notification/{control}/{detail}"
        ))
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            desktop: true,
            failed: true,
            blocked: true,
            recovered: false,
            success: false,
            cancelled: false,
        }
    }
}

impl Settings {
    pub(crate) fn from_enabled_fields(
        desktop: bool,
        triggers: impl IntoIterator<Item = Field>,
    ) -> Self {
        let mut settings = Self {
            desktop,
            failed: false,
            blocked: false,
            recovered: false,
            success: false,
            cancelled: false,
        };
        for field in triggers {
            *field.value(&mut settings) = true;
        }
        settings
    }

    pub(crate) fn notifies_on_cancellation(&self) -> bool {
        self.cancelled
    }

    pub(super) fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub(super) fn includes(&self, outcome: RunOutcome, recovered: bool) -> bool {
        self.desktop && self.matches(outcome, recovered)
    }

    pub(super) fn matches(&self, outcome: RunOutcome, recovered: bool) -> bool {
        match outcome {
            RunOutcome::Success => self.success || (self.recovered && recovered),
            RunOutcome::Failed { .. } => self.failed,
            RunOutcome::Blocked => self.blocked,
            RunOutcome::Cancelled => self.cancelled,
        }
    }

    pub(super) fn warning(self, has_webhooks: bool) -> Option<&'static str> {
        if !(self.failed || self.blocked || self.recovered || self.success || self.cancelled) {
            Some("No trigger is selected, so this job never notifies.")
        } else if !self.desktop && !has_webhooks {
            Some("Select desktop notifications or a webhook target to receive notifications.")
        } else {
            None
        }
    }

    fn edit(&mut self, field: Field, value: bool) -> bool {
        let current = field.value(self);
        std::mem::replace(current, value) != value
    }

    pub(super) fn view<'a>(
        mut self,
        scope: &Id,
        on_edit: impl Fn(Edit) -> Message + Copy + 'a,
    ) -> Element<'a, Message> {
        let mut option = |field: Field| {
            let checked = *field.value(&mut self);
            keyboard_table::action_with_id(
                checkbox(checked)
                    .label(field.label())
                    .on_toggle(move |value| on_edit(Edit::Setting(field, value)))
                    .into(),
                Some(on_edit(Edit::Setting(field, !checked))),
                true,
                Some(Control::Setting(field).focus(scope)),
            )
        };
        column![
            text("Notify when a run").size(13),
            row![
                option(Field::Failed),
                option(Field::Blocked),
                option(Field::Recovered),
                option(Field::Success),
                option(Field::Cancelled),
            ]
            .spacing(12)
            .wrap(),
            option(Field::Desktop),
        ]
        .spacing(6)
        .into()
    }
}

impl SchedulerWindow {
    pub(crate) fn edit_notifications(
        &self,
        view: &mut SchedulerView,
        draft: &Arc<()>,
        edit: Edit,
    ) -> Task<Message> {
        if self.draining
            || view.page != Page::Job
            || view.confirm.is_some()
            || view.hosted_close.is_some()
            || !Arc::ptr_eq(draft, &view.draft.notification_stamp)
            || view.draft.has_imported_archive()
            || view.draft.has_imported_transfer()
            || view.draft.has_imported_privileged()
        {
            return Task::none();
        }
        if !matches!(edit, Edit::Setting(..)) && view.draft.has_unresolved_imported_ai() {
            return Task::none();
        }
        match edit {
            Edit::Add(id) => {
                if !self
                    .webhook_choices
                    .iter()
                    .any(|choice| choice.id == id && view.draft.can_add_webhook(choice))
                {
                    return Task::none();
                }
                view.draft.webhook_targets.push(webhooks::Target {
                    credential: id.clone(),
                    format: webhooks::Format::default(),
                });
                view.dirty = true;
                view.focus_notification_control(Control::Target(&id))
            }
            Edit::Remove(id) => {
                let Some(index) = view
                    .draft
                    .webhook_targets
                    .iter()
                    .position(|target| target.credential == id)
                else {
                    return Task::none();
                };
                view.draft.webhook_targets.remove(index);
                view.dirty = true;
                let focus = if self
                    .webhook_choices
                    .iter()
                    .any(|choice| choice.id == id && choice.settings.enabled)
                {
                    Control::Target(&id)
                } else {
                    Control::Vault
                };
                view.focus_notification_control(focus)
            }
            Edit::Format(id, format) => {
                if self
                    .webhook_choices
                    .iter()
                    .any(|choice| choice.id == id && choice.uses_job_format())
                    && let Some(target) = view
                        .draft
                        .webhook_targets
                        .iter_mut()
                        .find(|target| target.credential == id)
                {
                    view.dirty |= std::mem::replace(&mut target.format, format) != format;
                }
                Task::none()
            }
            Edit::Setting(field, value) => {
                view.dirty |= view.draft.desktop_notices.edit(field, value);
                Task::none()
            }
        }
    }
}

pub(crate) struct Notice {
    job: JobId,
    outcome: RunOutcome,
    recovered: bool,
    pub(crate) title: String,
    pub(crate) body: String,
}

impl Notice {
    fn new(run: &RunRecord, recovered: bool) -> Self {
        let status = match run.outcome {
            RunOutcome::Success if recovered => "Recovered",
            RunOutcome::Success => "Successful",
            RunOutcome::Failed { .. } => "Failed",
            RunOutcome::Blocked => "Blocked",
            RunOutcome::Cancelled => "Cancelled",
        };
        let trigger = match run.trigger {
            RunTrigger::Manual => "Manual run",
            RunTrigger::Scheduled => "Scheduled run",
            RunTrigger::Dependency => "Dependency run",
            RunTrigger::Cascade => "Cascade run",
        };
        let body = match run.outcome {
            RunOutcome::Failed {
                exit_code: Some(code),
            } => {
                format!("{status} · Exit code {code} · {trigger}")
            }
            _ => format!("{status} · {trigger}"),
        };
        Self {
            job: run.job.clone(),
            outcome: run.outcome,
            recovered,
            title: format!("Job {}", run.job_name),
            body,
        }
    }
}

#[derive(Default)]
pub(super) struct State {
    pending: VecDeque<Notice>,
    last_sent: BTreeMap<JobId, Instant>,
}

impl State {
    pub(super) fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    pub(super) fn prepare(
        store: &kortty_jobs::SchedulerStore,
        graph: &kortty_jobs::JobGraph<super::SshCommand>,
        records: &[RunRecord],
    ) -> Vec<Notice> {
        let mut notices = Vec::new();
        for (index, record) in records.iter().enumerate() {
            let Some(job) = graph.job(&record.job) else {
                continue;
            };
            let settings = job.action().desktop_notices;
            if !settings.desktop || store.journal_record(record.id).is_some() {
                continue;
            }
            let recovered = (settings.success || settings.recovered)
                && recovered(store, record, &records[..index]);
            if settings.includes(record.outcome, recovered) {
                notices.push(Notice::new(record, recovered));
            }
        }
        notices
    }

    pub(super) fn committed(&mut self, notices: Vec<Notice>) {
        self.pending.extend(notices);
        let excess = self.pending.len().saturating_sub(MAX_PENDING);
        self.pending.drain(..excess);
    }

    pub(super) fn take(
        &mut self,
        now: Instant,
        allowed: bool,
        graph: &kortty_jobs::JobGraph<super::SshCommand>,
    ) -> Vec<Notice> {
        if self.pending.is_empty() {
            return Vec::new();
        }
        if !allowed {
            self.pending.clear();
            return Vec::new();
        }
        self.last_sent.retain(|id, last| {
            now.saturating_duration_since(*last) < COOLDOWN && graph.job(id).is_some()
        });
        self.pending
            .drain(..)
            .filter(|notice| {
                let Some(job) = graph.job(&notice.job) else {
                    return false;
                };
                if !job
                    .action()
                    .desktop_notices
                    .includes(notice.outcome, notice.recovered)
                {
                    return false;
                }
                match self.last_sent.entry(notice.job.clone()) {
                    std::collections::btree_map::Entry::Vacant(entry) => {
                        entry.insert(now);
                        true
                    }
                    std::collections::btree_map::Entry::Occupied(_) => false,
                }
            })
            .collect()
    }
}

pub(super) fn recovered(
    store: &kortty_jobs::SchedulerStore,
    record: &RunRecord,
    earlier: &[RunRecord],
) -> bool {
    record.outcome == RunOutcome::Success
        && store
            .latest_finished(&record.job)
            .into_iter()
            .chain(earlier.iter().filter(|run| run.job == record.job))
            .max_by_key(|run| run.finished_at)
            .is_some_and(|run| {
                matches!(run.outcome, RunOutcome::Failed { .. } | RunOutcome::Blocked)
            })
}
