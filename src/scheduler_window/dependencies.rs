use std::collections::BTreeSet;

use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::{Id, button, column, container, row, scrollable, space, text};
use iced::{Element, Length, Task, Theme};
use iced_runtime::accessibility::{self as native, NodeId, Role};
use kortty_jobs::{Job, JobGraph, JobId};

use super::{Draft, Message, SshCommand};
use crate::workspace::dialog_design::{self, accessibility, keyboard_table, scroll};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum List {
    Attached,
    Available,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Movement {
    Previous,
    Next,
    First,
    Last,
}

#[derive(Clone, Debug)]
pub(crate) enum Event {
    Toggle,
    Open,
    Close,
    Apply,
    Remove,
    Select(List, JobId, Modifiers),
    Move(List, Movement, bool),
    Traverse(bool),
}

#[derive(Default)]
struct Selection {
    selected: BTreeSet<JobId>,
    anchor: Option<JobId>,
    current: Option<JobId>,
}

impl Selection {
    fn select(&mut self, jobs: &[Entry<'_>], id: JobId, modifiers: Modifiers) {
        let Some(index) = jobs.iter().position(|job| *job.id == id) else {
            return;
        };
        let anchor = self
            .anchor
            .as_ref()
            .and_then(|anchor| jobs.iter().position(|job| job.id == anchor));
        if modifiers.shift()
            && let Some(anchor) = anchor
        {
            self.selected = jobs[index.min(anchor)..=index.max(anchor)]
                .iter()
                .map(|job| job.id.clone())
                .collect();
        } else {
            if modifiers.command() {
                if !self.selected.remove(&id) {
                    self.selected.insert(id.clone());
                }
            } else {
                self.selected = BTreeSet::from([id.clone()]);
            }
            self.anchor = Some(id.clone());
        }
        self.current = Some(id);
    }

    fn move_to(&mut self, jobs: &[Entry<'_>], movement: Movement, extend: bool) {
        let current = self
            .current
            .as_ref()
            .and_then(|current| jobs.iter().position(|job| job.id == current));
        let last = jobs.len().saturating_sub(1);
        let next = match movement {
            Movement::Previous => current.map_or(last, |index| index.saturating_sub(1)),
            Movement::Next => current.map_or(0, |index| (index + 1).min(last)),
            Movement::First => 0,
            Movement::Last => last,
        };
        if let Some(job) = jobs.get(next) {
            let modifiers = if extend {
                Modifiers::SHIFT
            } else {
                Modifiers::empty()
            };
            self.select(jobs, job.id.clone(), modifiers);
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
enum PickerFocus {
    #[default]
    List,
    Cancel,
    Confirm,
}

#[derive(Clone, Copy)]
struct Entry<'a> {
    id: &'a JobId,
    name: &'a str,
}

impl<'a> From<&'a Job<SshCommand>> for Entry<'a> {
    fn from(job: &'a Job<SshCommand>) -> Self {
        Self {
            id: job.id(),
            name: job.name(),
        }
    }
}

impl PickerFocus {
    fn next(self, backwards: bool) -> Self {
        match (self, backwards) {
            (Self::List, false) | (Self::Confirm, true) => Self::Cancel,
            (Self::Cancel, false) | (Self::List, true) => Self::Confirm,
            (Self::Confirm, false) | (Self::Cancel, true) => Self::List,
        }
    }
}

#[derive(Default)]
struct Picker {
    selection: Selection,
    focus: PickerFocus,
}

#[derive(Default)]
pub(super) struct Editor {
    pub(super) expanded: bool,
    attached: Selection,
    picker: Option<Picker>,
}

pub(super) enum Change {
    Add(BTreeSet<JobId>),
    Remove(BTreeSet<JobId>),
}

impl Editor {
    pub(super) fn close(&mut self) {
        self.picker = None;
    }

    pub(super) fn reset(&mut self) {
        self.close();
        self.attached = Selection::default();
    }

    pub(super) fn update(
        &mut self,
        graph: &JobGraph<SshCommand>,
        draft: &Draft,
        event: Event,
    ) -> Result<Option<Change>, &'static str> {
        match event {
            Event::Toggle if self.picker.is_none() => self.expanded = !self.expanded,
            Event::Open if self.expanded && self.picker.is_none() => {
                self.picker = Some(Picker::default())
            }
            Event::Close => self.close(),
            Event::Apply if let Some(picker) = self.picker.take() => {
                let selected = picker.selection.selected;
                let choices: BTreeSet<_> = List::Available
                    .jobs(graph, draft)
                    .into_iter()
                    .map(|entry| entry.id)
                    .collect();
                if selected.iter().any(|id| !choices.contains(id)) {
                    return Err("Jobs changed. Review the available dependencies again.");
                }
                return Ok((!selected.is_empty()).then_some(Change::Add(selected)));
            }
            Event::Remove if self.expanded && self.picker.is_none() => {
                let selection = std::mem::take(&mut self.attached);
                let mut selected = selection.selected;
                selected.retain(|id| draft.dependencies.contains(id));
                return Ok((!selected.is_empty()).then_some(Change::Remove(selected)));
            }
            Event::Select(list, id, modifiers) => {
                if let Some(selection) = self.selection_mut(list) {
                    selection.select(&list.jobs(graph, draft), id, modifiers);
                }
            }
            Event::Move(list, movement, extend) => {
                if let Some(selection) = self.selection_mut(list) {
                    selection.move_to(&list.jobs(graph, draft), movement, extend);
                }
            }
            Event::Traverse(backwards) if let Some(picker) = &mut self.picker => {
                picker.focus = picker.focus.next(backwards);
            }
            _ => {}
        }
        Ok(None)
    }

    fn selection_mut(&mut self, list: List) -> Option<&mut Selection> {
        match list {
            List::Attached if self.expanded && self.picker.is_none() => Some(&mut self.attached),
            List::Available => self.picker.as_mut().map(|picker| {
                picker.focus = PickerFocus::List;
                &mut picker.selection
            }),
            _ => None,
        }
    }

    pub(super) fn disclosure<'a>(&self, scope: &Id, count: usize) -> Element<'a, Message> {
        let title = if count == 0 {
            "Dependencies".into()
        } else {
            format!("Dependencies ({count})")
        };
        super::view::job_disclosure(
            scope,
            900,
            title,
            self.expanded,
            None,
            Message::Dependencies(Event::Toggle),
        )
    }

    pub(super) fn attached<'a>(
        &self,
        scope: &Id,
        graph: &'a JobGraph<SshCommand>,
        draft: &'a Draft,
        modifiers: Modifiers,
    ) -> Element<'a, Message> {
        let jobs = List::Attached.jobs(graph, draft);
        let choices = list_view(
            List::Attached,
            scope,
            jobs,
            &self.attached,
            modifiers,
            "No dependencies. The job runs independently.",
        );
        row![
            keyboard_table::view_with_id(choices, focus(scope, "attached"), |key, modifiers, _| {
                movement(List::Attached, key, modifiers)
                    .map_or(keyboard_table::TableKey::Ignored, |event| {
                        keyboard_table::TableKey::Handled(Some(event))
                    })
            }),
            column![
                action(scope, 901, "Add…", Some(Event::Open)),
                action(
                    scope,
                    902,
                    "Remove",
                    (!self.attached.selected.is_empty()).then_some(Event::Remove),
                ),
            ]
            .spacing(6),
        ]
        .spacing(8)
        .into()
    }

    pub(super) fn modal<'a>(
        &self,
        owner: Element<'a, Message>,
        scope: &Id,
        graph: &'a JobGraph<SshCommand>,
        draft: &'a Draft,
        modifiers: Modifiers,
        information: Option<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        let Some(picker) = &self.picker else {
            return crate::workspace::native_popup::information_dialog(
                owner,
                information,
                Message::PermissionsHelp(false),
            );
        };
        let jobs = List::Available.jobs(graph, draft);
        let empty = jobs.is_empty();
        let picker_focus = picker.focus;
        let contents = if empty {
            column![
                text("There is no further job this job can depend on without creating a cycle.")
                    .size(14),
            ]
        } else {
            column![
                text("Select the jobs that must succeed before this job runs. Jobs that would create a cycle are not offered.")
                    .size(14),
                list_view(List::Available, scope, jobs, &picker.selection, modifiers, ""),
            ]
        };
        let contents = column![
            text("Add dependencies").size(18),
            contents.spacing(10),
            row![
                space::horizontal().width(Length::Fill),
                (!empty).then(|| modal_button(
                    "Cancel",
                    Event::Close,
                    picker_focus == PickerFocus::Cancel
                )),
                modal_button(
                    "OK",
                    Event::Apply,
                    empty || picker_focus != PickerFocus::Cancel
                ),
            ]
            .spacing(8),
        ]
        .spacing(12);
        let mut node = accessibility::named(Role::Dialog, "Add dependencies");
        node.set_modal();
        let panel = native::control(
            container(contents)
                .padding(16)
                .width(452)
                .style(panel_style)
                .into(),
            NodeId(903),
            node,
            None,
            |_| None,
        );
        crate::workspace::native_popup::modal_dialog(
            owner,
            Some(panel),
            Message::Dependencies(Event::Close),
            move |key, modifiers| picker_key(key, modifiers, empty, picker_focus),
        )
    }

    pub(super) fn reveal(&self, scope: &Id, list: List) -> Task<crate::workspace::Message> {
        let selection = match list {
            List::Attached => &self.attached,
            List::Available => {
                let Some(picker) = &self.picker else {
                    return Task::none();
                };
                &picker.selection
            }
        };
        selection.current.as_ref().map_or_else(Task::none, |id| {
            scroll::reveal_row(list.scroll_id(scope), list.row_id(scope, id))
        })
    }
}

