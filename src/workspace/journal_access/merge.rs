use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use iced::widget::{button, column, container, row, scrollable, text, text_input};
use iced::{Element, Length, Task, window};

use crate::session_journal::{self, Summary, merge, viewer::Source};

use super::{Desktop, Manager, Message as JournalMessage, Mode, Workspace, label};

#[derive(Clone, Debug)]
pub enum Message {
    Open,
    Title(String),
    Submit,
    Cancel,
    Finished(u64, Result<Arc<Summary>, String>),
}

pub(super) enum State {
    Review(Review),
    Working(Worker),
}

pub(super) struct Review {
    root: PathBuf,
    items: Vec<(String, merge::Input)>,
    title: String,
    problem: Option<String>,
}

pub(super) struct Worker {
    ticket: u64,
    cancelled: Arc<AtomicBool>,
    cancelling: bool,
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}

impl Manager {
    pub(super) fn can_merge(&self) -> bool {
        let Some(catalog) = self.catalog.as_ref().filter(|_| !self.loading) else {
            return false;
        };
        let selected = self.tree.selected_indices(catalog);
        (2..=merge::MAX_SOURCES).contains(&selected.len())
            && selected.iter().all(|index| {
                let item = &catalog.journals[*index];
                item.ended_at.is_some() && item.deletion_identity.is_some()
            })
    }

    fn review_merge(&self) -> Option<Review> {
        if !self.can_merge() {
            return None;
        }
        let catalog = self.catalog.as_ref()?;
        let root = self.root.clone()?;
        let items: Vec<_> = self
            .tree
            .selected_indices(catalog)
            .into_iter()
            .map(|index| {
                let row = &catalog.journals[index];
                merge::Input::new(row)
                    .ok()
                    .map(|input| (label(&row.title, 120), input))
            })
            .collect::<Option<_>>()?;
        Some(Review {
            root,
            items,
            title: "Merged session journal".into(),
            problem: None,
        })
    }
}

impl State {
    pub(super) fn view(&self) -> Element<'_, JournalMessage> {
        let event = JournalMessage::Merge;
        let body = match self {
            Self::Review(review) => {
                let rows = review
                    .items
                    .iter()
                    .fold(column![].spacing(5), |rows, (name, _)| {
                        rows.push(text(name))
                    });
                let mut form = column![
                    text("Merge Session Journals").size(21),
                    text("Create a new journal with the selected recordings and their existing summaries. The original journals are kept."),
                    text_input("Title for the new journal", &review.title)
                        .on_input(move |title| event(Message::Title(title))),
                    scrollable(rows).height(Length::Fill),
                    row![
                        button("Merge journals").on_press_maybe(
                            (!review.title.trim().is_empty()).then_some(event(Message::Submit)),
                        ),
                        button("Cancel").on_press(event(Message::Cancel)),
                    ].spacing(8),
                ].spacing(10);
                if let Some(problem) = &review.problem {
                    form = form.push(text(problem));
                }
                form
            }
            Self::Working(worker) => column![
                text("Merge Session Journals").size(21),
                text(if worker.cancelling {
                    "Cancelling…"
                } else {
                    "Merging journals…"
                }),
                button("Cancel")
                    .on_press_maybe((!worker.cancelling).then_some(event(Message::Cancel))),
            ]
            .spacing(10),
        };
        container(body)
            .padding(14)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

impl Workspace {
    pub(super) fn update_journal_merge(
        &mut self,
        id: window::Id,
        message: Message,
    ) -> Task<Desktop> {
        let interactive = self.journal_allowed()
            && self.journal_manager_interactive(id)
            && !self.exiting
            && !self.scheduler_draining;
        let owner = self.visible_journal_manager_owner(id);
        let (ticket, open_captures) = if matches!(message, Message::Submit) && interactive {
            (
                self.allocate(),
                self.journal_metadata_captures()
                    .into_iter()
                    .filter(|capture| !capture.done().is_closed())
                    .collect(),
            )
        } else {
            (0, Vec::new())
        };
        let Some(Mode::Manager(manager)) =
            self.journals.get_mut(&id).map(|surface| &mut surface.mode)
        else {
            return Task::none();
        };
        match message {
            Message::Open if interactive && manager.merge.is_none() => {
                manager.merge = manager.review_merge().map(State::Review);
            }
            Message::Title(title) if interactive => {
                if let Some(State::Review(review)) = &mut manager.merge {
                    review.title = title.chars().take(merge::MAX_TITLE_CHARS).collect();
                    review.problem = None;
                }
            }
            Message::Cancel => {
                if let Some(State::Working(worker)) = &mut manager.merge {
                    worker.cancelled.store(true, Ordering::Release);
                    worker.cancelling = true;
                } else {
                    manager.merge = None;
                }
            }
            Message::Submit if interactive => {
                let Some(State::Review(review)) = &mut manager.merge else {
                    return Task::none();
                };
                if manager.root.as_ref() != Some(&review.root) {
                    manager.merge = None;
                    return Task::none();
                }
                if review.items.iter().any(|(_, input)| {
                    open_captures
                        .iter()
                        .any(|capture| input.matches_recording(capture))
                }) {
                    review.problem =
                        Some("Wait until the selected journals have finished recording.".into());
                    return Task::none();
                }
                let root = review.root.clone();
                let title = review.title.clone();
                let inputs: Vec<_> = review
                    .items
                    .iter()
                    .map(|(_, input)| input.clone())
                    .collect();
                let cancelled = Arc::new(AtomicBool::new(false));
                let stop = Arc::clone(&cancelled);
                let (send, receive) = async_channel::bounded(1);
                let (signal, done) = async_channel::bounded(1);
                let started = std::thread::Builder::new()
                    .name("kortty-journal-merge".into())
                    .spawn(move || {
                        let result =
                            merge::closed(&root, &inputs, &title, &|| stop.load(Ordering::Acquire))
                                .and_then(|path| {
                                    session_journal::read(&path)
                                        .map(|journal| Arc::new(journal.summary))
                                })
                                .map_err(|error| error.to_string());
                        let _ = send.try_send(result);
                        drop(signal);
                    });
                if let Err(error) = started {
                    if let Some(State::Review(review)) = &mut manager.merge {
                        review.problem = Some(error.to_string());
                    }
                    return Task::none();
                }
                manager.merge = Some(State::Working(Worker {
                    ticket,
                    cancelled,
                    cancelling: false,
                }));
                self.track_session_shutdown(done);
                return Task::future(async move {
                    let result = receive
                        .recv()
                        .await
                        .unwrap_or_else(|_| Err("The journal merge stopped.".into()));
                    Desktop::SessionJournal(
                        id,
                        JournalMessage::Merge(Message::Finished(ticket, result)),
                    )
                });
            }
            Message::Finished(ticket, result) => {
                if !matches!(&manager.merge, Some(State::Working(worker)) if worker.ticket == ticket)
                {
                    return Task::none();
                }
                manager.merge = None;
                match result {
                    Ok(summary) if interactive => {
                        let refresh = self.refresh_journal_manager(id, false);
                        if let Some(owner) = owner
                            && let Ok(source) = Source::catalog(&summary)
                        {
                            return Task::batch([
                                refresh,
                                self.open_journal_viewer(owner, source, summary.title.clone()),
                            ]);
                        }
                        return refresh;
                    }
                    Ok(_) => {}
                    Err(error) if interactive => manager.error = Some(error),
                    Err(_) => {}
                }
            }
            _ => {}
        }
        Task::none()
    }
}
