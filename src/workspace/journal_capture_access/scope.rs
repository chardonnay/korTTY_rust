use std::collections::{BTreeMap, BTreeSet, HashMap};

use iced::widget::{column, scrollable};

use crate::terminal_logging::RedactionSecrets;

use super::*;

#[derive(Clone, Copy, Debug)]
pub enum Action {
    Pane(pane_grid::Pane, bool),
    WholeTab(bool),
    Start,
    Cancel,
}

#[derive(Default)]
pub(in crate::workspace) struct Scopes {
    drafts: HashMap<u64, Draft>,
    requests: HashMap<u64, Selection>,
}

struct Draft {
    owner: window::Id,
    ticket: u64,
    recording: Option<u64>,
    panes: BTreeMap<pane_grid::Pane, ProbeTarget>,
    selected: BTreeSet<pane_grid::Pane>,
    all: bool,
}

#[derive(Clone)]
pub(super) struct Selection {
    pub(super) anchor: pane_grid::Pane,
    all: bool,
    members: BTreeMap<pane_grid::Pane, ProbeTarget>,
}

impl Selection {
    pub(super) fn anchor_matches(&self, session: SessionId, generation: u64) -> bool {
        self.members.get(&self.anchor)
            == Some(&ProbeTarget {
                session,
                generation,
            })
    }
}

pub(super) struct Shared {
    all: bool,
    members: BTreeMap<pane_grid::Pane, Member>,
    next_number: usize,
    retired: Vec<Receiver<()>>,
    redaction: Option<Result<RedactionSecrets, ()>>,
    authority: Arc<()>,
}

struct Member {
    target: ProbeTarget,
    number: usize,
    // Preserve the label and scrollback boundary if this pane reconnects.
    label: Option<String>,
    seed: bool,
    reconnected: bool,
    attempted: bool,
    included: bool,
    attachment_version: u64,
    binding: Option<Binding>,
    retiring: Option<Receiver<()>>,
}

impl Member {
    fn new(target: ProbeTarget, number: usize, seed: bool) -> Self {
        Self {
            target,
            number,
            label: None,
            seed,
            reconnected: false,
            attempted: false,
            included: true,
            attachment_version: 0,
            binding: None,
            retiring: None,
        }
    }
}

impl Scopes {
    pub(super) fn contains(&self, tab: u64) -> bool {
        self.drafts.contains_key(&tab) || self.requests.contains_key(&tab)
    }

    pub(super) fn request(&self, tab: u64) -> Option<&Selection> {
        self.requests.get(&tab)
    }

    pub(super) fn remove(&mut self, tab: u64) {
        self.drafts.remove(&tab);
        self.requests.remove(&tab);
    }

    pub(in crate::workspace) fn discard_draft(&mut self, tab: u64) {
        self.drafts.remove(&tab);
    }

    pub(super) fn clear(&mut self) {
        self.drafts.clear();
        self.requests.clear();
    }
}

impl Shared {
    pub(super) fn new(selection: Selection) -> Self {
        let next_number = selection.members.len() + 1;
        Self {
            all: selection.all,
            members: selection
                .members
                .into_iter()
                .enumerate()
                .map(|(index, (pane, target))| (pane, Member::new(target, index + 1, true)))
                .collect(),
            next_number,
            retired: Vec::new(),
            redaction: None,
            authority: Arc::new(()),
        }
    }

    pub(super) fn redaction(&self) -> Option<RedactionSecrets> {
        self.redaction.as_ref()?.as_ref().ok().cloned()
    }

    fn from_single(slot: pane_grid::Pane, mut binding: Binding, secrets: RedactionSecrets) -> Self {
        let target = ProbeTarget {
            session: binding.id,
            generation: binding.generation,
        };
        let mut shared = Self::new(Selection {
            anchor: slot,
            all: false,
            members: BTreeMap::from([(slot, target)]),
        });
        let member = shared
            .members
            .get_mut(&slot)
            .expect("original journal pane");
        binding.note_authority = Arc::new(());
        member.binding = Some(binding);
        member.attempted = true;
        member.seed = false;
        member.label = Some(FIRST_PANE_SOURCE.into());
        shared.keep_secrets(secrets);
        shared
    }

    pub(super) fn authority(&self) -> &Arc<()> {
        &self.authority
    }

