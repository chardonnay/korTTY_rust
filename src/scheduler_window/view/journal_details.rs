use std::time::SystemTime;

use iced::widget::{column, row, text};
use iced::{Alignment, Element, Length};
use iced_runtime::accessibility::{self as native, NodeId, Role};
use kortty_jobs::RunId;

use crate::session_journal::automation::run_links::{LinkedJournal, MAX_BULK_OPEN, RunJournalRow};
use crate::session_journal::tree::RunStatus;
use crate::workspace::dialog_design::accessibility;

use super::super::{JournalDetails, Message, SchedulerWindow};
use super::{Layout, journal_links, polite_status};

const TITLE: NodeId = NodeId(752);
const LOOKUP_STATUS: NodeId = NodeId(753);
const LOOKUP_LIMIT: NodeId = NodeId(754);

pub(super) fn view<'a>(
    state: Option<&'a JournalDetails>,
    scheduler: &SchedulerWindow,
    run: RunId,
    layout: &Layout,
) -> Element<'a, Message> {
    let heading = "Session Journals";
    let mut details = column![native::control(
        text(heading).size(15).into(),
        TITLE,
        accessibility::named(Role::Heading, heading),
        None,
        |_| None,
    )]
    .spacing(4);
    match state {
        Some(JournalDetails::Ready(report)) => {
            if report.rows.len() > MAX_BULK_OPEN {
                details = details.push(polite_status(
                    LOOKUP_STATUS,
                    "Open an individual journal below.",
                ));
            }
            for (index, row) in report.rows.iter().enumerate() {
                let label = row_label(row, scheduler);
                let key = journal_links::Link::SessionJournal(row.id.clone());
                if let Some(journal) = &row.journal {
                    let name = format!("Open session journal {}, {}", index + 1, journal.title);
                    let action = journal_links::action(
                        layout,
                        key,
                        &name,
                        "Open",
                        Some(&label),
                        Some(Message::OpenSessionJournal(run, row.id.clone())),
                    );
                    details = details.push(
                        row![text(label).width(Length::Fill), action]
                            .spacing(7)
                            .align_y(Alignment::Center),
                    );
                } else {
                    details = details.push(polite_status(
                        layout.journal_link_nodes.borrow_mut().node(key),
                        &label,
                    ));
                }
            }
            if report.limited {
                details = details.push(polite_status(
                    LOOKUP_LIMIT,
                    "The Session Journal lookup reached its scan limit.",
                ));
            }
        }
        Some(JournalDetails::Failed(error)) => {
            details = details.push(polite_status(
                LOOKUP_STATUS,
                &format!("Could not look up Session Journals ({error})."),
            ));
        }
        Some(JournalDetails::Loading) => {
            details = details.push(polite_status(LOOKUP_STATUS, "Looking up Session Journals…"));
        }
        None => {
            details = details.push(polite_status(
                LOOKUP_STATUS,
                "Select the run to load Session Journals.",
            ));
        }
    }
    details.into()
}

pub(in crate::scheduler_window) fn row_label(
    row: &RunJournalRow,
    scheduler: &SchedulerWindow,
) -> String {
    row.journal.as_ref().map_or_else(
        || format!("Journal unavailable ({})", row.id),
        |journal| label(journal, scheduler),
    )
}

fn label(journal: &LinkedJournal, scheduler: &SchedulerWindow) -> String {
    let mut label = journal.title.clone();
    let mut add = |part: &str| {
        label.push_str(" · ");
        label.push_str(part);
    };
    if journal.duplicate {
        if let Some(started) = journal.started_at {
            add(&format!(
                "Identical journal from {}",
                scheduler.local_time(SystemTime::from(started))
            ));
        } else {
            add("Identical earlier journal");
        }
    }
    if let Some(status) = journal.status {
        add(match status {
            RunStatus::Success => "Succeeded",
            RunStatus::Cancelled => "Cancelled",
            RunStatus::Blocked => "Blocked",
            RunStatus::Failed => "Failed",
        });
    }
    if journal.usage.call_count == 0 {
        add("No AI usage");
    } else {
        add(&format!("{} AI tokens", journal.usage.total_tokens));
        if journal.usage.cost > 0.0 {
            add(&format!(
                "≈ {:.4} {}",
                journal.usage.cost,
                journal.usage.currency.as_deref().unwrap_or_default()
            ));
        } else if journal.usage.local {
            add("Local AI");
        }
    }
    if journal.pinned {
        add("Pinned");
    } else if let Some(expiry) = journal.expires_at {
        add(&format!(
            "Expires {}",
            scheduler.local_time(SystemTime::from(expiry))
        ));
    }
    label
}