impl List {
    fn jobs<'a>(self, graph: &'a JobGraph<SshCommand>, draft: &'a Draft) -> Vec<Entry<'a>> {
        match self {
            Self::Attached => draft
                .dependencies
                .iter()
                .map(|id| {
                    graph.job(id).map_or(
                        Entry {
                            id,
                            name: id.as_str(),
                        },
                        Entry::from,
                    )
                })
                .collect(),
            Self::Available => {
                let candidates = draft.id.as_ref().map_or_else(
                    || graph.jobs().iter().collect(),
                    |id| graph.allowed_predecessors(id),
                );
                candidates
                    .into_iter()
                    .filter(|job| !draft.dependencies.contains(job.id()))
                    .map(Entry::from)
                    .collect()
            }
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Attached => "attached",
            Self::Available => "available",
        }
    }

    fn scroll_id(self, scope: &Id) -> Id {
        focus(scope, &format!("{}/scroll", self.key()))
    }

    fn row_id(self, scope: &Id, id: &JobId) -> Id {
        focus(scope, &format!("{}/{}", self.key(), id.as_str()))
    }
}

fn focus(scope: &Id, control: &str) -> Id {
    Id::from(format!("{scope:?}/dependency/{control}"))
}

fn movement(list: List, key: &Key, modifiers: Modifiers) -> Option<Message> {
    if modifiers.control() || modifiers.logo() || modifiers.alt() {
        return None;
    }
    let movement = match key {
        Key::Named(Named::ArrowUp) => Movement::Previous,
        Key::Named(Named::ArrowDown) => Movement::Next,
        Key::Named(Named::Home) => Movement::First,
        Key::Named(Named::End) => Movement::Last,
        _ => return None,
    };
    Some(Message::Dependencies(Event::Move(
        list,
        movement,
        modifiers.shift(),
    )))
}