    fn keep_secrets(&mut self, secrets: RedactionSecrets) {
        self.redaction = Some(match self.redaction.take() {
            None => Ok(secrets),
            Some(previous) => {
                previous.and_then(|previous| previous.combine(&secrets).map_err(|_| ()))
            }
        });
    }

    pub(super) fn bindings(&self) -> impl Iterator<Item = &Binding> {
        self.members
            .values()
            .filter(|member| member.included)
            .filter_map(|member| member.binding.as_ref())
    }

    pub(super) fn source_for(&self, id: SessionId) -> Option<&str> {
        self.members
            .values()
            .find(|member| {
                member.included
                    && member
                        .binding
                        .as_ref()
                        .is_some_and(|binding| binding.ready && binding.id == id)
            })?
            .label
            .as_deref()
    }

    pub(super) fn reconnect(&mut self, previous: ProbeTarget, replacement: ProbeTarget) {
        if let Some(member) = self
            .members
            .values_mut()
            .find(|member| member.target == previous)
        {
            member.target = replacement;
            member.seed = false;
            member.reconnected = true;
            member.attempted = false;
            self.authority = Arc::new(());
        }
    }

    pub(super) fn finish(&mut self) -> (Vec<JournalAttachment>, Vec<Receiver<()>>) {
        self.authority = Arc::new(());
        let mut retired = std::mem::take(&mut self.retired);
        let attachments = std::mem::take(&mut self.members)
            .into_values()
            .filter_map(|member| {
                retired.extend(member.retiring);
                member.binding.map(|binding| binding.attachment)
            })
            .collect();
        (attachments, retired)
    }

    fn retire(&mut self, slot: pane_grid::Pane) -> std::io::Result<()> {
        let Some(member) = self.members.get(&slot) else {
            return Ok(());
        };
        let done = member
            .binding
            .as_ref()
            .map(|binding| detach(binding.attachment.clone()))
            .transpose()?;
        let member = self.members.remove(&slot).expect("current journal member");
        self.retired.extend(done);
        self.retired.extend(member.retiring);
        self.authority = Arc::new(());
        Ok(())
    }
}

fn detach(attachment: JournalAttachment) -> std::io::Result<Receiver<()>> {
    let (signal, done) = bounded(1);
    thread::Builder::new()
        .name("kortty-journal-pane-detach".into())
        .spawn(move || {
            block_on(attachment.detach());
            drop(signal);
        })?;
    Ok(done)
}

impl Entry {
    pub(super) fn scope_editable(&self) -> bool {
        self.automatic.is_none()
            && self.recording().is_some()
            && (self.shared.is_some()
                || matches!(
                    self.phase,
                    Phase::Active {
                        source: Some(Binding { ready: true, .. }),
                        retiring: None,
                        ..
                    }
                ))
    }
}

impl Workspace {
    fn eligible_scope_targets(&self, tab: &Tab) -> BTreeMap<pane_grid::Pane, ProbeTarget> {
        tab.grid
            .iter()
            .filter_map(|(&slot, _)| {
                let (session, pane) = self.journal_source_at(tab, slot)?;
                Some((
                    slot,
                    ProbeTarget {
                        session,
                        generation: pane.stream_generation,
                    },
                ))
            })
            .collect()
    }

    pub(super) fn choose_journal_scope(&mut self, owner: window::Id, id: u64) {
        let Some(tab) = self.journal_tab_in(owner, id) else {
            return;
        };
        let panes = self.eligible_scope_targets(tab);
        let initial = panes
            .get_key_value(&tab.focused)
            .or_else(|| panes.first_key_value())
            .map(|(&slot, _)| slot);
        let Some(initial) = initial else {
            return;
        };
        let editing = self
            .journal_captures
            .get(&id)
            .filter(|entry| entry.scope_editable());
        let (recording, selected, all) = match editing {
            Some(entry) => match &entry.shared {
                Some(shared) => (
                    Some(entry.run),
                    shared
                        .members
                        .iter()
                        .filter(|(_, member)| member.included)
                        .map(|(&slot, _)| slot)
                        .collect(),
                    shared.all,
                ),
                None => (Some(entry.run), BTreeSet::from([entry.pane]), false),
            },
            None => (None, BTreeSet::from([initial]), false),
        };
        let ticket = self.allocate();
        self.journal_scopes.drafts.insert(
            id,
            Draft {
                owner,
                ticket,
                recording,
                panes,
                selected,
                all,
            },
        );
    }

