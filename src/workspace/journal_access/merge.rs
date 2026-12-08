use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use iced::widget::{button, checkbox, column, container, row, scrollable, text, text_input};
use iced::{Element, Length, Task, window};

use crate::local_ai::{Cancel, Profile};
use crate::session_journal::{self, Summary, merge, summary_ai::Run, viewer::Source};
use crate::terminal_logging::{Redactor, Secrets};

use super::{Desktop, Manager, Message as JournalMessage, Mode, Workspace, label};

#[derive(Clone, Debug)]
pub enum Message {
    Open,
    Title(String),
    Refine(bool),
    Submit,
    Cancel,
    Finished(u64, Result<(Arc<Summary>, bool), String>),
}

pub(super) enum State {
    Review(Review),
    Working(Worker),
}

pub(super) struct Review {
    root: PathBuf,
    items: Vec<(String, merge::Input)>,
    title: String,
    profile: Option<Box<Profile>>,
    refine: bool,
    problem: Option<String>,
}

pub(super) struct Worker {
    ticket: u64,
    cancelled: Arc<AtomicBool>,
    cancelling: bool,
    refine: bool,
    ai_cancel: Option<Cancel>,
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

    fn review_merge(&self, profile: Option<Profile>) -> Option<Review> {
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
            profile: profile.map(Box::new),
            refine: false,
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
                    review.profile.as_ref().map(|profile| checkbox(review.refine)
                        .label(format!("Refine the overview with {}", profile.journal_name()))
                        .on_toggle(move |refine| event(Message::Refine(refine)))),
                    review.refine.then(|| text("The local model receives the masked summaries only.").size(13)),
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
        let profile = matches!(message, Message::Open | Message::Submit)
            .then(|| self.merge_overview_profile())
            .flatten();
        let mask = (matches!(message, Message::Submit) && profile.is_some()).then(|| {
            (
                self.vault.as_ref().map_or_else(
                    Default::default,
                    crate::vault_window::VaultWindow::journal_question_secrets,
                ),
                self.clipboard.policy.terminal_logging.clone(),
            )
        });
        let Some(Mode::Manager(manager)) =
            self.journals.get_mut(&id).map(|surface| &mut surface.mode)
        else {
            return Task::none();
        };
        match message {
            Message::Open if interactive && manager.merge.is_none() => {
                manager.merge = manager.review_merge(profile).map(State::Review);
            }
            Message::Title(title) if interactive => {
                if let Some(State::Review(review)) = &mut manager.merge {
                    review.title = title.chars().take(merge::MAX_TITLE_CHARS).collect();
                    review.problem = None;
                }
            }
            Message::Refine(refine) if interactive => {
                if let Some(State::Review(review)) = &mut manager.merge {
                    review.refine = refine && review.profile.is_some();
                }
            }
            Message::Cancel => {
                if let Some(State::Working(worker)) = &mut manager.merge {
                    worker.cancelled.store(true, Ordering::Release);
                    worker.cancelling = true;
                    worker.ai_cancel.take();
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
                let refine = review.refine;
                let model = profile
                    .filter(|profile| refine && review.profile.as_deref() == Some(profile))
                    .zip(mask)
                    .and_then(|(profile, (vault, redactions))| {
                        let revision = redactions.redaction_revision();
                        let credential = profile.probe_credential().ok().flatten();
                        let (run, cancel) =
                            Run::begin_startup_local(profile.with_output_limit(1024), move || {
                                let policy = crate::clipboard_policy::ClipboardPolicy::load();
                                if session_journal::topic_ai_settings::allowed(&policy)
                                    && policy.terminal_logging.redaction_revision() == revision
                                {
                                    Ok(())
                                } else {
                                    Err("Managed policy changed during the journal merge.".into())
                                }
                            })
                            .ok()?;
                        Some(((run, vault, redactions, credential), cancel))
                    });
                let (model, ai_cancel) = model.unzip();
                let (send, receive) = async_channel::bounded(1);
                let (signal, done) = async_channel::bounded(1);
                let started = std::thread::Builder::new()
                    .name("kortty-journal-merge".into())
                    .spawn(move || {
                        let result = merge::closed_with_overview(
                            &root,
                            &inputs,
                            &title,
                            &|| stop.load(Ordering::Acquire),
                            |sections| {
                                let (run, vault, redactions, credential) = model?;
                                let mask = |input: &str| {
                                    let secrets = Secrets::default();
                                    vault.add_matches(input, &secrets);
                                    if let Some(credential) = &credential {
                                        secrets.add(credential);
                                    }
                                    let redactor =
                                        Redactor::for_journal(secrets.seal()?, redactions.clone());
                                    crate::workspace::terminal_ai::mask::prompt_counted(
                                        &redactor, input,
                                    )
                                    .map(|(value, _)| value)
                                    .map_err(std::io::Error::other)
                                };
                                run.refine_merged_overview(sections, &mask).ok()
                            },
                        )
                        .and_then(|(path, refined)| {
                            session_journal::read(&path)
                                .map(|journal| (Arc::new(journal.summary), refined))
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
                    refine,
                    ai_cancel,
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
                let Some(State::Working(worker)) = &manager.merge else {
                    return Task::none();
                };
                if worker.ticket != ticket {
                    return Task::none();
                }
                let requested = worker.refine;
                manager.merge = None;
                match result {
                    Ok((summary, refined)) if interactive => {
                        let refresh = self.refresh_journal_manager(id, false);
                        if let Some(owner) = owner
                            && let Ok(source) = Source::catalog(&summary)
                        {
                            if requested && !refined {
                                self.notice(owner, "The merged journal kept its combined overview because AI refinement was unavailable.".into());
                            }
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
