use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use iced::widget::{Id, button, column, container, row, rule, text};
use iced::{Element, Font, Length, Task};
use iced_runtime::accessibility::{self as native, AccessibleNode, Action, NodeId, Role};
use kortty_jobs::RunId;

use super::{Layout, Message, SchedulerView, SchedulerWindow, polite_status};
use crate::scheduled_agent_review::Ticket;
use crate::scheduler_window::{
    RunProposalView,
    agent::{checked_proposal, invocation},
};
use crate::workspace::dialog_design::{self, accessibility, keyboard_table};

const HEADING: NodeId = NodeId(755);
const STATUS: NodeId = NodeId(756);

#[derive(Default)]
pub(super) struct Nodes {
    run: Option<RunId>,
    targets: BTreeMap<usize, TargetNodes>,
}

#[derive(Default)]
struct TargetNodes {
    ticket: Option<Ticket>,
    ids: Vec<NodeId>,
}

impl Nodes {
    pub(super) fn select(&mut self, run: Option<RunId>) {
        if self.run != run {
            self.run = run;
            self.targets.clear();
        }
    }

    fn target(&mut self, ticket: &Ticket) -> impl FnMut() -> NodeId + '_ {
        let target = self.targets.entry(ticket.target_index()).or_default();
        if target.ticket.as_ref() != Some(ticket) {
            target.ticket = Some(ticket.clone());
            target.ids.clear();
        }
        let mut index = 0;
        move || {
            static NEXT: AtomicU64 = AtomicU64::new(1 << 51);
            if target.ids.len() == index {
                target
                    .ids
                    .push(NodeId(NEXT.fetch_add(1, Ordering::Relaxed)));
            }
            let id = target.ids[index];
            index += 1;
            id
        }
    }
}

pub(super) fn status(proposals: &[RunProposalView<'_>]) -> &'static str {
    proposals
        .iter()
        .map(|proposal| match proposal {
            RunProposalView::Awaiting { .. } => (4, "Awaiting"),
            RunProposalView::Authorized(target) | RunProposalView::Executing(target)
                if target.initial_probe =>
            {
                (2, "Probing")
            }
            RunProposalView::Authorized(_) => (3, "Approved"),
            RunProposalView::Generating(_) => (1, "Generating"),
            RunProposalView::Executing(_) => (0, "Running"),
        })
        .max_by_key(|(priority, _)| *priority)
        .map_or("Running", |(_, label)| label)
}

pub(super) fn view<'a>(
    runtime: &SchedulerWindow,
    scheduler_view: &SchedulerView,
    run: RunId,
    job_name: &'a str,
    started_at: SystemTime,
    proposals: Vec<RunProposalView<'a>>,
) -> Element<'a, Message> {
    let layout = &scheduler_view.layout;
    let focus = heading_focus(layout, run);
    let heading =
        keyboard_table::view_with_id(text(job_name).size(19).into(), focus.clone(), |_, _, _| {
            keyboard_table::TableKey::Ignored
        });
    let mut node = accessibility::named(Role::Heading, job_name);
    node.add_action(Action::Focus);
    let mut details = column![
        native::control(heading, HEADING, node, Some(focus), |_| None),
        polite_status(STATUS, status(&proposals)),
    ]
    .spacing(8);
    if proposals.is_empty() {
        return details
            .push(text(format!("Started {}", runtime.local_time(started_at))))
            .into();
    }
    for proposal in proposals {
        details = details.push(target_view(runtime, scheduler_view, proposal));
    }
    details.into()
}

fn heading_focus(layout: &Layout, run: RunId) -> Id {
    Id::from(format!("{:?}/journal/{run}/proposal", layout.scope))
}

pub(super) fn focus_review<Message: Send + 'static>(layout: &Layout, run: RunId) -> Task<Message> {
    use iced::advanced::widget::operation::{focusable, scope};

    iced_runtime::task::effect(iced_runtime::Action::widget(scope(
        layout.scope.clone(),
        focusable::focus(heading_focus(layout, run)),
    )))
    .chain(dialog_design::scroll::reveal_focused(
        layout.journal_detail_scope.clone(),
        layout.journal_detail.clone(),
    ))
}