    pub(super) fn journal_scope_action(
        &mut self,
        owner: window::Id,
        id: u64,
        ticket: u64,
        action: Action,
    ) -> Task<Desktop> {
        if !self.is_active_journal_tab(owner, id) || !self.journal_allowed() {
            return Task::none();
        }
        let Some(draft) = self
            .journal_scopes
            .drafts
            .get_mut(&id)
            .filter(|draft| draft.owner == owner && draft.ticket == ticket)
        else {
            return Task::none();
        };
        match action {
            Action::Cancel => self.journal_scopes.remove(id),
            Action::WholeTab(all) => draft.all = all,
            Action::Pane(slot, included) if !draft.all && draft.panes.contains_key(&slot) => {
                if included {
                    draft.selected.insert(slot);
                } else {
                    draft.selected.remove(&slot);
                }
            }
            Action::Start => {
                if !self.journal_scope_enabled(owner) {
                    self.journal_scopes.remove(id);
                    return Task::none();
                }
                let Some(draft) = self.journal_scopes.drafts.remove(&id) else {
                    return Task::none();
                };
                let Some(tab) = self
                    .journal_tab_in(owner, id)
                    .filter(|tab| self.journal_toggle_enabled_for(tab))
                else {
                    return Task::none();
                };
                let mut members = self.eligible_scope_targets(tab);
                if !draft.all {
                    members.retain(|slot, target| {
                        draft.selected.contains(slot) && draft.panes.get(slot) == Some(target)
                    });
                }
                let anchor = members
                    .get_key_value(&tab.focused)
                    .or_else(|| members.first_key_value())
                    .map(|(&slot, _)| slot);
                let Some(anchor) = anchor else {
                    self.notice(
                        owner,
                        "Select at least one connected terminal pane for the journal.".into(),
                    );
                    return Task::none();
                };
                if let Some(run) = draft.recording {
                    if let Some(entry) = self
                        .journal_captures
                        .get_mut(&id)
                        .filter(|entry| entry.run == run && entry.scope_editable())
                    {
                        if entry.shared.is_none()
                            && let Phase::Active { source, .. } = &mut entry.phase
                            && let Some(binding) = source.as_ref()
                        {
                            let Some(secrets) = self
                                .sessions
                                .get(&binding.id)
                                .and_then(|pane| pane.session.journal_redaction_secrets())
                            else {
                                return Task::none();
                            };
                            let binding = source.take().expect("active journal binding");
                            entry.shared = Some(Shared::from_single(entry.pane, binding, secrets));
                        }
                        let Some(shared) = &mut entry.shared else {
                            return Task::none();
                        };
                        shared.all = draft.all;
                        shared.authority = Arc::new(());
                        for (&slot, member) in &mut shared.members {
                            member.included = draft.all || draft.selected.contains(&slot);
                        }
                        for (slot, target) in members {
                            shared.members.entry(slot).or_insert_with(|| {
                                let number = shared.next_number;
                                shared.next_number += 1;
                                Member::new(target, number, false)
                            });
                        }
                        return self.reconcile_shared_journal(id);
                    }
                    return Task::none();
                }
                self.journal_scopes.requests.insert(
                    id,
                    Selection {
                        anchor,
                        all: draft.all,
                        members,
                    },
                );
                let task = self.start_journal_for(owner, id, false);
                if !self.journal_ai_starts.contains_key(&id) {
                    self.journal_scopes.remove(id);
                }
                return task;
            }
            _ => {}
        }
        Task::none()
    }