fn picker_key(key: &Key, modifiers: Modifiers, empty: bool, focus: PickerFocus) -> Option<Message> {
    let event = match key {
        Key::Named(Named::Enter | Named::Space)
            if modifiers.is_empty() && !empty && focus == PickerFocus::Cancel =>
        {
            Event::Close
        }
        Key::Named(Named::Enter) if modifiers.is_empty() => Event::Apply,
        Key::Named(Named::Space)
            if modifiers.is_empty() && (empty || focus == PickerFocus::Confirm) =>
        {
            Event::Apply
        }
        Key::Named(Named::Tab)
            if !empty && !modifiers.control() && !modifiers.logo() && !modifiers.alt() =>
        {
            Event::Traverse(modifiers.shift())
        }
        _ if !empty && focus == PickerFocus::List => {
            return movement(List::Available, key, modifiers);
        }
        _ => return None,
    };
    Some(Message::Dependencies(event))
}

fn list_view<'a>(
    list: List,
    scope: &Id,
    jobs: Vec<Entry<'a>>,
    selection: &Selection,
    modifiers: Modifiers,
    placeholder: &'static str,
) -> Element<'a, Message> {
    let id = NodeId(match list {
        List::Attached => 904,
        List::Available => 905,
    });
    let mut rows = column![];
    if jobs.is_empty() {
        rows = rows.push(container(text(placeholder).size(13)).padding([6, 8]));
    }
    for (index, job) in jobs.into_iter().enumerate() {
        let selected = selection.selected.contains(job.id);
        let message = Message::Dependencies(Event::Select(list, job.id.clone(), modifiers));
        let mut node = accessibility::named(Role::ListBoxOption, job.name);
        node.set_selected(selected);
        let entry = button(text(job.name).size(14))
            .padding([5, 8])
            .width(Length::Fill)
            .style(move |theme, status| row_style(theme, status, selected))
            .on_press(message.clone());
        rows = rows.push(
            container(accessibility::press_in(
                entry.into(),
                (id.0 << 32) + index as u64,
                node,
                None,
                Some(message),
                Some(id),
            ))
            .id(list.row_id(scope, job.id))
            .width(Length::Fill),
        );
    }
    let label = match list {
        List::Attached => "Current dependencies",
        List::Available => "Available dependencies",
    };
    let mut node = accessibility::named(Role::ListBox, label);
    node.set_multiselectable();
    native::control(
        container(scrollable(rows).id(list.scroll_id(scope)).spacing(4))
            .padding(1)
            .style(panel_style)
            .width(Length::Fill)
            .height(match list {
                List::Attached => 110,
                List::Available => 280,
            })
            .into(),
        id,
        node,
        None,
        |_| None,
    )
}