fn target_view<'a>(
    runtime: &SchedulerWindow,
    scheduler_view: &SchedulerView,
    proposal: RunProposalView<'a>,
) -> Element<'a, Message> {
    let target = proposal.target();
    let ticket = target.ticket;
    let layout = &scheduler_view.layout;
    let mut nodes = layout.proposal_nodes.borrow_mut();
    let mut next = nodes.target(ticket);
    let group = next();
    let label = format!(
        "Target {} of {} · {}",
        target.index + 1,
        target.count,
        target.route.reference.target.label()
    );
    let context = match target.swarm_round {
        Some(round) => format!("{label}, Swarm round {round}"),
        None => label.clone(),
    };
    let mut readable = |role: Role, name: &str, content: Element<'a, Message>| {
        AccessibleNode::new(next(), accessibility::named(role, name), None)
            .with_parent(group)
            .wrap(content, |_| None)
    };
    let mut details = column![text(label).wrapping(text::Wrapping::WordOrGlyph)].spacing(6);
    if let Some(round) = target.swarm_round {
        details = details.push(text(format!("Swarm round {round}")).size(13));
    }
    let status = match proposal {
        RunProposalView::Generating(_) => "Generating the AI Agent proposal for this target…",
        RunProposalView::Authorized(_) if target.initial_probe => {
            "The saved environment probe is queued for this target."
        }
        RunProposalView::Authorized(_) => "The proposal was approved for this target.",
        RunProposalView::Executing(_) if target.initial_probe => {
            "Running the reviewed environment probe for this target…"
        }
        RunProposalView::Executing(_) => "Executing the approved commands for this target…",
        RunProposalView::Awaiting {
            items,
            directory,
            expires_at,
            ..
        } => {
            let expired = SystemTime::now() >= expires_at;
            let can_decide = runtime.can_decide_proposal(scheduler_view, ticket);
            let heading = "Review AI Agent proposal";
            let run = format!("Run {}", ticket.run());
            let time = format!(
                "{} {}",
                if expired {
                    "Review expired"
                } else {
                    "Review expires"
                },
                runtime.local_time(expires_at)
            );
            let directory_text = format!("Working directory · {directory}");
            let scope = if target.swarm_round.is_some() {
                "Approval authorizes these exact commands for the displayed target and Swarm round."
            } else {
                "Approval authorizes these exact commands on the displayed SSH target for this run."
            };
            details = details
                .push(readable(
                    Role::Heading,
                    heading,
                    text(heading).size(16).into(),
                ))
                .push(readable(
                    Role::Label,
                    &run,
                    text(run.clone()).size(12).into(),
                ))
                .push(readable(
                    Role::Label,
                    &time,
                    text(time.clone()).size(12).into(),
                ))
                .push(readable(
                    Role::Label,
                    &directory_text,
                    text(directory_text.clone())
                        .wrapping(text::Wrapping::WordOrGlyph)
                        .into(),
                ))
                .push(readable(Role::Label, scope, text(scope).size(13).into()));
            if let Some(jump) = &target.route.reference.jump {
                let route = format!("Via {}", jump.label());
                details = details.push(readable(
                    Role::Label,
                    &route,
                    text(route.clone()).size(12).into(),
                ));
            }
            for pin in &target.route.pins {
                details = details.push(readable(
                    Role::Label,
                    pin,
                    text(pin)
                        .size(12)
                        .wrapping(text::Wrapping::WordOrGlyph)
                        .into(),
                ));
            }
            for (index, item) in items.iter().enumerate() {
                let purpose = format!("{}. Target {} · {}", index + 1, item.target, item.purpose);
                let command = invocation(directory, &checked_proposal(&item.command, directory));
                details = details
                    .push(rule::horizontal(1))
                    .push(readable(
                        Role::Label,
                        &purpose,
                        text(purpose.clone())
                            .size(13)
                            .wrapping(text::Wrapping::WordOrGlyph)
                            .into(),
                    ))
                    .push(readable(
                        Role::Label,
                        "Proposed command",
                        text("Proposed command").size(12).into(),
                    ))
                    .push(readable(
                        Role::Label,
                        &item.command,
                        text(&item.command)
                            .font(Font::MONOSPACE)
                            .wrapping(text::Wrapping::WordOrGlyph)
                            .into(),
                    ))
                    .push(readable(
                        Role::Label,
                        "SSH invocation",
                        text("SSH invocation").size(12).into(),
                    ))
                    .push(readable(
                        Role::Label,
                        &command,
                        text(command.clone())
                            .font(Font::MONOSPACE)
                            .size(12)
                            .wrapping(text::Wrapping::WordOrGlyph)
                            .into(),
                    ));
            }
            let mut action = |approve, label, style| {
                let id = next();
                let message = can_decide.then(|| {
                    if approve {
                        Message::ApproveRunProposal(ticket.clone())
                    } else {
                        Message::RejectRunProposal(ticket.clone())
                    }
                });
                let node =
                    accessibility::named(Role::Button, &format!("{label}, {context}, {run}"));
                super::journal_press(
                    layout,
                    button(label)
                        .style(style)
                        .on_press_maybe(message.clone())
                        .into(),
                    id,
                    node,
                    message,
                    group,
                )
            };
            let (approve, reject) = if target.count == 1 {
                ("Approve this run", "Reject this run")
            } else {
                ("Approve target commands", "Reject target commands")
            };
            details = details.push(
                row![
                    action(
                        true,
                        approve,
                        button::primary as fn(&iced::Theme, button::Status) -> button::Style
                    ),
                    action(false, reject, button::secondary),
                ]
                .spacing(8)
                .wrap(),
            );
            return card(details.into(), group, &context);
        }
    };
    details = details.push(readable(Role::Label, status, text(status).into()));
    card(details.into(), group, &context)
}

fn card<'a>(content: Element<'a, Message>, group: NodeId, context: &str) -> Element<'a, Message> {
    native::control(
        container(content)
            .style(container::bordered_box)
            .width(Length::Fill)
            .padding(8)
            .into(),
        group,
        accessibility::named(Role::Group, context),
        None,
        |_| None,
    )
}