    pub(super) fn journal_scope_view(
        &self,
        owner: window::Id,
        tab: &Tab,
    ) -> Option<Element<'_, Desktop>> {
        if !self.journal_allowed() || tab.incognito {
            return None;
        }
        let draft = self
            .journal_scopes
            .drafts
            .get(&tab.id)
            .filter(|draft| draft.owner == owner)?;
        let current = self.eligible_scope_targets(tab);
        let ticket = draft.ticket;
        let id = tab.id;
        let send = move |action| Desktop::JournalCapture(Message::Scope(owner, id, ticket, action));
        let mut rows = column![].spacing(4);
        for (index, (&slot, &session)) in tab
            .grid
            .iter()
            .collect::<BTreeMap<_, _>>()
            .into_iter()
            .enumerate()
        {
            let name = self
                .sessions
                .get(&session)
                .map(connection_name)
                .unwrap_or_default();
            let focused = if slot == tab.focused {
                " (Focused)"
            } else {
                ""
            };
            let mut choice = checkbox(draft.all || draft.selected.contains(&slot))
                .label(format!("Pane {} — {name}{focused}", index + 1));
            if !draft.all
                && current
                    .get(&slot)
                    .is_some_and(|target| draft.panes.get(&slot) == Some(target))
            {
                choice = choice.on_toggle(move |included| send(Action::Pane(slot, included)));
            }
            rows = rows.push(choice);
        }
        let can_start = if draft.all {
            !current.is_empty()
        } else {
            draft.selected.iter().any(|slot| {
                current
                    .get(slot)
                    .is_some_and(|target| draft.panes.get(slot) == Some(target))
            })
        };
        Some(
            column![
                text(if draft.recording.is_some() {
                    "Change recorded terminal panes"
                } else {
                    "Record terminal panes"
                }),
                checkbox(draft.all)
                    .label("Whole tab, including future splits")
                    .on_toggle(move |enabled| send(Action::WholeTab(enabled))),
                container(scrollable(rows).height(Length::Shrink)).max_height(144),
                row![
                    button(if draft.recording.is_some() {
                        "Apply"
                    } else {
                        "Start journal"
                    })
                    .on_press_maybe(can_start.then(|| send(Action::Start))),
                    button("Cancel").on_press(send(Action::Cancel)),
                ]
                .spacing(6),
            ]
            .spacing(4)
            .into(),
        )
    }

    pub(super) fn reconcile_shared_journal(&mut self, id: u64) -> Task<Desktop> {
        let Some(tab) = self
            .journal_tab(id)
            .filter(|tab| self.journal_allowed() && !tab.incognito)
        else {
            self.stop_journal(id);
            return Task::none();
        };
        let present: BTreeSet<_> = tab.grid.iter().map(|(&slot, _)| slot).collect();
        let eligible = self.eligible_scope_targets(tab);
        let reconnecting: Vec<_> = tab
            .grid
            .iter()
            .filter_map(|(&slot, &session)| {
                let pane = self.sessions.get(&session)?;
                (self.journal_capture_allowed_at(tab, slot)
                    && (pane.ssh.is_some()
                        || pane.frame.serial.is_some()
                        || pane.saved_serial.is_some())
                    && !eligible.contains_key(&slot))
                .then_some((
                    slot,
                    ProbeTarget {
                        session,
                        generation: pane.stream_generation,
                    },
                ))
            })
            .collect();
        let Some(entry) = self.journal_captures.get_mut(&id) else {
            return Task::none();
        };
        let Some(capture) = entry.recording().cloned() else {
            return Task::none();
        };
        let Some(shared) = &mut entry.shared else {
            return Task::none();
        };
        shared.retired.retain(|done| !done.is_closed());
        let removed: Vec<_> = shared
            .members
            .keys()
            .filter(|slot| !present.contains(slot))
            .copied()
            .collect();
        for slot in removed {
            if let Err(error) = shared.retire(slot) {
                self.fail_journal(id, error.to_string());
                return Task::none();
            }
        }
        if shared.all {
            for (&slot, &target) in &eligible {
                shared.members.entry(slot).or_insert_with(|| {
                    let number = shared.next_number;
                    shared.next_number += 1;
                    Member::new(target, number, false)
                });
            }
        }
        let mut tasks = Vec::new();
        let mut new_secrets = Vec::new();
        let mut changed = false;
        for (&slot, member) in &mut shared.members {
            let target = member.target;
            let current = eligible.get(&slot);
            if member.binding.as_ref().is_some_and(|binding| {
                !member.included
                    || (binding.id, binding.generation) != (target.session, target.generation)
                    || current != Some(&target)
            }) && let Some(binding) = &member.binding
            {
                let done = match detach(binding.attachment.clone()) {
                    Ok(done) => done,
                    Err(error) => {
                        self.fail_journal(id, error.to_string());
                        return Task::none();
                    }
                };
                member.binding = None;
                tasks.push(when_closed(
                    done.clone(),
                    Message::PaneRetired(id, entry.run),
                ));
                member.retiring = Some(done);
                changed = true;
            }
            if !member.included {
                member.attempted = false;
                member.seed = false;
                member.reconnected = false;
                continue;
            }
            if member.binding.is_some()
                || member
                    .retiring
                    .as_ref()
                    .is_some_and(|done| !done.is_closed())
                || member.attempted
                || current != Some(&target)
            {
                continue;
            }
            member.retiring = None;
            let pane = &self.sessions[&target.session];
            let Some(secrets) = pane.session.journal_redaction_secrets() else {
                continue;
            };
            let label = member.label.get_or_insert_with(|| {
                let name = pane
                    .session
                    .journal_metadata(
                        Metadata {
                            connection_name: connection_name(pane),
                            ..Metadata::default()
                        },
                        &self.clipboard.policy.terminal_logging,
                    )
                    .map(|metadata| metadata.connection_name)
                    .unwrap_or_default();
                if name.is_empty() {
                    format!("Pane {}", member.number)
                } else {
                    let name: String = name
                        .chars()
                        .filter(|character| {
                            !character.is_control()
                                && crate::session_journal::is_display_character(*character)
                        })
                        .take(80)
                        .collect();
                    format!("Pane {} — {name}", member.number)
                }
            });
            let start = if member.seed {
                JournalAttachStart::Seeded
            } else if member.reconnected {
                JournalAttachStart::Reconnected(journal_isolation(pane))
            } else {
                JournalAttachStart::Connected(journal_isolation(pane))
            };
            member.attempted = true;
            let result = pane.session.attach_journal_configured(
                capture.sink().for_terminal(label.clone()),
                self.clipboard.policy.terminal_logging.clone(),
                start,
                pane.journal_config.capture_input && pane.frame.serial.is_none(),
            );
            match result {
                Ok((attachment, reply)) => {
                    member.attachment_version += 1;
                    let version = member.attachment_version;
                    new_secrets.push(secrets);
                    changed = true;
                    member.binding = Some(Binding {
                        id: target.session,
                        generation: target.generation,
                        attachment,
                        note_authority: Arc::new(()),
                        ready: false,
                    });
                    let run = entry.run;
                    tasks.push(Task::future(async move {
                        let result = reply
                            .recv()
                            .await
                            .map_err(|_| {
                                "The terminal ended before the journal could attach.".to_owned()
                            })
                            .and_then(|result| result.map_err(|error| error.to_string()));
                        Desktop::JournalCapture(Message::PaneAttached(
                            id,
                            run,
                            slot,
                            target.session,
                            target.generation,
                            version,
                            result,
                        ))
                    }));
                }
                Err(error) => entry.notice = Some(format!("Could not record {label} ({error:?}).")),
            }
        }
        for secrets in new_secrets {
            shared.keep_secrets(secrets);
        }
        if changed {
            shared.authority = Arc::new(());
        }
        if !shared.members.iter().any(|(slot, member)| {
            member.included
                && (member.binding.is_some()
                    || !member.attempted
                    || member
                        .retiring
                        .as_ref()
                        .is_some_and(|done| !done.is_closed())
                    || reconnecting.contains(&(*slot, member.target)))
        }) && (!shared.all || present.len() == shared.members.len())
        {
            self.stop_journal(id);
        }
        Task::batch(tasks)
    }

    pub(super) fn shared_journal_attached(
        &mut self,
        id: u64,
        run: u64,
        slot: pane_grid::Pane,
        target: ProbeTarget,
        version: u64,
        result: Result<(), String>,
    ) -> Task<Desktop> {
        let Some(entry) = self
            .journal_captures
            .get_mut(&id)
            .filter(|entry| entry.run == run)
        else {
            return Task::none();
        };
        let Some(member) = entry
            .shared
            .as_mut()
            .and_then(|shared| shared.members.get_mut(&slot))
            .filter(|member| {
                member.included && member.target == target && member.attachment_version == version
            })
        else {
            return Task::none();
        };
        let Some(binding) = member.binding.as_mut().filter(|binding| {
            (binding.id, binding.generation) == (target.session, target.generation)
        }) else {
            return Task::none();
        };
        match result {
            Ok(()) => binding.ready = true,
            Err(error) => {
                member.binding = None;
                entry.notice = Some(error);
            }
        }
        self.reconcile_shared_journal(id)
    }
}

