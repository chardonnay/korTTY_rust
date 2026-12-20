use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use iced::Element;
use iced::widget::{Id, button};
use iced_runtime::accessibility::{NodeId, Role};
use kortty_jobs::{JournalRecording, RunId};

use super::{Layout, Message};
use crate::workspace::dialog_design::accessibility;

#[derive(Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Link {
    SessionJournals,
    SessionJournal(String),
    Recording(JournalRecording),
    TargetRecording(u64, JournalRecording),
    SwarmConversation,
}

#[derive(Default)]
pub(super) struct Nodes {
    run: Option<RunId>,
    journal_root: Option<PathBuf>,
    ids: BTreeMap<Link, NodeId>,
}

impl Nodes {
    pub(super) fn select(&mut self, run: Option<RunId>, journal_root: Option<&Path>) {
        if self.run != run || self.journal_root.as_deref() != journal_root {
            self.run = run;
            self.journal_root = journal_root.map(Path::to_path_buf);
            self.ids.clear();
        }
    }

    pub(super) fn node(&mut self, link: Link) -> NodeId {
        static NEXT: AtomicU64 = AtomicU64::new(1 << 50);
        *self
            .ids
            .entry(link)
            .or_insert_with(|| NodeId(NEXT.fetch_add(1, Ordering::Relaxed)))
    }
}

pub(super) fn action<'a>(
    layout: &Layout,
    link: Link,
    label: &str,
    visible_label: impl Into<String>,
    description: Option<&str>,
    message: Option<Message>,
) -> Element<'a, Message> {
    let id = layout.journal_link_nodes.borrow_mut().node(link);
    let mut node = accessibility::named(Role::Button, label);
    if let Some(description) = description {
        node.set_description(description);
    }
    accessibility::keyboard_press(
        button(iced::widget::text(visible_label.into()).size(13))
            .style(crate::workspace::dialog_design::secondary_button)
            .on_press_maybe(message.clone())
            .into(),
        id.0,
        node,
        Id::from(format!("{:?}/journal/link/{}", layout.scope, id.0)),
        message,
        true,
    )
}