fn row_style(theme: &Theme, status: button::Status, selected: bool) -> button::Style {
    if selected {
        button::primary(theme, status)
    } else {
        dialog_design::tab(theme, status, false)
    }
}

fn panel_style(theme: &Theme) -> container::Style {
    dialog_design::page(theme).border(
        iced::border::rounded(4)
            .width(1)
            .color(dialog_design::form_outline(theme)),
    )
}

fn action<'a>(
    scope: &Id,
    id: u64,
    label: &'static str,
    event: Option<Event>,
) -> Element<'a, Message> {
    let message = event.map(Message::Dependencies);
    accessibility::keyboard_press(
        button(label)
            .padding([5, 12])
            .style(dialog_design::form_button)
            .on_press_maybe(message.clone())
            .into(),
        id,
        accessibility::named(Role::Button, label),
        focus(scope, label),
        message,
        true,
    )
}

fn modal_button(label: &'static str, event: Event, focused: bool) -> Element<'static, Message> {
    let id = if label == "OK" { 906 } else { 907 };
    let message = Message::Dependencies(event);
    accessibility::press_in(
        button(label)
            .padding([6, 14])
            .style(move |theme, status| {
                if focused {
                    button::primary(theme, status)
                } else {
                    dialog_design::form_button(theme, status)
                }
            })
            .on_press(message.clone())
            .into(),
        id,
        accessibility::named(Role::Button, label),
        None,
        Some(message),
        Some(NodeId(903)),
    )
}