#[cfg(test)]
mod tests {
    use iced::futures::StreamExt as _;

    use crate::session::{GridSize, Session};
    use crate::session_journal::{CaptureKind, capture_page};

    use super::super::tests::{Scratch, wait};
    use super::*;

    fn local(workspace: &mut Workspace, capture_input: bool) -> SessionId {
        let grid = GridSize::default();
        let session = if cfg!(windows) {
            let options = kortty_pty::LaunchOptions {
                shell: kortty_pty::LocalShell::CommandPrompt,
                ..kortty_pty::LaunchOptions::default()
            };
            Session::start_local(
                grid,
                kortty_terminal::TerminalProfile::Xterm,
                options,
                true,
                None,
            )
        } else {
            Session::start(grid, kortty_terminal::TerminalProfile::Xterm)
        }
        .unwrap();
        let id = workspace.store_session(session, grid, 14);
        let pane = workspace.sessions.get_mut(&id).unwrap();
        pane.journal_config.capture_input = capture_input;
        wait(|| pane.session.journal_available());
        if cfg!(windows) {
            // ConPTY can accept input before the command interpreter is ready to read it.
            wait(|| {
                let frame = pane.session.frame();
                let columns = usize::from(frame.screen.columns).max(1);
                frame.screen.cells.chunks(columns).any(|line| {
                    let text: String = line.iter().map(|cell| cell.text.as_str()).collect();
                    text.trim_end().ends_with('>')
                })
            });
        }
        pane.frame = pane.session.frame();
        id
    }

    fn split(workspace: &mut Workspace, owner: window::Id, id: SessionId) -> pane_grid::Pane {
        let tab = workspace
            .windows
            .get_mut(&owner)
            .unwrap()
            .tab_mut()
            .unwrap();
        tab.grid
            .split(pane_grid::Axis::Vertical, tab.primary, id)
            .unwrap()
            .0
    }

    fn receive(workspace: &mut Workspace, task: Task<Desktop>, count: usize) {
        let mut actions = iced_runtime::task::into_stream(task).unwrap();
        let mut seen = 0;
        while seen < count {
            let action = block_on(actions.next()).expect("terminal attachment result");
            if let iced_runtime::Action::Output(Desktop::JournalCapture(
                message @ Message::PaneAttached(..),
            )) = action
            {
                let _ = workspace.update_journal_capture(message);
                seen += 1;
            }
        }
    }

    #[track_caller]
    fn echo(workspace: &Workspace, id: SessionId, value: &str) {
        let session = &workspace.sessions[&id].session;
        session
            .send(format!("echo {value}\r").into_bytes())
            .unwrap();
        wait(|| {
            let frame = session.frame();
            let columns = usize::from(frame.screen.columns).max(1);
            frame.screen.cells.chunks(columns).any(|line| {
                let text: String = line.iter().map(|cell| cell.text.as_str()).collect();
                text.trim() == value
            })
        });
    }

    #[test]
    fn shared_journal_selected_and_whole_tab_follow_their_own_panes() {
        for whole in [false, true] {
            let scratch = Scratch::new();
            let mut workspace = Workspace::default();
            workspace.window_settings.session_journal.directory =
                scratch.0.join("journals").display().to_string();
            let (owner, _) = workspace.open_window(false);
            let first = local(&mut workspace, false);
            let second = local(&mut workspace, true);
            let excluded = local(&mut workspace, true);
            workspace.add_tab(owner, first);
            let second_slot = split(&mut workspace, owner, second);
            if !whole {
                split(&mut workspace, owner, excluded);
            }
            let tab = workspace.windows[&owner].tab().unwrap();
            let (id, first_slot) = (tab.id, tab.primary);
            let _ = workspace.toggle_journal_for(owner, id);
            let ticket = workspace.journal_scopes.drafts[&id].ticket;
            if whole {
                let _ = workspace.journal_scope_action(owner, id, ticket, Action::WholeTab(true));
            } else {
                let _ = workspace.journal_scope_action(
                    owner,
                    id,
                    ticket,
                    Action::Pane(second_slot, true),
                );
            }
            let _ = workspace.journal_scope_action(owner, id, ticket, Action::Start);
            let entry = &workspace.journal_captures[&id];
            let run = entry.run;
            let Phase::Starting(_, startup) = &entry.phase else {
                panic!("scope did not start a journal");
            };
            wait(|| startup.done.is_closed());
            let attach = workspace.journal_started(id, run);
            assert_eq!(
                workspace.journal_captures[&id]
                    .shared
                    .as_ref()
                    .unwrap()
                    .bindings()
                    .count(),
                2
            );
            receive(&mut workspace, attach, 2);
            let capture = workspace.journal_captures[&id].recording().unwrap().clone();
            assert!(!workspace.sessions[&first].session.journal_input_enabled());
            assert!(workspace.sessions[&second].session.journal_input_enabled());
            echo(&workspace, first, "first-journal-scope-marker");
            echo(&workspace, second, "second-journal-scope-marker");

            let future = local(&mut workspace, true);
            let future_slot = split(&mut workspace, owner, future);
            let attach = workspace.reconcile_journal_sources();
            if whole {
                assert_eq!(
                    workspace.journal_captures[&id]
                        .shared
                        .as_ref()
                        .unwrap()
                        .bindings()
                        .count(),
                    3
                );
                receive(&mut workspace, attach, 1);
            } else {
                assert!(
                    !workspace.sessions[&excluded]
                        .session
                        .journal_input_enabled()
                );
                echo(&workspace, excluded, "excluded-journal-scope-marker");
            }
            assert_eq!(
                workspace.sessions[&future].session.journal_input_enabled(),
                whole
            );
            echo(&workspace, future, "future-journal-scope-marker");

            if !whole {
                assert!(workspace.journal_scope_enabled(owner));
                workspace.choose_journal_scope(owner, id);
                let ticket = workspace.journal_scopes.drafts[&id].ticket;
                let _ = workspace.journal_scope_action(
                    owner,
                    id,
                    ticket,
                    Action::Pane(second_slot, false),
                );
                let _ = workspace.journal_scope_action(
                    owner,
                    id,
                    ticket,
                    Action::Pane(future_slot, true),
                );
                let changed = workspace.journal_scope_action(owner, id, ticket, Action::Start);
                receive(&mut workspace, changed, 1);
                wait(|| !workspace.sessions[&second].session.journal_input_enabled());
                echo(&workspace, second, "removed-during-capture-marker");
                echo(&workspace, future, "added-during-capture-marker");

                workspace.choose_journal_scope(owner, id);
                let ticket = workspace.journal_scopes.drafts[&id].ticket;
                let _ = workspace.journal_scope_action(
                    owner,
                    id,
                    ticket,
                    Action::Pane(second_slot, true),
                );
                let changed = workspace.journal_scope_action(owner, id, ticket, Action::Start);
                receive(&mut workspace, changed, 1);
                echo(&workspace, second, "restored-during-capture-marker");
            }

            // Removing the original source leaves the other pane and the same journal active.
            let _ = workspace.close_pane(owner, first_slot);
            let _ = workspace.reconcile_journal_sources();
            assert_eq!(workspace.journal_captures[&id].run, run);
            echo(&workspace, second, "remaining-journal-scope-marker");
            workspace.stop_journal(id);
            wait(|| capture.done().is_closed());
            let page = capture_page(capture.directory(), None, None, None).unwrap();
            let seen = |value: &str| {
                page.records
                    .iter()
                    .find(|row| row.kind == CaptureKind::Output && row.text.contains(value))
            };
            let first = seen("first-journal-scope-marker").unwrap();
            let second = seen("second-journal-scope-marker").unwrap();
            let remaining = seen("remaining-journal-scope-marker").unwrap();
            assert_ne!(first.source, second.source);
            assert_eq!(second.source, remaining.source);
            assert_eq!(seen("future-journal-scope-marker").is_some(), whole);
            assert!(seen("excluded-journal-scope-marker").is_none());
            if !whole {
                assert!(seen("removed-during-capture-marker").is_none());
                assert!(seen("added-during-capture-marker").is_some());
                assert_eq!(
                    seen("restored-during-capture-marker").unwrap().source,
                    second.source
                );
            }
            assert!(!workspace.sessions[&future].session.journal_input_enabled());
            for pane in workspace.sessions.values() {
                let done = pane.session.stop();
                wait(|| done.is_closed());
            }
            for done in std::mem::take(&mut workspace.pending_shutdown) {
                wait(|| done.is_closed());
            }
        }
    }

    #[test]
    fn shared_journal_can_expand_a_capture_started_before_the_tab_was_split() {
        let scratch = Scratch::new();
        let mut workspace = Workspace::default();
        workspace.window_settings.session_journal.directory =
            scratch.0.join("journals").display().to_string();
        let (owner, _) = workspace.open_window(false);
        let first = local(&mut workspace, true);
        workspace.add_tab(owner, first);
        let tab = workspace.windows[&owner].tab().unwrap();
        let (id, first_slot) = (tab.id, tab.primary);
        let _ = workspace.toggle_journal_for(owner, id);
        let entry = &workspace.journal_captures[&id];
        let run = entry.run;
        let Phase::Starting(_, startup) = &entry.phase else {
            panic!("journal did not start");
        };
        wait(|| startup.done.is_closed());
        let attached = workspace.journal_started(id, run);
        super::super::tests::deliver_journal_attachment(&mut workspace, attached);
        let capture = workspace.journal_captures[&id].recording().unwrap().clone();
        let prior_authority = workspace.live_journal_note_authority(&capture).unwrap();
        assert!(prior_authority());
        echo(&workspace, first, "original-before-expanding-scope");
        let second = local(&mut workspace, true);
        let second_slot = split(&mut workspace, owner, second);

        assert!(workspace.journal_scope_enabled(owner));
        workspace.choose_journal_scope(owner, id);
        let ticket = workspace.journal_scopes.drafts[&id].ticket;
        let _ = workspace.journal_scope_action(owner, id, ticket, Action::Pane(second_slot, true));
        let attached = workspace.journal_scope_action(owner, id, ticket, Action::Start);
        receive(&mut workspace, attached, 1);
        assert!(!prior_authority());
        echo(&workspace, first, "original-after-expanding-scope");
        echo(&workspace, second, "new-pane-after-expanding-scope");

        workspace.choose_journal_scope(owner, id);
        let ticket = workspace.journal_scopes.drafts[&id].ticket;
        let _ = workspace.journal_scope_action(owner, id, ticket, Action::Pane(first_slot, false));
        let _ = workspace.journal_scope_action(owner, id, ticket, Action::Start);
        wait(|| {
            workspace.journal_captures[&id]
                .shared
                .as_ref()
                .unwrap()
                .members[&first_slot]
                .retiring
                .as_ref()
                .is_none_or(Receiver::is_closed)
        });
        workspace.choose_journal_scope(owner, id);
        let ticket = workspace.journal_scopes.drafts[&id].ticket;
        let _ = workspace.journal_scope_action(owner, id, ticket, Action::Pane(first_slot, true));
        let attached = workspace.journal_scope_action(owner, id, ticket, Action::Start);
        receive(&mut workspace, attached, 1);
        echo(&workspace, first, "original-after-rejoining-scope");
        assert_eq!(workspace.journal_captures[&id].run, run);
        workspace.stop_journal(id);
        wait(|| capture.done().is_closed());
        let records = capture_page(capture.directory(), None, None, None)
            .unwrap()
            .records;
        for (marker, source_prefix) in [
            ("original-before-expanding-scope", FIRST_PANE_SOURCE),
            ("original-after-expanding-scope", FIRST_PANE_SOURCE),
            ("original-after-rejoining-scope", FIRST_PANE_SOURCE),
            ("new-pane-after-expanding-scope", "Pane 2"),
        ] {
            let record = records
                .iter()
                .find(|row| row.kind == CaptureKind::Output && row.text.contains(marker))
                .unwrap_or_else(|| panic!("missing captured output {marker}"));
            assert!(
                record
                    .source
                    .as_deref()
                    .is_some_and(|label| label.starts_with(source_prefix)),
                "unexpected source for {marker}: {:?}",
                record.source
            );
        }
        for pane in workspace.sessions.values() {
            let done = pane.session.stop();
            wait(|| done.is_closed());
        }
    }
}
