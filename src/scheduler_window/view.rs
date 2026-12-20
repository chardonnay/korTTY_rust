use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use iced::widget::{
    Id, button, checkbox, column, container, pane_grid, pick_list, responsive, row, rule,
    scrollable, stack, svg, text, text_input, tooltip,
};
use iced::{Alignment, Element, Length};
use iced_runtime::accessibility::{self as native, Action, Live, NodeId, Role};
use kortty_diagram::{Direction, Scene, Theme};
use kortty_jobs::{
    BlockReason, Blocker, DependencyMode, DiagramScope, Job, JobId, RunId, RunOutcome, RunRecord,
    RunTrigger, Scheduler,
};

use super::journal_search::{JournalColumn, JournalSearchMode};
use super::{
    Confirmation, DiagramColorMode, JournalDetail, MAX_JOURNAL_RETENTION_DAYS, Message, Page,
    RemoteAction, RunProposalView, SchedulerView, SchedulerWindow, Scope, SshCommand,
    TransferReviewId, sync,
};
use crate::diagram_window::Format;
use crate::workspace::dialog_design::{
    self, accessibility,
    keyboard_table::{self, TableKey},
    table_sort::SortColumns,
};

pub(super) mod action_controls;

pub(super) fn job_disclosure<'a>(
    scope: &Id,
    node_id: u64,
    title: String,
    expanded: bool,
    badge: Option<(&'static str, bool)>,
    message: Message,
) -> Element<'a, Message> {
    let name = match badge {
        Some((label, _)) => format!("{title}, {label}"),
        None => title.clone(),
    };
    let mut node = accessibility::named(Role::Button, &name);
    node.set_expanded(expanded);
    let arrow = if expanded { "⌄" } else { "›" };
    let content = row![
        text(arrow),
        text(title),
        badge.map(|(label, active)| {
            container(text(label).size(12))
                .padding([2, 6])
                .style(move |theme: &iced::Theme| {
                    let palette = theme.extended_palette();
                    let colors = if active {
                        palette.success.strong
                    } else {
                        palette.danger.strong
                    };
                    container::Style::default()
                        .background(colors.color)
                        .color(colors.text)
                        .border(iced::border::rounded(4))
                })
        }),
    ]
    .align_y(Alignment::Center)
    .spacing(7)
    .wrap();
    accessibility::keyboard_press(
        button(content)
            .width(Length::Fill)
            .style(dialog_design::form_button)
            .on_press(message.clone())
            .into(),
        node_id,
        node,
        Id::from(format!("{scope:?}/job-section/{node_id}")),
        Some(message),
        true,
    )
}
pub(super) mod journal_details;
mod journal_links;
mod knowledge_review;
#[cfg(test)]
mod layout_tests;
pub(in crate::scheduler_window) mod review_controls;
mod run_proposal;
mod swarm_report;
mod unattended_web;
pub(super) mod web_review;

use review_controls::Heading;

const OPEN_COMPARISON: &str = "Review scheduled comparison…";
const REMOVE_COMPARISON: &str = "Remove comparison approval";

pub(super) fn journal_detail_view<'a>(
    scope: &Id,
    value: JournalDetail,
    virtual_terminal: bool,
    allowed: bool,
) -> Element<'a, Message> {
    let disabled_reason = if !allowed {
        Some("Application policy disables output capture.")
    } else if virtual_terminal {
        Some(
            "A virtual terminal combines stdout and stderr. The terminal recording contains the visible output.",
        )
    } else {
        None
    };
    let control: Element<'a, Message> = if let Some(reason) = disabled_reason {
        action_controls::Picker::JournalOutput.read_only(
            "Journal output",
            reason,
            text(reason).size(12).into(),
        )
    } else {
        let help = match value {
            JournalDetail::Off => "Keeps the run status without saving stdout and stderr.",
            JournalDetail::LimitedRedacted => "Saves a short, redacted excerpt from each stream.",
            JournalDetail::Full => "Saves redacted stdout and stderr up to the capture limit.",
        };
        column![
            action_controls::Picker::JournalOutput.bind(
                scope,
                "Journal output",
                pick_list(JournalDetail::ALL, Some(value), Message::JournalDetail)
                    .width(Length::Fill),
            ),
            text(help).size(12),
        ]
        .spacing(4)
        .into()
    };
    row![
        container(text("Journal output").size(13))
            .padding([5, 0])
            .width(170),
        control,
    ]
    .spacing(10)
    .width(Length::Fill)
    .into()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum JournalSortColumn {
    Started,
    Status,
    Job,
    SessionJournal,
    Summary,
}

impl JournalSortColumn {
    const ALL: [Self; 5] = [
        Self::Started,
        Self::Status,
        Self::Job,
        Self::SessionJournal,
        Self::Summary,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Started => "Started",
            Self::Status => "Status",
            Self::Job => "Job",
            Self::SessionJournal => "Journals",
            Self::Summary => "Summary",
        }
    }

    fn control(self) -> Control {
        match self {
            Self::Started => Control::JournalStarted,
            Self::Status => Control::JournalStatus,
            Self::Job => Control::JournalJob,
            Self::SessionJournal => Control::JournalLinked,
            Self::Summary => Control::JournalSummary,
        }
    }
}

pub(super) struct JournalSort {
    columns: SortColumns<JournalSortColumn>,
}

impl Default for JournalSort {
    fn default() -> Self {
        Self {
            columns: SortColumns::descending(JournalSortColumn::Started),
        }
    }
}

impl JournalSort {
    pub(super) fn select(&mut self, column: JournalSortColumn, additive: bool) {
        self.columns.select(column, additive);
    }

    fn header(
        &self,
        layout: &Layout,
        column: JournalSortColumn,
        shift: bool,
    ) -> Element<'static, Message> {
        let label = column.label();
        let mut node = accessibility::named(Role::Button, &format!("Sort by {label}"));
        let content = row![
            text(label)
                .size(12)
                .font(dialog_design::ui_font(iced::font::Weight::Bold)),
            self.columns
                .indicator(column, Some(&mut node))
                .map(|indicator| text(indicator).size(12)),
        ]
        .spacing(4)
        .align_y(Alignment::Center);
        let button = button(content).style(button::subtle).padding([2, 0]);
        sort_header(
            layout,
            column.control(),
            node,
            button,
            shift,
            move |shift| Message::JournalSort(column, shift),
        )
    }

    fn order(&self, rows: &mut [JournalRow<'_>]) {
        rows.sort_by(|left, right| {
            let compare = |column| match column {
                JournalSortColumn::Started => left.started_at.cmp(&right.started_at),
                JournalSortColumn::Status => compare_label(left.status, right.status),
                JournalSortColumn::Job => compare_label(left.name, right.name),
                JournalSortColumn::SessionJournal => {
                    left.session_journals.cmp(&right.session_journals)
                }
                JournalSortColumn::Summary => compare_label(&left.summary, &right.summary),
            };
            self.columns
                .compare(compare)
                .then_with(|| right.started_at.cmp(&left.started_at))
        });
    }
}

fn compare_label(left: &str, right: &str) -> std::cmp::Ordering {
    left.chars()
        .flat_map(char::to_lowercase)
        .cmp(right.chars().flat_map(char::to_lowercase))
}

pub(super) struct JournalRow<'a> {
    pub(super) id: RunId,
    started_at: SystemTime,
    started: String,
    status: &'static str,
    name: &'a str,
    session_journals: usize,
    summary: Cow<'a, str>,
    active: Option<Vec<RunProposalView<'a>>>,
}

fn agent_review<'a>(layout: &Layout, review: &'a super::agent::Review) -> Element<'a, Message> {
    use super::agent::{
        ModelState, checked_proposal, invocation,
        proposal::{MAX_SWARM_COMMAND_ROUNDS, MAX_SWARM_STREAM_BYTES},
        skill_review::Classification,
    };

    let profile = &review.approval.profile;
    let markup = review_controls::Markup::new(layout, review.instance);
    if let Some(comparison) = &review.comparison_review {
        return comparison.view(profile, &markup);
    }
    if let Some(model) = review.model.as_ref()
        && let Some(skills) = model.skills.as_ref()
        && let Some(web) = model.web.as_ref().filter(|web| web.state.active())
    {
        return web_review::view(&markup, &web.state, &skills.preview, web.revision);
    }
    let initial_probe = review
        .model
        .as_ref()
        .and_then(|model| model.prompts.first())
        .and_then(|prompt| prompt.swarm_probe_command());
    let mut details = column![
        markup.heading(
            if review.swarm_iterative() {
                "Review scheduled iterative AI Swarm requests"
            } else if review.per_firing() {
                "Review scheduled AI Agent proposal requests"
            } else if review.advisory() {
                "Review read-only AI diagnostic requests"
            } else if review.model.is_some() {
                "Review one-use SSH workflow"
            } else {
                "Review scheduled diagnostics"
            },
            Heading::Review
        ),
        markup.paragraph(format!("AI profile · {profile}"), 14),
        markup.paragraph(format!("AI destination · {}", profile.destination), 12),
        markup.code(review.command.as_str(), 14),
    ]
    .spacing(5);
    if let Some(command) = review
        .model
        .as_ref()
        .and_then(|model| model.prompts.first())
        .and_then(|prompt| prompt.transport.cli_command_review())
    {
        details = details.push(markup.code(command, 12));
    }
    if let Some(parallelism) = review.swarm_parallelism {
        details =
            details.push(markup.paragraph(format!("Target parallelism limit · {parallelism}"), 14));
    }
    if let Some(summary) = &review.dependency_summary {
        details = details.push(markup.paragraph(summary.as_str(), 13));
    }
    if review.swarm_iterative() {
        details = if let Some(probe) = initial_probe {
            details
                .push(markup.paragraph("This approval allows the fixed SSH probe to run once on each target before its first model request. The model receives the masked probe result.", 13))
                .push(markup.code(probe, 14))
                .push(markup.paragraph(format!(
                    "The probe contributes up to {MAX_SWARM_STREAM_BYTES} bytes each of masked standard output and standard error for its own target."
                ), 13))
        } else {
            details.push(markup.paragraph("Each target starts with empty SSH evidence.", 13))
        };
        details = details
            .push(markup.paragraph("Approve the exact commands for every model round in the Journal before they run.", 13))
            .push(markup.paragraph(format!(
                "Each target can use up to {MAX_SWARM_COMMAND_ROUNDS} command rounds and one final request for a conclusion. Follow-up requests use that target's command results, including up to {MAX_SWARM_STREAM_BYTES} bytes each of masked standard output and standard error per command."
            ), 13));
    }
    for target in &review.approval.targets {
        details = details.push(markup.paragraph(
            format!(
                "Target {} · {}",
                target.reference.id,
                target.reference.target.label()
            ),
            14,
        ));
        if let Some(jump) = &target.reference.jump {
            details = details.push(markup.paragraph(format!("Via {}", jump.label()), 12));
        }
        for pin in &target.pins {
            details = details.push(markup.paragraph(pin.as_str(), 12));
        }
    }
    let mut actions = row![markup.decision(
        "Discard review",
        None,
        Some(Message::DiscardAgentReview(review.instance)),
    )]
    .spacing(6);
    let approve_model_requests = |preview_ready: bool| {
        let label = if initial_probe.is_some() || review.advisory() {
            "Approve probe and model requests"
        } else {
            "Approve model requests"
        };
        let ticket = review.firing_review_ticket();
        markup.decision(
            label,
            ticket,
            ticket
                .filter(|_| preview_ready && !review.unattended_web_draft_pending())
                .map(str::to_owned)
                .map(Message::ApproveFiringRequest),
        )
    };
    let model = review.model.as_ref();
    let skills = model.and_then(|model| model.skills.as_ref());
    let classification = skills.map(|skills| &skills.classification);
    details = details.push(unattended_web::view(&markup, review));
    if let (Some(model), Some(skills), Some(Classification::Closed)) =
        (model, skills, classification)
        && matches!(model.state, ModelState::Preview)
        && !model.web_active()
        && let Some(knowledge) = &model.knowledge
    {
        if review.standing() {
            details = details.push(markup.paragraph("Approved excerpts are saved with this job. Changes to the index, its sources, or a linked Qdrant vault require a new review.", 13));
        }
        details = details.push(knowledge_review::view(
            layout,
            &markup,
            knowledge,
            &skills.preview,
        ));
    }
    if let (Some(ModelState::Preview), Some(skills), Some(Classification::Closed)) =
        (model.map(|model| &model.state), skills, classification)
    {
        if let Some(web) = model.and_then(|model| model.web.as_ref())
            && review.knowledge_ready()
            && !review.unattended_web_draft_pending()
            && review.comparison_review.is_none()
            && !review.approval.requires_fresh_web()
        {
            if web.state.included().is_some() && review.standing() {
                details = details.push(markup.paragraph("These reviewed web excerpts are saved with this job and reused for its model requests.", 13));
            }
            actions = actions.push(web_review::trigger(
                &markup,
                &web.state,
                &skills.preview,
                web.revision,
            ));
        }
        if let Some(forecast) = skills.quota.label() {
            if review.standing() {
                details = details.push(markup.paragraph(if review.advisory() {
                    "Quota forecast for all read-only target requests per firing. Actual input includes masked probe output."
                } else if review.swarm_iterative() {
                    "Quota forecast for all starting target requests per firing. Probe results and later rounds affect actual usage."
                } else {
                    "Quota forecast for all target requests per firing."
                }, 13));
            }
            details = details.push(markup.paragraph(forecast, 13));
        }
        if skills.has_classifier() && review.model_sources_ready() {
            actions = actions.push(markup.decision(
                "Review skill classification…",
                Some(&skills.preview),
                Some(Message::ReviewProposalSkills(skills.preview.clone())),
            ));
        }
    }
    if review.supports_comparison()
        && let Some(ticket) = review.firing_review_ticket()
    {
        if review.approval.comparison.is_some() {
            details =
                details.push(text("AI comparison approved for each completed firing.").size(13));
            actions = actions.push(markup.decision(
                REMOVE_COMPARISON,
                Some(ticket),
                Some(Message::CancelSwarmComparison(ticket.to_owned())),
            ));
        } else {
            actions = actions.push(markup.decision(
                OPEN_COMPARISON,
                Some(ticket),
                Some(Message::ReviewSwarmComparison(ticket.to_owned())),
            ));
        }
    }
    match (
        model.map(|model| (&model.state, model.prompts.as_slice())),
        skills,
        classification,
    ) {
        (
            Some((ModelState::Preview, _)),
            Some(skills),
            Some(Classification::Preview {
                text: preview,
                quota,
            }),
        ) => {
            details =
                details.push(markup.paragraph("Review masked skill classification request", 13));
            if let Some(forecast) = quota.label() {
                details = details.push(markup.paragraph(forecast, 13));
            }
            details = details.push(markup.code(preview.as_str(), 14));
            actions = actions
                .push(markup.decision(
                    "Back to model review",
                    Some(&skills.preview),
                    Some(Message::CancelProposalSkills(skills.preview.clone())),
                ))
                .push(
                    markup.decision(
                        "Classify skills",
                        Some(&skills.preview),
                        (!quota.loading())
                            .then(|| Message::ClassifyProposalSkills(skills.preview.clone())),
                    ),
                );
        }
        (Some((ModelState::Preview, _)), Some(skills), Some(Classification::Pending { .. })) => {
            details = details
                .push(markup.paragraph("Waiting for the reviewed skill classification…", 14));
            actions = actions.push(markup.decision(
                "Cancel classification",
                Some(&skills.preview),
                Some(Message::CancelProposalSkills(skills.preview.clone())),
            ));
        }
        (Some((ModelState::Preview, prompts)), Some(skills), _) if !review.standing() => {
            let mut preview_ready = !prompts.is_empty();
            for (target, prompt) in review.approval.targets.iter().zip(prompts) {
                if prompts.len() > 1 {
                    details = details.push(markup.paragraph(
                        format!(
                            "Model request for target {} · {}",
                            target.reference.id,
                            target.reference.target.label()
                        ),
                        14,
                    ));
                }
                match prompt.cli_review_input(false) {
                    Ok(Some(request)) => details = details.push(markup.cli_payload(&request)),
                    Ok(None) => {
                        let [system, input] = prompt.messages();
                        details = details
                            .push(markup.paragraph("System instructions", 13))
                            .push(markup.paragraph(system, 12))
                            .push(markup.paragraph("Masked request", 13))
                            .push(markup.code(input, 14));
                    }
                    Err(error) => {
                        details = details.push(markup.paragraph(error, 13));
                        preview_ready = false;
                    }
                }
            }
            actions = actions.push(
                markup.decision(
                    "Ask model for proposal",
                    Some(&skills.preview),
                    (skills.ready() && review.model_sources_ready() && preview_ready)
                        .then(|| Message::RequestAgentProposal(skills.preview.clone())),
                ),
            );
        }
        (Some((ModelState::Preview, prompts)), _, _) => {
            let show_target_instructions = prompts
                .iter()
                .any(|prompt| prompt.firing_skill_guidance().is_some() || prompt.has_memory());
            let cli = prompts
                .first()
                .is_some_and(|prompt| prompt.transport.is_cli());
            details = details.push(
                markup.paragraph(if review.advisory() {
                    "Each target runs the fixed SSH probe before its read-only model request. Only masked output from that target fills the placeholder."
                } else if review.swarm_iterative() {
                    "These model instructions and masked inputs form the starting requests."
                } else {
                    "The model receives the following instructions and masked input."
                }, 13),
            );
            if !cli
                && !show_target_instructions
                && let Some(prompt) = prompts.first()
            {
                details = details.push(markup.paragraph(prompt.firing_system(), 12));
            }
            let mut preview_ready = true;
            for (target, prompt) in review.approval.targets.iter().zip(prompts) {
                if cli {
                    details = details.push(markup.paragraph(
                        format!(
                            "CLI input for target {} · {}",
                            target.reference.id,
                            target.reference.target.label()
                        ),
                        14,
                    ));
                    match prompt.cli_review_input(true) {
                        Ok(Some(request)) => details = details.push(markup.cli_payload(&request)),
                        Ok(None) => preview_ready = false,
                        Err(error) => {
                            preview_ready = false;
                            details = details.push(markup.paragraph(error, 13));
                        }
                    }
                    continue;
                }
                let input = if show_target_instructions {
                    let instructions = match prompt.firing_skill_guidance() {
                        Some("") => "System instructions · no skill guidance",
                        Some(_) => "System instructions and reviewed skill guidance",
                        None => "System instructions",
                    };
                    details = details
                        .push(markup.paragraph(
                            format!(
                                "Model request for target {} · {}",
                                target.reference.id,
                                target.reference.target.label()
                            ),
                            14,
                        ))
                        .push(markup.paragraph(instructions, 13))
                        .push(markup.paragraph(prompt.firing_system(), 12))
                        .push(markup.paragraph(
                            if prompt.is_advisory() || prompt.swarm_probe_command().is_some() {
                                "Initial masked request template (placeholder probe result)"
                            } else if review.swarm_iterative() {
                                "Initial masked request"
                            } else {
                                "Masked request"
                            },
                            13,
                        ));
                    prompt.firing_input_preview()
                } else {
                    details = details.push(markup.paragraph(
                        format!(
                            "Masked request for target {} · {}",
                            target.reference.id,
                            target.reference.target.label()
                        ),
                        14,
                    ));
                    Ok(prompt.input.clone())
                };
                match input {
                    Ok(input) => {
                        details = details.push(markup.code(input, 14));
                    }
                    Err(error) => {
                        preview_ready = false;
                        details = details.push(markup.paragraph(error, 13));
                    }
                }
            }
            if review.per_firing() && !review.swarm_iterative() {
                details = details.push(markup.paragraph("Each firing asks the model for a new proposal per target. Review the exact commands in the Journal before allowing them to run.", 13));
            }
            actions = actions.push(approve_model_requests(preview_ready));
        }
        (Some((ModelState::Pending { .. }, _)), _, _) => {
            details =
                details.push(markup.paragraph("Waiting for the reviewed model proposal…", 14));
        }
        (Some((ModelState::Ready { items, ticket }, _)), _, _) => {
            details = details.push(markup.paragraph("These commands can change the remote systems under the listed SSH accounts. Approval is consumed before the first command starts.", 13));
            for item in items.iter() {
                let checked = checked_proposal(&item.command, &review.directory);
                details = details
                    .push(
                        markup.paragraph(format!("Target {} · {}", item.target, item.purpose), 14),
                    )
                    .push(markup.code(item.command.as_str(), 14))
                    .push(markup.code(invocation(&review.directory, &checked), 12));
            }
            actions = actions.push(markup.decision(
                "Approve one run",
                Some(ticket),
                Some(Message::ApproveProposalCommands(ticket.clone())),
            ));
        }
        (None, _, _) => {
            if let Some(question) = &review.advisory_question {
                details = details
                    .push(markup.paragraph("Each model request contains this masked question and the fixed probe output for one target.", 13))
                    .push(markup.code(question.as_str(), 14));
                actions = actions.push(approve_model_requests(true));
            } else {
                actions = actions.push(markup.decision(
                    "Approve diagnostics",
                    None,
                    Some(Message::ApproveAgent(review.instance)),
                ));
            }
        }
    }
    column![details, actions.wrap(),].spacing(6).into()
}

pub(super) struct Layout {
    pub(super) jobs: pane_grid::State<bool>,
    pub(super) journal: pane_grid::State<bool>,
    compact_journal: pane_grid::State<bool>,
    compact_review_journal: pane_grid::State<bool>,
    scope: Id,
    job_table: Id,
    job_table_scope: Id,
    job_horizontal: Id,
    job_scroll: Id,
    action_scroll: Id,
    action_form_scope: Id,
    action_form_scroll: Id,
    agent_review_nodes: RefCell<review_controls::Nodes>,
    running_web_root: Id,
    running_web_panel: Id,
    running_web_scroll: Id,
    running_web_nodes: RefCell<review_controls::Nodes>,
    form_scroll: Id,
    journal_table: Id,
    journal_table_scope: Id,
    journal_horizontal: Id,
    journal_rows: Id,
    journal_tools: Id,
    journal_actions: Id,
    journal_detail: Id,
    journal_detail_scope: Id,
    job_nodes: RefCell<BTreeMap<JobId, NodeId>>,
    journal_nodes: RefCell<BTreeMap<RunId, NodeId>>,
    journal_link_nodes: RefCell<journal_links::Nodes>,
    proposal_nodes: RefCell<run_proposal::Nodes>,
}

#[derive(Clone, Copy)]
#[repr(u64)]
enum Control {
    New = 710,
    Save,
    Delete,
    Run,
    RunSuccessors,
    Chain,
    Diagram,
    MenuStatus,
    Close,
    JobTab,
    ActionTab,
    JournalTab,
    DeleteJournal,
    JournalStarted,
    JournalStatus,
    JournalJob,
    JournalLinked,
    JournalSummary,
    JournalColumns = 746,
    JournalRetention,
    ApplyRetention,
    WebhookTargets,
    JobNameSort = 770,
    JobEnabledSort,
    JobNextRunSort,
    JobDependenciesSort,
    JobJournalUsageSort,
}

pub(crate) struct ConfirmationFocus {
    id: u64,
    origin: Control,
}

impl Control {
    fn focus(self, layout: &Layout) -> Id {
        Id::from(format!("{:?}/control/{}", layout.scope, self as u64))
    }

    fn button<'a>(
        self,
        layout: &Layout,
        label: &str,
        content: Element<'a, Message>,
        message: Option<Message>,
    ) -> Element<'a, Message> {
        accessibility::keyboard_press(
            content,
            self as u64,
            accessibility::named(Role::Button, label),
            self.focus(layout),
            message,
            true,
        )
    }
}

const PAGE_TABS: NodeId = NodeId(730);
const JOB_STATUS: NodeId = NodeId(731);
const JOB_DRAFT_STATUS: NodeId = NodeId(732);
const JOB_LIST: NodeId = NodeId(733);
const JOB_POLICY_STATUS: NodeId = NodeId(734);
const JOB_WEB_STATUS: NodeId = NodeId(735);
const JOB_WEB_ROUND_STATUS: NodeId = NodeId(736);
const JOURNAL_LIST: NodeId = NodeId(740);
const JOURNAL_SEARCH: u64 = 741;
const JOURNAL_SEARCH_MODE: NodeId = NodeId(742);
const JOURNAL_SEARCH_MODE_POPUP: NodeId = NodeId(743);
// The picker allocates fresh consecutive option IDs every time it opens.
const JOURNAL_SEARCH_MODE_OPTIONS: NodeId = NodeId(1 << 49);
const JOURNAL_RETENTION_INVALID: NodeId = NodeId(750);
const JOURNAL_RETENTION_ERROR: NodeId = NodeId(751);
const JOURNAL_SEARCH_COLUMNS: u64 = 760;
const JOURNAL_ROW_REVEAL_MARGIN: f32 = 9.0;

pub(super) fn polite_status<'a, Message: 'a>(id: NodeId, value: &str) -> Element<'a, Message> {
    let mut node = accessibility::named(Role::Label, value);
    node.set_live(Live::Polite);
    native::control(
        text(value.to_owned()).size(13).into(),
        id,
        node,
        None,
        |_| None,
    )
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            jobs: split(pane_grid::Axis::Vertical, 0.27),
            journal: split(
                pane_grid::Axis::Horizontal,
                f32::from(super::DEFAULT_JOURNAL_DIVIDER) / 1000.0,
            ),
            compact_journal: split(pane_grid::Axis::Horizontal, 0.72),
            compact_review_journal: split(pane_grid::Axis::Horizontal, 0.40),
            scope: Id::unique(),
            job_table: Id::unique(),
            job_table_scope: Id::unique(),
            job_horizontal: Id::unique(),
            job_scroll: Id::unique(),
            action_scroll: Id::unique(),
            action_form_scope: Id::unique(),
            action_form_scroll: Id::unique(),
            agent_review_nodes: RefCell::default(),
            running_web_root: Id::unique(),
            running_web_panel: Id::unique(),
            running_web_scroll: Id::unique(),
            running_web_nodes: RefCell::default(),
            form_scroll: Id::unique(),
            journal_table: Id::unique(),
            journal_table_scope: Id::unique(),
            journal_horizontal: Id::unique(),
            journal_rows: Id::unique(),
            journal_tools: Id::unique(),
            journal_actions: Id::unique(),
            journal_detail: Id::unique(),
            journal_detail_scope: Id::unique(),
            job_nodes: RefCell::default(),
            journal_nodes: RefCell::default(),
            journal_link_nodes: RefCell::default(),
            proposal_nodes: RefCell::default(),
        }
    }
}

fn split(axis: pane_grid::Axis, ratio: f32) -> pane_grid::State<bool> {
    let (mut state, first) = pane_grid::State::new(true);
    if let Some((_, divider)) = state.split(axis, first, false) {
        state.resize(divider, ratio);
    }
    state
}

pub(super) struct DiagramView {
    pub scope: Scope,
    horizontal: Option<bool>,
    color: Option<DiagramColorMode>,
    system_dark: bool,
    pub(super) theme: Theme,
    scale: f32,
    pub(super) preview: Option<DiagramPreview>,
    pub(super) path: String,
    error: Option<String>,
}

pub(super) struct DiagramPreview {
    pub(super) scene: Arc<Scene>,
    pub(super) mermaid: String,
    handle: svg::Handle,
}

impl Default for DiagramView {
    fn default() -> Self {
        Self {
            scope: Scope::All,
            horizontal: None,
            color: None,
            system_dark: true,
            theme: Theme::Dark,
            scale: 1.0,
            preview: None,
            path: String::new(),
            error: None,
        }
    }
}

impl DiagramView {
    pub(super) fn preferences(&self) -> (Option<bool>, Option<DiagramColorMode>) {
        (self.horizontal, self.color)
    }

    pub(super) fn apply_preferences(
        &mut self,
        horizontal: Option<bool>,
        color: Option<DiagramColorMode>,
        system_dark: bool,
    ) -> bool {
        let direction = self.direction();
        let theme = self.theme;
        self.horizontal = horizontal;
        self.color = color;
        self.system_dark = system_dark;
        self.theme = match color.unwrap_or(DiagramColorMode::Dark) {
            DiagramColorMode::Auto if !system_dark => Theme::Light,
            DiagramColorMode::Light => Theme::Light,
            DiagramColorMode::Auto | DiagramColorMode::Dark => Theme::Dark,
        };
        self.direction() != direction || self.theme != theme
    }

    fn direction(&self) -> Direction {
        if self.horizontal == Some(true) {
            Direction::LeftToRight
        } else {
            Direction::TopToBottom
        }
    }

    pub fn refresh(&mut self, scheduler: &Scheduler<SshCommand>, selected: Option<&JobId>) {
        let scope = match self.scope {
            Scope::All => DiagramScope::All,
            Scope::Connected => DiagramScope::Connected,
            Scope::Selected => selected.map_or(DiagramScope::Connected, DiagramScope::Neighborhood),
        };
        self.preview = None;
        self.error = None;
        match scheduler.diagram(self.direction(), scope) {
            Ok(diagram) if !diagram.nodes().is_empty() => {
                let scene = Arc::new(diagram.layout());
                self.preview = Some(DiagramPreview {
                    handle: svg::Handle::from_memory(scene.to_svg(self.theme).into_bytes()),
                    scene,
                    mermaid: diagram.to_styled_mermaid(self.theme),
                });
            }
            Ok(_) => {}
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    pub fn zoom(&mut self, factor: f32) {
        self.scale = if factor == 0.0 {
            1.0
        } else {
            (self.scale * factor).clamp(0.25, 2.0)
        };
    }

    pub fn toggle_direction(&mut self) {
        self.horizontal = Some(self.horizontal != Some(true));
    }

    pub fn toggle_theme(&mut self) {
        let color = match self.color.unwrap_or(DiagramColorMode::Dark) {
            DiagramColorMode::Auto => DiagramColorMode::Dark,
            DiagramColorMode::Dark => DiagramColorMode::Light,
            DiagramColorMode::Light => DiagramColorMode::Auto,
        };
        self.apply_preferences(self.horizontal, Some(color), self.system_dark);
    }

    fn view(&self) -> Element<'_, Message> {
        let mut controls = row![].spacing(6).align_y(Alignment::Center);
        for (scope, label) in [
            (Scope::All, "All jobs"),
            (Scope::Connected, "Connected"),
            (Scope::Selected, "Selected job"),
        ] {
            controls = controls.push(
                button(label)
                    .style(if self.scope == scope {
                        button::primary
                    } else {
                        button::secondary
                    })
                    .on_press(Message::DiagramScope(scope)),
            );
        }
        controls = controls.extend([
            button(match self.direction() {
                Direction::TopToBottom => "Vertical",
                Direction::LeftToRight => "Horizontal",
            })
            .on_press(Message::DiagramDirection)
            .into(),
            button(match self.color.unwrap_or(DiagramColorMode::Dark) {
                DiagramColorMode::Auto => "Auto",
                DiagramColorMode::Dark => "Dark",
                DiagramColorMode::Light => "Light",
            })
            .on_press(Message::DiagramTheme)
            .into(),
            button("−").on_press(Message::Zoom(0.8)).into(),
            button(text(format!("{:.0}%", self.scale * 100.0)))
                .on_press(Message::Zoom(0.0))
                .into(),
            button("+").on_press(Message::Zoom(1.25)).into(),
            button("Copy Mermaid")
                .on_press_maybe(self.preview.is_some().then_some(Message::DiagramCopy))
                .into(),
        ]);
        let contents: Element<'_, Message> = if let Some(preview) = &self.preview {
            let bounds = preview.scene.bounds();
            let width = bounds.width as f32;
            let height = bounds.height as f32;
            let scale = self.scale.min(4096.0 / width.max(height));
            scrollable(
                svg(preview.handle.clone())
                    .width(width * scale)
                    .height(height * scale),
            )
            .direction(scrollable::Direction::Both {
                vertical: scrollable::Scrollbar::new(),
                horizontal: scrollable::Scrollbar::new(),
            })
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        } else {
            text(self.error.as_deref().unwrap_or("No jobs in this diagram")).into()
        };
        let mut panel = column![
            controls,
            text("Solid arrows run a chain. Dashed arrows are conditions.").size(13),
            contents
        ]
        .spacing(8);
        if self.preview.is_some() {
            let valid = !self.path.trim().is_empty();
            panel = panel.push(
                row![
                    text_input("Absolute export path", &self.path).on_input(Message::DiagramPath),
                    button("Save SVG")
                        .on_press_maybe(valid.then_some(Message::DiagramExport(Format::Svg))),
                    button("Save PNG")
                        .on_press_maybe(valid.then_some(Message::DiagramExport(Format::Png))),
                ]
                .spacing(6),
            );
        }
        panel.height(Length::Fill).into()
    }
}

impl SchedulerView {
    pub(crate) fn focus_journal_retention<Message: Send + 'static>(
        &self,
        surface: iced::window::Id,
    ) -> iced::Task<Message> {
        Self::focus_node(surface, NodeId(Control::JournalRetention as u64))
    }

    pub(super) fn focus_journal_interchange<Message: Send + 'static>(
        &self,
        surface: iced::window::Id,
        control: super::journal_retention_java::Control,
        only_if_vacant: bool,
    ) -> iced::Task<Message> {
        if only_if_vacant {
            dialog_design::focus::restore_if_vacant(
                self.layout.scope.clone(),
                control.widget_id(&self.layout.scope),
                Arc::new(std::sync::atomic::AtomicBool::new(true)),
            )
            .chain(dialog_design::scroll::reveal_focused(
                self.layout.scope.clone(),
                self.layout.journal_tools.clone(),
            ))
        } else {
            Self::focus_node(surface, NodeId(control as u64))
        }
    }

    pub(crate) fn confirmation_focus(&self) -> Option<ConfirmationFocus> {
        let origin = match self.confirm.as_ref()? {
            Confirmation::Close => Control::Close,
            Confirmation::Run(_, false, _) => Control::Run,
            Confirmation::Run(_, true, _) | Confirmation::SyncCascade(..) => Control::RunSuccessors,
            Confirmation::Delete(..) => Control::Delete,
            Confirmation::SwitchChain(..) => Control::Chain,
            Confirmation::DeleteRecord(_) => Control::DeleteJournal,
        };
        Some(ConfirmationFocus {
            id: self.confirmation_id,
            origin,
        })
    }

    pub(crate) fn focus_confirmation<Message: Send + 'static>(
        &self,
        surface: iced::window::Id,
    ) -> iced::Task<Message> {
        if self.confirm.is_none() {
            return iced::Task::none();
        }
        Self::focus_node(surface, NodeId(self.confirmation_id + 2))
    }

    pub(crate) fn focus_close_control<Message: Send + 'static>(
        &self,
        surface: iced::window::Id,
    ) -> iced::Task<Message> {
        Self::focus_node(surface, NodeId(Control::Close as u64))
    }

    pub(crate) fn focus_after_confirmation<Message: Send + 'static>(
        &self,
        surface: iced::window::Id,
        runtime: &SchedulerWindow,
        before: Option<ConfirmationFocus>,
    ) -> iced::Task<Message> {
        self.focus_after_confirmation_target(runtime, before)
            .map_or_else(iced::Task::none, |target| Self::focus_node(surface, target))
    }

    fn focus_after_confirmation_target(
        &self,
        runtime: &SchedulerWindow,
        before: Option<ConfirmationFocus>,
    ) -> Option<NodeId> {
        if self.confirm.is_some() {
            return before
                .is_none_or(|before| before.id != self.confirmation_id)
                .then_some(NodeId(self.confirmation_id + 2));
        }
        let origin = match before?.origin {
            Control::Run | Control::RunSuccessors if !runtime.can_request_run(self) => {
                Control::JobTab
            }
            Control::Delete | Control::Chain
                if !runtime.can_edit() || runtime.selected_job(self).is_none() =>
            {
                Control::New
            }
            Control::DeleteJournal if !runtime.can_edit() || self.marked_records.is_empty() => {
                Control::JournalTab
            }
            control => control,
        };
        Some(NodeId(origin as u64))
    }

    fn focus_node<Message: Send + 'static>(
        surface: iced::window::Id,
        target_node: NodeId,
    ) -> iced::Task<Message> {
        iced_runtime::task::effect(iced_runtime::Action::Window(
            iced_runtime::window::Action::Accessibility(
                surface,
                native::ActionRequest {
                    target_tree: native::TreeId::ROOT,
                    target_node,
                    action: Action::Focus,
                    data: None,
                },
            ),
        ))
    }

    fn review_widget(&self, part: &str) -> Id {
        Id::from(format!("scheduler-review-{}-{part}", self.confirmation_id))
    }

    fn job_row_id(&self, id: &JobId) -> Id {
        Id::from(format!("{:?}/job/{}", self.layout.scope, id.as_str()))
    }

    fn journal_row_id(&self, id: RunId) -> Id {
        Id::from(format!("{:?}/journal/{id}", self.layout.scope))
    }

    pub(crate) fn reveal_selected_journal<Message: Send + 'static>(&self) -> iced::Task<Message> {
        if let Some(id) = self.selected_run.filter(|_| self.page == Page::Journal) {
            dialog_design::scroll::reveal_row_with_margin(
                self.layout.journal_rows.clone(),
                self.journal_row_id(id),
                JOURNAL_ROW_REVEAL_MARGIN,
            )
        } else {
            iced::Task::none()
        }
    }

    pub(crate) fn focus_active_journal_review<Message: Send + 'static>(
        &self,
        runtime: &SchedulerWindow,
        run: RunId,
    ) -> iced::Task<Message> {
        if self.selected_run == Some(run) && self.journal_active_visible(runtime, run) {
            run_proposal::focus_review(&self.layout, run)
        } else {
            iced::Task::none()
        }
    }

    pub(crate) fn reveal_selected_job<Message: Send + 'static>(&self) -> iced::Task<Message> {
        self.draft.id.as_ref().map_or_else(iced::Task::none, |id| {
            dialog_design::scroll::reveal_row(self.layout.job_scroll.clone(), self.job_row_id(id))
        })
    }

    pub(crate) fn focus_target_picker_opener<Message: Send + 'static>(
        &self,
        runtime: &SchedulerWindow,
    ) -> iced::Task<Message> {
        use iced::advanced::widget::operation::{focusable, scope};

        if self.page != Page::Job
            || !self.draft.can_choose_saved_targets()
            || !runtime.can_open_target_picker()
        {
            return iced::Task::none();
        }
        iced_runtime::task::effect(iced_runtime::Action::widget(scope(
            self.layout.scope.clone(),
            focusable::focus(super::target_picker::opener_id()),
        )))
        .chain(dialog_design::scroll::reveal_focused(
            self.layout.scope.clone(),
            self.layout.form_scroll.clone(),
        ))
    }

    pub(crate) fn focus_directory_picker_opener<Message: Send + 'static>(
        &self,
        field: super::DirectoryField,
    ) -> iced::Task<Message> {
        self.focus_form(
            field.page(),
            field.browse_control().0.focus(&self.layout.scope),
        )
    }

    pub(crate) fn traverse<Message: Send + 'static>(&self, backwards: bool) -> iced::Task<Message> {
        self.traverse_with_scope(backwards, &self.layout.scope)
    }

    pub(crate) fn traverse_running_web<Message: Send + 'static>(
        &self,
        backwards: bool,
    ) -> iced::Task<Message> {
        self.traverse_with_scope(backwards, &self.layout.running_web_root)
            .chain(dialog_design::scroll::reveal_focused(
                self.layout.running_web_panel.clone(),
                self.layout.running_web_scroll.clone(),
            ))
    }

    fn traverse_with_scope<Message: Send + 'static>(
        &self,
        backwards: bool,
        root: &Id,
    ) -> iced::Task<Message> {
        use iced::advanced::widget::operation::{focusable, scope};
        if self.confirm.is_some()
            || self.directory_browser.is_some()
            || self.ownership_review.is_some()
        {
            return iced::Task::none();
        }
        let traversal = if backwards {
            iced_runtime::Action::widget(scope(root.clone(), focusable::focus_previous()))
        } else {
            iced_runtime::Action::widget(scope(root.clone(), focusable::focus_next()))
        };
        iced_runtime::task::effect(traversal)
            .chain(dialog_design::scroll::reveal_focused_in_table(
                self.layout.job_table_scope.clone(),
                self.layout.job_horizontal.clone(),
            ))
            .chain(dialog_design::scroll::reveal_focused(
                self.layout.scope.clone(),
                self.layout.action_scroll.clone(),
            ))
            .chain(dialog_design::scroll::reveal_focused(
                self.layout.action_form_scope.clone(),
                self.layout.action_form_scroll.clone(),
            ))
            .chain(dialog_design::scroll::reveal_focused(
                self.layout.scope.clone(),
                self.layout.form_scroll.clone(),
            ))
            .chain(dialog_design::scroll::reveal_focused(
                self.layout.scope.clone(),
                self.layout.journal_tools.clone(),
            ))
            .chain(dialog_design::scroll::reveal_focused(
                self.layout.scope.clone(),
                self.layout.journal_actions.clone(),
            ))
            .chain(dialog_design::scroll::reveal_focused_in_table(
                self.layout.journal_table_scope.clone(),
                self.layout.journal_horizontal.clone(),
            ))
            .chain(dialog_design::scroll::reveal_focused(
                self.layout.journal_table_scope.clone(),
                self.layout.journal_rows.clone(),
            ))
            .chain(dialog_design::scroll::reveal_focused(
                self.layout.journal_detail_scope.clone(),
                self.layout.journal_detail.clone(),
            ))
    }

    pub(crate) fn focus_agent_review<Message: Send + 'static>(&self) -> iced::Task<Message> {
        self.agent_review_instance()
            .map_or_else(iced::Task::none, |instance| {
                let heading = if self.swarm_comparison_review_ticket().is_some() {
                    Heading::Comparison
                } else {
                    Heading::Review
                };
                self.focus_action_form(heading.focus(&self.layout, instance))
            })
    }

    pub(crate) fn focus_swarm_comparison_trigger<Message: Send + 'static>(
        &self,
    ) -> iced::Task<Message> {
        let Some(review) = &self.agent_review else {
            return iced::Task::none();
        };
        let Some(ticket) = review.firing_review_ticket() else {
            return iced::Task::none();
        };
        let label = if review.approval.comparison.is_some() {
            REMOVE_COMPARISON
        } else {
            OPEN_COMPARISON
        };
        let markup = review_controls::Markup::new(&self.layout, review.instance);
        self.focus_action_form(markup.decision_focus(label, ticket))
    }

    pub(crate) fn focus_agent_review_trigger<Message: Send + 'static>(
        &self,
    ) -> iced::Task<Message> {
        self.focus_action_form(action_controls::Control::ReviewAi.focus(&self.layout.scope))
    }

    pub(crate) fn transfer_review_id(&self) -> Option<TransferReviewId> {
        if self.page != Page::Action
            || self.agent_review.is_some()
            || self.confirm.is_some()
            || self.directory_browser.is_some()
            || self.ownership_review.is_some()
            || self.hosted_close.is_some()
        {
            return None;
        }
        self.privileged_review
            .ticket()
            .map(|ticket| TransferReviewId::Privileged(ticket.to_owned()))
            .or_else(|| {
                self.sync_review
                    .ticket()
                    .map(|ticket| TransferReviewId::Folder(ticket.to_owned()))
            })
    }

    pub(crate) fn focus_transfer_review<Message: Send + 'static>(&self) -> iced::Task<Message> {
        self.focus_action_form(
            action_controls::Control::CancelTransferReview.focus(&self.layout.scope),
        )
    }

    pub(crate) fn focus_after_transfer_review<Message: Send + 'static>(
        &self,
        previous: Option<TransferReviewId>,
    ) -> iced::Task<Message> {
        if previous.is_none() || self.transfer_review_id().is_some() {
            return iced::Task::none();
        }
        self.focus_action_form(Control::ActionTab.focus(&self.layout))
            .chain(self.focus_action_form(
                action_controls::Control::ReviewPrivilegedTransfer.focus(&self.layout.scope),
            ))
    }

    pub(super) fn focus_local_path_picker(
        &self,
        request: super::local_path::Request,
    ) -> iced::Task<Message> {
        self.focus_action_form(request.focus(&self.layout.scope))
    }

    pub(super) fn focus_notification_control(
        &self,
        control: super::notifications::Control<'_>,
    ) -> iced::Task<Message> {
        self.focus_form(Page::Job, control.focus(&self.layout.scope))
    }

    fn focus_action_form<Message: Send + 'static>(&self, widget: Id) -> iced::Task<Message> {
        self.focus_form(Page::Action, widget)
    }

    fn focus_form<Message: Send + 'static>(&self, page: Page, widget: Id) -> iced::Task<Message> {
        use iced::advanced::widget::operation::{focusable, scope};

        if self.page != page || self.confirm.is_some() || self.hosted_close.is_some() {
            return iced::Task::none();
        }
        let (scroll_scope, viewport) = match page {
            Page::Job => (&self.layout.scope, &self.layout.form_scroll),
            Page::Action => (
                &self.layout.action_form_scope,
                &self.layout.action_form_scroll,
            ),
            Page::Journal | Page::Diagram => return iced::Task::none(),
        };
        iced_runtime::task::effect(iced_runtime::Action::widget(scope(
            self.layout.scope.clone(),
            focusable::focus(widget),
        )))
        .chain(dialog_design::scroll::reveal_focused(
            scroll_scope.clone(),
            viewport.clone(),
        ))
    }

    /// Renders the scheduler as native Iced controls.
    pub(crate) fn view<'a>(
        &'a self,
        runtime: &'a SchedulerWindow,
        menu_status_visible: bool,
        privileged_allowed: bool,
        session_journal_root: Option<&Path>,
        swarm_chat_allowed: bool,
        summary_profiles: Vec<super::AutomationSummaryProvider>,
    ) -> Element<'a, Message> {
        if let Some(confirm) = &self.confirm {
            return self.confirm_view(runtime, confirm);
        }
        if let Some(review) = &self.ownership_review {
            return review.view();
        }
        let contents = pane_grid(&self.layout.jobs, |_, first, _| {
            pane_grid::Content::new(if *first {
                self.jobs_view(runtime, menu_status_visible, session_journal_root)
            } else {
                self.details_view(
                    runtime,
                    privileged_allowed,
                    session_journal_root,
                    swarm_chat_allowed,
                    summary_profiles.clone(),
                )
            })
        })
        .spacing(8)
        .min_size(168)
        .on_resize(6, Message::ResizeJobs);
        let body = column![
            container(text("Scheduled background automation").size(14))
                .padding([10, 12])
                .width(Length::Fill)
                .style(dialog_design::header),
            container(contents).padding([10, 12]).height(Length::Fill),
            row![
                iced::widget::space::horizontal(),
                Control::Close.button(
                    &self.layout,
                    "Close",
                    dialog_design::secondary_action("Close")
                        .width(70)
                        .on_press(Message::Close)
                        .into(),
                    Some(Message::Close),
                ),
            ]
            .padding([8, 12]),
        ]
        .height(Length::Fill);
        let transfer_review = self.transfer_review_id();
        let editor = dialog_design::on_key_press(
            container(body).id(self.layout.scope.clone()).into(),
            move |key, modifiers| {
                use iced::keyboard::{Key, key::Named};
                match key {
                    Key::Named(Named::Escape) if modifiers.is_empty() => transfer_review
                        .clone()
                        .map(|review| Message::TransferReviewDecision(review, false)),
                    Key::Named(Named::Tab)
                        if !modifiers.control() && !modifiers.logo() && !modifiers.alt() =>
                    {
                        Some(Message::Traverse(modifiers.shift()))
                    }
                    _ => None,
                }
            },
        );
        self.dependencies.modal(
            editor,
            &self.layout.scope,
            runtime.scheduler.graph(),
            &self.draft,
            self.modifiers,
            self.permissions_help.then(|| self.permissions_help_view()),
        )
    }

    pub(super) fn form_scope(&self) -> &Id {
        &self.layout.scope
    }

    pub(crate) fn reveal_dependency(
        &self,
        list: super::dependencies::List,
    ) -> iced::Task<crate::workspace::Message> {
        self.dependencies.reveal(&self.layout.scope, list)
    }

    pub(crate) fn reveal_fixed_time(&self) -> iced::Task<crate::workspace::Message> {
        super::time_controls::reveal_fixed_time(
            &self.layout.scope,
            self.draft.selected_fixed_time(),
        )
    }

    fn permissions_help_view(&self) -> Element<'static, Message> {
        let close = Message::PermissionsHelp(false);
        let ordinary = self.draft.sudo == super::SudoMode::Disabled;
        let examples = if ordinary {
            "u+rw,o-w, g=rx, a+rX, u+s"
        } else {
            "u+rw,o-w, g=rx, a+rX"
        };
        let requirement = if ordinary {
            "Symbolic changes require lsetstat support on the SSH server."
        } else {
            "Privileged chmod accepts ordinary read, write and execute bits through the reviewed helper."
        };
        let details = column![
            text("Octal values").size(14),
            text("644, 755, 0640").size(14),
            text("Symbolic chmod clauses").size(14),
            text(examples).size(14),
            text("Include u, g, o or a in each clause. Separate clauses with commas.")
                .size(14)
                .width(Length::Fill),
            text(requirement).size(13).width(Length::Fill),
        ]
        .spacing(7);
        let button = accessibility::press_in(
            button("OK").on_press(close.clone()).into(),
            893,
            accessibility::named(Role::Button, "OK"),
            None,
            Some(close),
            Some(NodeId(892)),
        );
        let mut node = accessibility::named(Role::Dialog, "Permissions");
        node.set_modal();
        native::control(
            container(
                column![
                    text("Permissions").size(18),
                    row![
                        text("ⓘ").size(34).style(|theme: &iced::Theme| text::Style {
                            color: Some(theme.palette().primary),
                        }),
                        scrollable(details)
                            .height(Length::Shrink)
                            .width(Length::Fill),
                    ]
                    .spacing(12),
                    row![
                        iced::widget::space::horizontal().width(Length::Fill),
                        button
                    ],
                ]
                .spacing(13),
            )
            .padding(16)
            .width(425)
            .style(|theme| {
                container::Style::default()
                    .background(theme.palette().background)
                    .border(
                        iced::Border::default()
                            .rounded(6)
                            .width(1)
                            .color(dialog_design::form_outline(theme)),
                    )
                    .shadow(iced::Shadow {
                        color: iced::Color::BLACK.scale_alpha(0.55),
                        offset: iced::Vector::new(0.0, 4.0),
                        blur_radius: 18.0,
                    })
            })
            .into(),
            NodeId(892),
            node,
            None,
            |_| None,
        )
    }

    fn jobs_view<'a>(
        &'a self,
        runtime: &'a SchedulerWindow,
        menu_status_visible: bool,
        session_journal_root: Option<&Path>,
    ) -> Element<'a, Message> {
        let journal_root = session_journal_root.map(Path::to_path_buf);
        container(responsive(move |size| {
            self.jobs_panel(runtime, menu_status_visible, journal_root.as_deref(), size)
        }))
        .padding(8)
        .height(Length::Fill)
        .into()
    }

    fn jobs_panel<'a>(
        &'a self,
        runtime: &'a SchedulerWindow,
        menu_status_visible: bool,
        session_journal_root: Option<&Path>,
        available: iced::Size,
    ) -> Element<'a, Message> {
        let graph = runtime.scheduler.graph();
        let mut job_nodes = self.layout.job_nodes.borrow_mut();
        job_nodes.retain(|id, _| graph.job(id).is_some());
        let journal_stats =
            session_journal_root.and_then(|root| runtime.journal_stats.result(root));
        let mut rows = graph
            .jobs()
            .iter()
            .map(|job| {
                let next = if runtime.scheduler.is_running(job.id()) {
                    "Running".to_owned()
                } else {
                    runtime
                        .scheduler
                        .scheduled_at(job.id())
                        .map_or_else(String::new, |time| runtime.local_time(time))
                };
                let mut dependencies = job
                    .dependencies()
                    .iter()
                    .map(|id| graph.job(id).map_or(id.as_str(), |job| job.name()))
                    .collect::<Vec<_>>()
                    .join(", ");
                if !dependencies.is_empty() {
                    dependencies.insert_str(
                        0,
                        match job.mode() {
                            DependencyMode::Gate => "🔒 ",
                            DependencyMode::Chain => "⛓ ",
                        },
                    );
                }
                let journal_tokens = journal_stats
                    .and_then(|result| result.as_ref().ok())
                    .map_or_else(String::new, |report| {
                        report.cell(
                            job.id(),
                            job.action()
                                .automation_journal
                                .as_ref()
                                .is_some_and(|options| options.enabled),
                        )
                    });
                (
                    job,
                    [
                        Cow::Borrowed(job.name()),
                        Cow::Borrowed(if job.enabled() { "true" } else { "false" }),
                        Cow::Owned(next),
                        Cow::Owned(dependencies),
                        Cow::Owned(journal_tokens),
                    ],
                )
            })
            .collect::<Vec<_>>();
        self.job_sort.order(&mut rows);
        let job_ids = rows.iter().map(|(job, _)| job.id()).collect::<Vec<_>>();
        let table_width = available.width.max(MIN_JOB_TABLE_WIDTH);
        let widths = job_column_widths(table_width, rows.iter().map(|(_, cells)| cells));
        let mut entries = column![].spacing(1);
        for (job, cells) in rows {
            let selected = self.draft.id.as_ref() == Some(job.id());
            let mut description = if job.enabled() { "Enabled" } else { "Disabled" }.to_owned();
            for (label, value) in JOB_COLUMN_HEADINGS[2..].iter().zip(&cells[2..]) {
                if !value.is_empty() {
                    description.push_str(&format!(". {label}: {value}"));
                }
            }
            let mut node = accessibility::named(Role::ListBoxOption, job.name());
            node.set_selected(selected);
            node.set_description(description);
            static NEXT_JOB_NODE: AtomicU64 = AtomicU64::new(1 << 46);
            let id = job_nodes
                .entry(job.id().clone())
                .or_insert_with(|| NodeId(NEXT_JOB_NODE.fetch_add(1, Ordering::Relaxed)));
            let select = Message::Select(job.id().clone());
            entries = entries.push(accessibility::press_in(
                container(
                    button(job_row(cells, widths))
                        .style(table_row_style(selected))
                        .width(Length::Fill)
                        .padding(0)
                        .clip(true)
                        .on_press(select.clone()),
                )
                .id(self.job_row_id(job.id()))
                .into(),
                id.0,
                node,
                None,
                Some(select),
                Some(JOB_LIST),
            ));
        }
        let body = scrollable(entries)
            .id(self.layout.job_scroll.clone())
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::new().width(8).scroller_width(8),
            ))
            .height(Length::Fill)
            .width(Length::Fill);
        let body: Element<'_, Message> = if graph.jobs().is_empty() {
            stack![
                body,
                container(text("No scheduled jobs").size(13))
                    .width(available.width)
                    .height(Length::Fill)
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center),
            ]
            .into()
        } else {
            body.into()
        };
        let header = job_cells(
            JobSortColumn::ALL.map(|column| {
                self.job_sort
                    .header(&self.layout, column, self.modifiers.shift())
            }),
            widths,
            true,
        );
        let table = keyboard_table::view_with_id(
            container(
                scrollable(
                    column![
                        container(header).style(dialog_design::header),
                        rule::horizontal(1).style(job_table_rule),
                        body,
                    ]
                    .height(Length::Fill)
                    .width(table_width),
                )
                .id(self.layout.job_horizontal.clone())
                .direction(scrollable::Direction::Horizontal(
                    scrollable::Scrollbar::new()
                        .width(8)
                        .scroller_width(8)
                        .spacing(3),
                ))
                .height(Length::Fill)
                .width(Length::Fill),
            )
            .style(|theme| {
                iced::widget::container::Style::default().border(
                    iced::Border::default()
                        .width(1)
                        .color(dialog_design::form_outline(theme)),
                )
            })
            .height(Length::Fill)
            .width(Length::Fill)
            .into(),
            self.layout.job_table.clone(),
            move |key, modifiers, _repeat| {
                use iced::keyboard::{Key, key::Named};
                if !modifiers.is_empty() {
                    return TableKey::Ignored;
                }
                let Key::Named(
                    key @ (Named::ArrowUp | Named::ArrowDown | Named::Home | Named::End),
                ) = key
                else {
                    return TableKey::Ignored;
                };
                let current = job_ids
                    .iter()
                    .position(|id| self.draft.id.as_ref() == Some(*id));
                let index = match key {
                    Named::Home => 0,
                    Named::End => job_ids.len().saturating_sub(1),
                    Named::ArrowUp => current.unwrap_or(1).saturating_sub(1),
                    _ => {
                        current.map_or(0, |index| (index + 1).min(job_ids.len().saturating_sub(1)))
                    }
                };
                TableKey::Handled(job_ids.get(index).map(|&id| Message::Select(id.clone())))
            },
        );
        let mut job_list = accessibility::named(Role::ListBox, "Scheduled jobs");
        job_list.add_action(Action::Focus);
        let table = native::control(
            container(table)
                .id(self.layout.job_table_scope.clone())
                .into(),
            JOB_LIST,
            job_list,
            Some(self.layout.job_table.clone()),
            |_| None,
        );
        let selected = runtime.selected_job(self);
        let runnable = runtime.can_request_run(self);
        let action =
            |control: Control, symbol: &str, label: &'static str, message: Option<Message>| {
                control.button(
                    &self.layout,
                    label,
                    container(
                        button(
                            row![
                                text(symbol.to_owned()).size(14),
                                text(label).size(13).wrapping(text::Wrapping::WordOrGlyph),
                            ]
                            .align_y(Alignment::Center)
                            .spacing(6),
                        )
                        .style(dialog_design::secondary_button)
                        .padding([7, 9])
                        .on_press_maybe(message.clone()),
                    )
                    .max_width(available.width)
                    .into(),
                    message,
                )
            };
        let toolbar = column![
            row![
                action(Control::New, "➕", "New", Some(Message::New)),
                action(
                    Control::Save,
                    "✓",
                    "Save",
                    runtime.can_edit().then_some(Message::Save)
                ),
                action(
                    Control::Delete,
                    "✕",
                    "Delete",
                    (runtime.can_edit() && selected.is_some()).then_some(Message::Delete)
                ),
            ]
            .spacing(6)
            .wrap(),
            row![
                action(
                    Control::Run,
                    "▶",
                    "Run now",
                    runnable.then_some(Message::Run(false))
                ),
                action(
                    Control::RunSuccessors,
                    "⏩",
                    "Run with successors",
                    runnable.then_some(Message::Run(true))
                ),
            ]
            .spacing(6)
            .wrap(),
            row![
                action(
                    Control::Chain,
                    "⏻",
                    if selected.is_some_and(|job| job.enabled()) {
                        "Disable chain"
                    } else {
                        "Enable chain"
                    },
                    (runtime.can_edit() && selected.is_some()).then_some(Message::SwitchChain)
                ),
                action(
                    Control::Diagram,
                    "🔀",
                    "Dependency diagram",
                    Some(Message::Page(Page::Diagram))
                ),
            ]
            .spacing(6)
            .wrap(),
            row![action(
                Control::WebhookTargets,
                "🔔",
                "Webhook targets…",
                Some(Message::OpenWebhookTargets),
            ),]
            .spacing(6)
            .wrap()
        ]
        .spacing(5);
        let mut panel = column![
            toolbar,
            accessibility::keyboard_press(
                checkbox(menu_status_visible)
                    .label("Show Jobs status in menu bar")
                    .size(16)
                    .text_size(13)
                    .style(dialog_design::form_checkbox)
                    .width(Length::Fill)
                    .text_wrapping(text::Wrapping::Word)
                    .on_toggle(Message::MenuStatusVisible)
                    .into(),
                Control::MenuStatus as u64,
                accessibility::checked(
                    Role::CheckBox,
                    "Show Jobs status in menu bar",
                    menu_status_visible
                ),
                Control::MenuStatus.focus(&self.layout),
                Some(Message::MenuStatusVisible(!menu_status_visible)),
                false,
            ),
        ]
        .spacing(10);
        if session_journal_root.is_some() && !graph.jobs().is_empty() {
            let status = match journal_stats {
                Some(Ok(report)) if report.incomplete => Some("Journal totals may be incomplete."),
                Some(Err(())) => Some("Could not read retained Session Journal totals."),
                None => Some("Loading retained Session Journal totals…"),
                Some(Ok(_)) => None,
            };
            if let Some(status) = status {
                panel = panel.push(text(status).size(13));
            }
        }
        if !runtime.execution_allowed {
            panel = panel.push(polite_status(
                JOB_POLICY_STATUS,
                "SSH job execution is disabled by application policy.",
            ));
        } else if runtime.has_active_runs() {
            panel = panel.push(polite_status(
                JOB_POLICY_STATUS,
                "Definitions can be saved when the current runs finish.",
            ));
        }
        if self.dirty {
            panel = panel.push(text("Unsaved changes").size(13));
        }
        if let Some(status) = &runtime.status {
            panel = panel.push(polite_status(JOB_STATUS, status));
        } else if runtime.execution_allowed && !runtime.has_active_runs() {
            panel = panel.push(text("No background jobs running.").size(13));
        }
        // Keep draft feedback visible and share the footer height with the action controls.
        let footer_height = available.height * 0.45;
        let draft_status = self.status.as_ref().map(|status| {
            container(scrollable(polite_status(JOB_DRAFT_STATUS, status)).height(Length::Shrink))
                .max_height(footer_height / 3.0)
        });
        let controls = dialog_design::focus::reveal_native_focus(
            scrollable(panel)
                .id(self.layout.action_scroll.clone())
                .spacing(4)
                .height(Length::Shrink)
                .into(),
            self.layout.scope.clone(),
            self.layout.action_scroll.clone(),
        );
        let footer =
            container(column![draft_status, controls].spacing(4)).max_height(footer_height);
        column![table, footer]
            .spacing(10)
            .height(Length::Fill)
            .into()
    }

    fn details_view<'a>(
        &'a self,
        runtime: &'a SchedulerWindow,
        privileged_allowed: bool,
        session_journal_root: Option<&Path>,
        swarm_chat_allowed: bool,
        summary_profiles: Vec<super::AutomationSummaryProvider>,
    ) -> Element<'a, Message> {
        let mut tabs = row![].align_y(Alignment::Center);
        for (control, page, label) in [
            (Control::JobTab, Page::Job, "Job"),
            (Control::ActionTab, Page::Action, "Action"),
            (Control::JournalTab, Page::Journal, "Journal"),
        ] {
            let selected = self.page == page;
            let mut node = accessibility::named(Role::Tab, label);
            node.set_selected(selected);
            let focus = control.focus(&self.layout);
            let message = Some(Message::Page(page));
            let content = keyboard_table::action_with_id(
                button(text(label).size(13))
                    .style(move |theme, status| dialog_design::tab(theme, status, selected))
                    .padding([7, 13])
                    .on_press(Message::Page(page))
                    .into(),
                message.clone(),
                true,
                Some(focus.clone()),
            );
            tabs = tabs.push(accessibility::press_in(
                content,
                control as u64,
                node,
                Some(focus),
                message,
                Some(PAGE_TABS),
            ));
        }
        let tabs = native::control(
            tabs.into(),
            PAGE_TABS,
            accessibility::named(Role::TabList, "Scheduler pages"),
            None,
            |_| None,
        );
        let journal_activity = || {
            let job = runtime.selected_job(self)?;
            runtime
                .journal_stats
                .result(session_journal_root?)?
                .as_ref()
                .ok()?
                .details(job.id(), self.draft.automation_journal.enabled())
        };
        let content: Element<'_, Message> = match self.page {
            Page::Job => dialog_design::focus::reveal_native_focus(
                scrollable(
                    self.draft.job_view(
                        runtime,
                        self,
                        summary_profiles,
                        !self.automation_journal_denied,
                        self.session_journal_expanded
                            .then(journal_activity)
                            .flatten(),
                    ),
                )
                .id(self.layout.form_scroll.clone())
                .spacing(6)
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
                self.layout.scope.clone(),
                self.layout.form_scroll.clone(),
            ),
            Page::Action => {
                let fresh_web = self.saved_fresh_web_requirement();
                let unattended = self.saved_unattended_web_lookup();
                let review = self.agent_review.as_ref().map(|review| {
                    container(agent_review(&self.layout, review))
                        .width(Length::Fill)
                        .padding(8)
                });
                let action = column![
                    review,
                    (!self.draft.shows_session_journal())
                        .then(journal_activity)
                        .flatten()
                        .map(|activity| container(text(activity).size(13)).padding(8)),
                    fresh_web.then(|| {
                        container(polite_status(
                            JOB_WEB_STATUS,
                            "Fresh web lookup review required at every start.",
                        ))
                        .padding(8)
                    }),
                    unattended.map(|grant| {
                        container(
                            column![
                                polite_status(
                                    JOB_WEB_STATUS,
                                    &format!(
                                        "Automatic web lookup at each start · {}",
                                        grant.public_topic()
                                    )
                                ),
                                grant.allows_round_lookup().then(|| {
                                    polite_status(
                                        JOB_WEB_ROUND_STATUS,
                                        "Review each proposed search after a Swarm command batch.",
                                    )
                                }),
                            ]
                            .spacing(4),
                        )
                        .padding(8)
                    }),
                    self.draft.action_view(
                        &self.layout.scope,
                        super::form::ActionSources {
                            snippets: &runtime.snippet_choices,
                            archive_passwords: &runtime.archive_passwords,
                            agent_profiles: &runtime.agent_profiles,
                        },
                        super::form::ActionPermissions {
                            browse: runtime.can_browse_directory(),
                            privileged: privileged_allowed,
                        },
                    ),
                ];
                let viewport = self.layout.action_form_scroll.clone();
                let scope = self.layout.action_form_scope.clone();
                dialog_design::focus::reveal_native_focus(
                    container(
                        scrollable(action)
                            .id(viewport.clone())
                            .spacing(6)
                            .width(Length::Fill)
                            .height(Length::Fill),
                    )
                    .id(scope.clone())
                    .into(),
                    scope,
                    viewport,
                )
            }
            Page::Journal => self.journal_view(runtime, session_journal_root, swarm_chat_allowed),
            Page::Diagram => column![text("Dependency diagram").size(17), self.diagram.view(),]
                .spacing(8)
                .height(Length::Fill)
                .into(),
        };
        let mut body = column![tabs];
        if self.page == Page::Action
            && self.agent_review.is_none()
            && let Some(review) = privileged_allowed
                .then(|| self.privileged_review.view(&self.layout.scope))
                .flatten()
                .or_else(|| {
                    self.sync_review
                        .view(&self.layout.scope, runtime.scheduler.graph())
                })
                .or_else(|| self.rsync_review.view())
        {
            body = body.push(review);
        }
        container(
            body.push(
                container(content)
                    .style(dialog_design::page)
                    .padding(6)
                    .width(Length::Fill)
                    .height(Length::Fill),
            )
            .height(Length::Fill),
        )
        .padding([0, 8])
        .height(Length::Fill)
        .into()
    }

    fn delete_journal_button<'a>(&'a self, runtime: &SchedulerWindow) -> Element<'a, Message> {
        let label = if self.marked_records.len() > 1 {
            format!("Delete selected ({})", self.marked_records.len())
        } else {
            "Delete selected".into()
        };
        let action = (runtime.can_edit() && !self.marked_records.is_empty())
            .then_some(Message::DeleteRecord);
        Control::DeleteJournal.button(
            &self.layout,
            &label,
            button(text(format!("✕  {label}")).size(13))
                .style(dialog_design::secondary_button)
                .on_press_maybe(action.clone())
                .into(),
            action,
        )
    }

    fn journal_view<'a>(
        &'a self,
        runtime: &'a SchedulerWindow,
        session_journal_root: Option<&Path>,
        swarm_chat_allowed: bool,
    ) -> Element<'a, Message> {
        let journal_root = session_journal_root.map(Path::to_path_buf);
        responsive(move |size| {
            self.journal_panel(runtime, journal_root.clone(), swarm_chat_allowed, size)
        })
        .into()
    }

    fn journal_panel<'a>(
        &'a self,
        runtime: &'a SchedulerWindow,
        session_journal_root: Option<PathBuf>,
        swarm_chat_allowed: bool,
        size: iced::Size,
    ) -> Element<'a, Message> {
        let height = size.height;
        let selected = self
            .selected_run
            .filter(|&id| self.journal_record_visible(runtime, id))
            .and_then(|id| runtime.store.journal_record(id));
        let linked_journals_available = session_journal_root.is_some();
        self.layout.journal_link_nodes.borrow_mut().select(
            selected.map(|record| record.id),
            session_journal_root.as_deref(),
        );
        let active = self
            .selected_run
            .filter(|&id| self.journal_active_visible(runtime, id));
        self.layout.proposal_nodes.borrow_mut().select(active);
        let reviewing =
            active.is_some_and(|id| runtime.firing_reviews.for_run(id).next().is_some());
        let records = runtime.store.journal();
        let live_ids: BTreeSet<_> = records
            .iter()
            .map(|record| record.id)
            .chain(runtime.active.keys().copied())
            .collect();
        self.layout
            .journal_nodes
            .borrow_mut()
            .retain(|id, _| live_ids.contains(id));
        let records: Vec<_> = records
            .into_iter()
            .filter(|record| self.matches_journal(runtime, record))
            .collect();
        let contents = responsive(move |space| {
            let compact = space.height < 168.0;
            let state = if compact && reviewing {
                &self.layout.compact_review_journal
            } else if compact {
                &self.layout.compact_journal
            } else {
                &self.layout.journal
            };
            // Both states use the same pane identities so resizing retains focus.
            let panes = pane_grid(state, |_, first, _| {
                pane_grid::Content::new(if *first {
                    self.journal_table(runtime, &records, space.width)
                } else {
                    self.journal_detail(runtime, selected, session_journal_root.as_deref())
                })
            })
            .spacing(8);
            if compact {
                let available = (space.height - 8.0).max(0.0);
                // Allow the table header and a full row, including their padding.
                let minimum = (available - 68.0).clamp(0.0, 40.0);
                panes.min_size(minimum.max(available * 0.2)).into()
            } else {
                panes
                    .min_size(80)
                    .on_resize(6, Message::ResizeJournal)
                    .into()
            }
        });
        // A short hosted pane has room for one toolbar row above the runs.
        let compact_toolbar = !reviewing && height < 200.0 && size.width >= 480.0;
        let compact_controls = compact_toolbar || size.width < 650.0 || height < 360.0;
        let retention = self.journal_retention_view(runtime, compact_controls);
        let search = self.journal_search_view(compact_controls);
        let controls: Element<'_, Message> = if compact_toolbar {
            row![retention, search].spacing(10).into()
        } else {
            column![retention, search].spacing(6).into()
        };
        let tools = column![
            controls,
            self.journal_retention_java
                .view(
                    runtime.journal_retention_days,
                    self.confirm.is_none() && !runtime.draining,
                    &self.layout.scope,
                )
                .map(Message::JournalRetentionJava),
        ]
        .spacing(6);
        let panel = |content: Element<'a, Message>, id: &Id, limit| {
            let area = container(
                scrollable(container(content).padding(iced::padding::right(12)))
                    .id(id.clone())
                    .height(Length::Shrink),
            )
            .max_height(limit)
            .width(Length::Fill);
            dialog_design::focus::reveal_native_focus(
                area.into(),
                self.layout.scope.clone(),
                id.clone(),
            )
        };
        // A short review takes precedence over browsing and retention tools.
        let review_tools_hidden = reviewing && height < 150.0;
        let tools_share = if reviewing && height < 240.0 {
            0.20
        } else {
            0.30
        };
        let mut tools_height = height * tools_share;
        let mut actions_height = height * 0.18;
        if !reviewing {
            // Both control strips can scroll. Reserve space for the retained
            // run and its detail before giving more height to those strips.
            let controls = (height - 110.0 - 16.0).max(0.0);
            tools_height = tools_height.min((controls * 0.6).max(28.0));
            actions_height = actions_height.min((controls * 0.4).max(24.0));
        }
        let tools = if review_tools_hidden {
            iced::widget::space::vertical().height(0).into()
        } else {
            panel(tools.into(), &self.layout.journal_tools, tools_height)
        };
        let footer = (!reviewing || !self.marked_records.is_empty()).then(|| {
            panel(
                self.journal_footer(
                    runtime,
                    selected,
                    linked_journals_available,
                    swarm_chat_allowed,
                ),
                &self.layout.journal_actions,
                actions_height,
            )
        });
        // Retain the tools slot so the review can keep focus when it disappears.
        let mut panels = vec![tools, contents.into()];
        panels.extend(footer);
        iced::widget::Column::from_vec(panels)
            .spacing(8)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn journal_footer<'a>(
        &'a self,
        runtime: &'a SchedulerWindow,
        selected: Option<&RunRecord>,
        linked_journals_available: bool,
        swarm_chat_allowed: bool,
    ) -> Element<'a, Message> {
        use crate::session_journal::automation::run_links::MAX_BULK_OPEN;
        use journal_links::Link;

        let journals = selected.and_then(|record| {
            (linked_journals_available
                && runtime
                    .store
                    .session_journals(record.id)
                    .is_some_and(|ids| ids.len() <= MAX_BULK_OPEN))
            .then_some(Message::OpenSessionJournals(record.id))
        });
        let replay = selected.and_then(|record| {
            let name = runtime.store.journal_recording(record.id)?;
            let label = "Open virtual terminal recording";
            Some(journal_links::action(
                &self.layout,
                Link::Recording(name),
                label,
                label,
                None,
                Some(Message::OpenRecording(record.id, None)),
            ))
        });
        let swarm = selected.and_then(|record| {
            if swarm_chat_allowed {
                runtime
                    .selected_swarm_chat(self, record.id)
                    .map(|_| Message::OpenSwarmChat(record.id))
            } else {
                None
            }
        });
        row![
            self.delete_journal_button(runtime),
            journal_links::action(
                &self.layout,
                Link::SessionJournals,
                "Open session journals",
                "📓  Open session journals",
                None,
                journals,
            ),
            replay,
            journal_links::action(
                &self.layout,
                Link::SwarmConversation,
                "Open Swarm conversation",
                "Open Swarm conversation",
                None,
                swarm,
            ),
        ]
        .spacing(8)
        .wrap()
        .into()
    }

    fn journal_detail<'a>(
        &'a self,
        runtime: &'a SchedulerWindow,
        selected: Option<&'a RunRecord>,
        session_journal_root: Option<&Path>,
    ) -> Element<'a, Message> {
        let active = self
            .selected_run
            .filter(|&id| self.journal_active_visible(runtime, id))
            .and_then(|id| {
                let active = runtime.active.get(&id)?;
                let proposals = runtime.active_proposals(id);
                let name = runtime
                    .scheduler
                    .graph()
                    .job(&active.job)
                    .map_or(active.job.as_str(), |job| job.name());
                Some(run_proposal::view(
                    runtime,
                    self,
                    id,
                    name,
                    active.started_at,
                    proposals,
                ))
            });
        let detail = active.unwrap_or_else(|| {
            selected.map_or_else(
                || text("Select a run to see details or review a proposal.").into(),
                |record| self.record_view(runtime, record, session_journal_root),
            )
        });
        dialog_design::focus::reveal_native_focus(
            container(
                scrollable(container(detail).padding(iced::padding::right(12)))
                    .id(self.layout.journal_detail.clone())
                    .height(Length::Fill),
            )
            .id(self.layout.journal_detail_scope.clone())
            .style(container::bordered_box)
            .padding([4, 8])
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
            self.layout.journal_detail_scope.clone(),
            self.layout.journal_detail.clone(),
        )
    }

    fn journal_retention_view(
        &self,
        runtime: &SchedulerWindow,
        compact: bool,
    ) -> Element<'_, Message> {
        let current = runtime.journal_retention_days.to_string();
        let input = self
            .journal_retention_draft
            .as_ref()
            .map_or(current.as_str(), |(_, input)| input.as_str());
        let apply = self
            .journal_retention_change(runtime)
            .map(|_| Message::SaveJournalRetention);
        let edit = (!runtime.draining).then_some(Message::EditJournalRetention);
        let id = Control::JournalRetention.focus(&self.layout);
        let field = text_input("Days", input)
            .id(id.clone())
            .on_input_maybe(edit)
            .on_submit_maybe(apply.clone())
            .style(dialog_design::form_input)
            .width(if compact { 42 } else { 66 });
        let apply_button = dialog_design::secondary_action("Apply").on_press_maybe(apply.clone());
        let (label, field, apply_button) = if compact {
            (
                text("Retention").size(13),
                field.size(13).padding([3, 5]),
                apply_button.padding([3, 6]),
            )
        } else {
            (text("Run journal retention"), field, apply_button)
        };
        let units: Element<'_, Message> = if compact {
            iced::widget::tooltip(
                text("days").size(12),
                text("0 = never"),
                iced::widget::tooltip::Position::Top,
            )
            .into()
        } else {
            text("days (0 = never)").into()
        };
        let controls = row![
            label,
            accessibility::text_value(
                field.into(),
                Control::JournalRetention as u64,
                "Run journal retention in days",
                id,
                input,
                edit,
            ),
            units,
            Control::ApplyRetention.button(
                &self.layout,
                "Apply journal retention",
                apply_button.into(),
                apply,
            ),
        ]
        .align_y(Alignment::Center)
        .spacing(8)
        .wrap();
        let mut contents = column![controls].spacing(4);
        if self.journal_retention_draft.is_some() && self.edited_journal_retention_days().is_none()
        {
            contents = contents.push(polite_status(
                JOURNAL_RETENTION_INVALID,
                &format!("Enter a whole number from 0 to {MAX_JOURNAL_RETENTION_DAYS}."),
            ));
        }
        if let Some(error) = &runtime.journal_retention_error {
            contents = contents.push(polite_status(JOURNAL_RETENTION_ERROR, error));
        }
        contents.into()
    }

    fn journal_search_view(&self, compact: bool) -> Element<'_, Message> {
        let search = &self.journal_search;
        let mode = search.mode();
        let focus = Id::from(format!("{:?}/journal/search", self.layout.scope));
        let input = text_input(
            if compact {
                "Search terms"
            } else {
                "Search terms with * as wildcard"
            },
            search.text(),
        )
        .id(focus.clone())
        .style(dialog_design::form_input)
        .on_input(Message::JournalSearch);
        let columns =
            (mode == JournalSearchMode::SelectedColumns).then_some(Message::JournalColumns);
        let mut columns_node = accessibility::named(Role::DisclosureTriangle, "Search columns");
        columns_node.set_expanded(search.expanded());
        if columns.is_some() {
            columns_node.set_description(format!("{} selected", search.column_count()));
        }
        let mode_picker = pick_list(
            JournalSearchMode::ALL,
            Some(mode),
            Message::JournalSearchMode,
        )
        .style(dialog_design::form_select);
        let columns_button = button(
            text(if columns.is_some() {
                format!("Columns ({})", search.column_count())
            } else {
                "Columns".into()
            })
            .size(13),
        )
        .style(dialog_design::secondary_button)
        .on_press_maybe(columns.clone());
        let (label, input, mode_picker, columns_button) = if compact {
            (
                text("Search").size(13),
                input.size(13).padding([3, 5]),
                mode_picker.text_size(13).padding([3, 5]),
                columns_button.padding([3, 6]),
            )
        } else {
            (text("Search"), input, mode_picker, columns_button)
        };
        let controls = row![
            label,
            accessibility::text_value(
                input.into(),
                JOURNAL_SEARCH,
                "Search scheduled runs",
                focus,
                search.text(),
                Some(Message::JournalSearch),
            ),
            mode_picker
                .keyboard_navigation(Id::from(format!(
                    "{:?}/journal/search-mode",
                    self.layout.scope
                )))
                .accessibility(
                    JOURNAL_SEARCH_MODE,
                    "Run journal search mode",
                    JOURNAL_SEARCH_MODE_POPUP,
                    JOURNAL_SEARCH_MODE_OPTIONS,
                ),
            accessibility::keyboard_press(
                columns_button.into(),
                Control::JournalColumns as u64,
                columns_node,
                Control::JournalColumns.focus(&self.layout),
                columns,
                true,
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        let mut content = column![controls].spacing(6);
        if search.expanded() {
            let columns = JournalColumn::ALL
                .into_iter()
                .fold(row![].spacing(12), |row, column| {
                    let checked = search.includes(column);
                    let id = JOURNAL_SEARCH_COLUMNS + column as u64;
                    row.push(accessibility::keyboard_press(
                        checkbox(checked)
                            .label(column.label())
                            .size(16)
                            .text_size(13)
                            .style(dialog_design::form_checkbox)
                            .on_toggle(move |enabled| Message::JournalColumn(column, enabled))
                            .into(),
                        id,
                        accessibility::checked(
                            Role::CheckBox,
                            &format!("Search in {}", column.label()),
                            checked,
                        ),
                        Id::from(format!("{:?}/journal/column/{id}", self.layout.scope)),
                        Some(Message::JournalColumn(column, !checked)),
                        false,
                    ))
                });
            content = content.push(
                container(columns.wrap())
                    .padding(8)
                    .style(container::bordered_box),
            );
        }
        content.into()
    }

    pub(super) fn journal_record_visible(&self, runtime: &SchedulerWindow, id: RunId) -> bool {
        runtime
            .store
            .journal_record(id)
            .is_some_and(|record| self.matches_journal(runtime, record))
    }

    pub(super) fn reconcile_journal_selection(&mut self, runtime: &SchedulerWindow) {
        if let Some(selected) = self.selected_run
            && !self.journal_record_visible(runtime, selected)
            && !self.journal_active_visible(runtime, selected)
        {
            self.selected_run = None;
        }
        let mut marked = std::mem::take(&mut self.marked_records);
        marked.retain(|&id| self.journal_record_visible(runtime, id));
        self.marked_records = marked;
        if matches!(&self.confirm, Some(Confirmation::DeleteRecord(ids))
            if !self.journal_deletion_matches(runtime, ids))
        {
            self.confirm = None;
        }
    }

    pub(super) fn journal_deletion_matches(
        &self,
        runtime: &SchedulerWindow,
        ids: &[RunId],
    ) -> bool {
        self.page == Page::Journal
            && !ids.is_empty()
            && self.marked_records.iter().eq(ids)
            && ids
                .iter()
                .all(|&id| self.journal_record_visible(runtime, id))
    }

    pub(super) fn journal_active_visible(&self, runtime: &SchedulerWindow, id: RunId) -> bool {
        runtime.active.get(&id).is_some_and(|run| {
            let name = runtime
                .scheduler
                .graph()
                .job(&run.job)
                .map_or(run.job.as_str(), |job| job.name());
            let status = run_proposal::status(&runtime.active_proposals(id));
            self.matches_active_journal(id, run, name, &runtime.local_time(run.started_at), status)
        })
    }

    pub(super) fn journal_rows<'a>(
        &self,
        runtime: &'a SchedulerWindow,
        records: &[&'a RunRecord],
    ) -> Vec<JournalRow<'a>> {
        let mut rows = Vec::with_capacity(records.len() + runtime.active.len());
        for (&id, run) in runtime.active.iter().rev() {
            let name = runtime
                .scheduler
                .graph()
                .job(&run.job)
                .map_or(run.job.as_str(), |job| job.name());
            let started = runtime.local_time(run.started_at);
            let proposals = runtime.active_proposals(id);
            let status = run_proposal::status(&proposals);
            if self.matches_active_journal(id, run, name, &started, status) {
                rows.push(JournalRow {
                    id,
                    started_at: run.started_at,
                    started,
                    status,
                    name,
                    session_journals: 0,
                    summary: Cow::Borrowed(""),
                    active: Some(proposals),
                });
            }
        }
        for &run in records {
            let session_journals = runtime.store.session_journals(run.id).map_or(0, <[_]>::len);
            let summary = runtime.store.journal_swarm_report(run.id).map_or_else(
                || Cow::Borrowed(runtime.store.journal_detail(run.id).unwrap_or_default()),
                |report| Cow::Owned(swarm_report::summary(report)),
            );
            rows.push(JournalRow {
                id: run.id,
                started_at: run.started_at,
                started: runtime.local_time(run.started_at),
                status: outcome(run.outcome),
                name: run.job_name.as_str(),
                session_journals,
                summary,
                active: None,
            });
        }
        self.journal_sort.order(&mut rows);
        rows
    }

    fn journal_table<'a>(
        &'a self,
        runtime: &'a SchedulerWindow,
        records: &[&'a RunRecord],
        width: f32,
    ) -> Element<'a, Message> {
        let horizontal = width < MIN_JOURNAL_TABLE_WIDTH;
        // The scroll offset is rounded to pixels, so leave a margin at the last row.
        let mut entries = column![].spacing(1).padding(iced::Padding {
            bottom: JOURNAL_ROW_REVEAL_MARGIN,
            ..iced::Padding::ZERO
        });
        let rows = self.journal_rows(runtime, records);
        let order: Vec<_> = rows
            .iter()
            .map(|row| (row.id, row.active.is_none()))
            .collect();
        let mut nodes = self.layout.journal_nodes.borrow_mut();
        for row in rows {
            let JournalRow {
                id,
                started,
                status,
                name,
                session_journals,
                summary,
                active,
                ..
            } = row;
            let selected = self.selected_run == Some(id);
            let marked = self.marked_records.contains(&id);
            let label = format!("{name}, {status}, {started}");
            let mut node = accessibility::named(Role::ListBoxOption, &label);
            node.set_selected(selected);
            if session_journals > 0 {
                node.set_description(format!("Linked session journals: {session_journals}"));
            }
            static NEXT_RUN_NODE: AtomicU64 = AtomicU64::new(1 << 48);
            let node_id = *nodes
                .entry(id)
                .or_insert_with(|| NodeId(NEXT_RUN_NODE.fetch_add(4, Ordering::Relaxed)));
            let journals = if session_journals == 0 {
                String::new()
            } else {
                format!("{session_journals} linked")
            };
            let [started, status, job, journals] = [
                table_text(started),
                table_text(status),
                table_text(name),
                table_text(journals),
            ];
            let entry = if let Some(proposals) = active {
                let mut actions = row![].spacing(4);
                if !proposals.is_empty() {
                    let label = if proposals
                        .iter()
                        .any(|proposal| matches!(proposal, RunProposalView::Awaiting { .. }))
                    {
                        "Review"
                    } else {
                        "Details"
                    };
                    let review = Message::SelectActiveRun(id);
                    actions = actions.push(journal_press(
                        &self.layout,
                        button(text(label).size(12))
                            .padding([2, 5])
                            .style(table_row_style(selected))
                            .on_press(review.clone())
                            .into(),
                        NodeId(node_id.0 + 2),
                        accessibility::named(Role::Button, &format!("{label} {name}")),
                        Some(review),
                        node_id,
                    ));
                }
                let cancel = Message::CancelRun(id);
                let actions = actions.push(journal_press(
                    &self.layout,
                    button(text("Cancel").size(12))
                        .padding([2, 5])
                        .style(button::secondary)
                        .on_press(cancel.clone())
                        .into(),
                    NodeId(node_id.0 + 3),
                    accessibility::named(Role::Button, &format!("Cancel {name}")),
                    Some(cancel),
                    node_id,
                ));
                journal_row(
                    text("").into(),
                    journal_cells([started, status, job, journals, actions.into()]),
                )
            } else {
                let summary = match summary {
                    Cow::Borrowed(summary) => table_text(summary),
                    Cow::Owned(summary) => table_text(summary),
                };
                let mark = accessibility::press_in(
                    checkbox(marked)
                        .size(14)
                        .on_toggle(move |marked| Message::MarkRecord(id, marked))
                        .into(),
                    node_id.0 + 1,
                    accessibility::checked(Role::CheckBox, &format!("Mark {label}"), marked),
                    None,
                    Some(Message::MarkRecord(id, !marked)),
                    Some(node_id),
                );
                journal_row(
                    mark,
                    button(journal_cells([started, status, job, journals, summary]))
                        .style(table_row_style(selected))
                        .width(Length::Fill)
                        .padding(0)
                        .clip(true)
                        .on_press(Message::SelectRecord(id))
                        .into(),
                )
            };
            entries = entries.push(accessibility::press_in(
                container(entry)
                    .id(self.journal_row_id(id))
                    .padding([if horizontal { 3 } else { 5 }, 7])
                    .into(),
                node_id.0,
                node,
                None,
                Some(Message::BrowseJournalRecord(id)),
                Some(JOURNAL_LIST),
            ));
        }
        let table = table_with_scroll(
            journal_row(
                text("").into(),
                journal_cells(JournalSortColumn::ALL.map(|column| {
                    self.journal_sort
                        .header(&self.layout, column, self.modifiers.shift())
                })),
            ),
            entries.into(),
            Some(self.layout.journal_rows.clone()),
        );
        let table = if horizontal {
            scrollable(
                container(table)
                    .width(MIN_JOURNAL_TABLE_WIDTH)
                    .height(Length::Fill),
            )
            .id(self.layout.journal_horizontal.clone())
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::new().width(8).scroller_width(8),
            ))
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        } else {
            table
        };
        let table = keyboard_table::view_with_id(
            table,
            self.layout.journal_table.clone(),
            move |key, modifiers, repeat| {
                use iced::keyboard::{Key, key::Named};
                if !modifiers.is_empty() {
                    return TableKey::Ignored;
                }
                let selected = self
                    .selected_run
                    .and_then(|id| order.iter().position(|&(candidate, _)| candidate == id));
                let last = order.len().saturating_sub(1);
                let index = match *key {
                    Key::Named(Named::Home) => 0,
                    Key::Named(Named::End) => last,
                    Key::Named(Named::ArrowUp) => selected.unwrap_or(1).saturating_sub(1),
                    Key::Named(Named::ArrowDown) => selected.map_or(0, |i| (i + 1).min(last)),
                    Key::Named(Named::Enter) => {
                        let review = selected
                            .and_then(|index| order.get(index))
                            .filter(|&&(_, retained)| !retained && !repeat)
                            .map(|&(id, _)| Message::SelectActiveRun(id));
                        return TableKey::Handled(review);
                    }
                    Key::Named(Named::Space) => {
                        let mark = selected
                            .and_then(|index| order.get(index))
                            .filter(|&&(_, retained)| retained && !repeat)
                            .map(|&(id, _)| {
                                Message::MarkRecord(id, !self.marked_records.contains(&id))
                            });
                        return TableKey::Handled(mark);
                    }
                    _ => return TableKey::Ignored,
                };
                TableKey::Handled(
                    order
                        .get(index)
                        .map(|&(id, _)| Message::BrowseJournalRecord(id)),
                )
            },
        );
        let mut list = accessibility::named(Role::ListBox, "Scheduled runs");
        list.add_action(Action::Focus);
        let table = native::control(
            container(table)
                .id(self.layout.journal_table_scope.clone())
                .into(),
            JOURNAL_LIST,
            list,
            Some(self.layout.journal_table.clone()),
            |_| None,
        );
        dialog_design::focus::reveal_native_focus(
            table,
            self.layout.journal_table_scope.clone(),
            self.layout.journal_rows.clone(),
        )
    }

    fn matches_active_journal(
        &self,
        id: RunId,
        run: &super::Active,
        name: &str,
        started: &str,
        status: &str,
    ) -> bool {
        use JournalColumn::*;
        if self.journal_search.is_empty() {
            return true;
        }
        let id = id.to_string();
        let raw_started = journal_timestamp(run.started_at);
        self.journal_search.matches([
            (Some(Started), started),
            (Some(Finished), ""),
            (Some(Status), status),
            (Some(Job), name),
            (Some(Summary), ""),
            (Some(Detail), ""),
            (Some(Trigger), trigger(run.trigger)),
            (Some(RunId), id.as_str()),
            (Some(ExitCode), ""),
            (None, run.job.as_str()),
            (None, raw_started.as_str()),
        ])
    }

    fn matches_journal(&self, runtime: &SchedulerWindow, run: &RunRecord) -> bool {
        use JournalColumn::*;
        let search = &self.journal_search;
        if search.is_empty() {
            return true;
        }
        let started = runtime.local_time(run.started_at);
        let finished = runtime.local_time(run.finished_at);
        let id = run.id.to_string();
        let exit_code = match run.outcome {
            RunOutcome::Failed {
                exit_code: Some(code),
            } => code.to_string(),
            _ => String::new(),
        };
        let summary = runtime.store.journal_detail(run.id).unwrap_or_default();
        let output = runtime.store.journal_output(run.id);
        let report_summary = runtime
            .store
            .journal_swarm_report(run.id)
            .filter(|_| search.searches(Summary))
            .map(swarm_report::summary);
        let raw_started = journal_timestamp(run.started_at);
        let raw_finished = journal_timestamp(run.finished_at);
        let blockers: Vec<_> = if search.searches(Detail) {
            run.blockers
                .iter()
                .map(|blocker| Self::blocker(runtime, blocker))
                .collect()
        } else {
            Vec::new()
        };
        search.matches(
            [
                (Some(Started), started.as_str()),
                (Some(Finished), finished.as_str()),
                (Some(Status), outcome(run.outcome)),
                (Some(Job), run.job_name.as_str()),
                (Some(Summary), summary),
                (Some(Summary), report_summary.as_deref().unwrap_or_default()),
                (Some(Detail), summary),
                (Some(Trigger), trigger(run.trigger)),
                (Some(RunId), id.as_str()),
                (Some(ExitCode), exit_code.as_str()),
                (None, run.job.as_str()),
                (None, raw_started.as_str()),
                (None, raw_finished.as_str()),
            ]
            .into_iter()
            .chain(output.into_iter().flat_map(|output| {
                [
                    (Some(Stdout), output.stdout.as_str()),
                    (Some(Stderr), output.stderr.as_str()),
                ]
            }))
            .chain(
                blockers
                    .iter()
                    .map(|blocker| (Some(Detail), blocker.as_str())),
            ),
        )
    }

    fn record_view<'a>(
        &'a self,
        runtime: &'a SchedulerWindow,
        record: &'a RunRecord,
        session_journal_root: Option<&Path>,
    ) -> Element<'a, Message> {
        let report = runtime.store.journal_swarm_report(record.id);
        let mut details = column![].spacing(6);
        if report.is_none()
            && let Some(summary) = runtime.store.journal_detail(record.id)
            && !summary.is_empty()
        {
            details = details.push(text(summary).wrapping(text::Wrapping::WordOrGlyph));
        }
        details = details
            .push(text(&record.job_name).size(19))
            .push(text(format!(
                "{} · {}",
                outcome(record.outcome),
                trigger(record.trigger)
            )))
            .push(text(format!(
                "Started {}",
                runtime.local_time(record.started_at)
            )))
            .push(text(format!(
                "Finished {}",
                runtime.local_time(record.finished_at)
            )));
        if let RunOutcome::Failed {
            exit_code: Some(code),
        } = record.outcome
        {
            details = details.push(text(format!("Exit status {code}")));
        }
        if let Some(report) = report {
            details = details.push(swarm_report::view(report));
        }
        for target in runtime.store.journal_target_recordings(record.id) {
            let label = format!("Replay recording for profile {}", target.profile);
            details = details.push(journal_links::action(
                &self.layout,
                journal_links::Link::TargetRecording(target.profile, target.name),
                &label,
                format!("Replay recording · Profile {}", target.profile),
                None,
                Some(Message::OpenRecording(record.id, Some(*target))),
            ));
        }
        if let Some(editor) = self
            .run_detail
            .as_ref()
            .filter(|editor| editor.visible(record.id, session_journal_root))
        {
            details = details.push(editor.view());
        }
        if let Some(root) = session_journal_root
            && runtime.store.session_journals(record.id).is_some()
        {
            details = details.push(journal_details::view(
                self.journal_details(record.id, root),
                runtime,
                record.id,
                &self.layout,
            ));
        }
        if let Some(results) = runtime.store.webhook_results(record.id) {
            details = details.push(text("Webhook delivery").size(15));
            for (id, result) in results {
                let name = runtime
                    .webhook_choices
                    .iter()
                    .find(|choice| &choice.id == id)
                    .map_or("Vault destination", |choice| choice.label.as_str());
                let outcome = super::webhooks::outcome_text(*result);
                details = details.push(text(format!("{name} · {outcome}")));
            }
        }
        details.into()
    }

    fn confirm_view<'a>(
        &'a self,
        runtime: &'a SchedulerWindow,
        confirm: &Confirmation,
    ) -> Element<'a, Message> {
        let graph = runtime.scheduler.graph();
        let name = |id| graph.job(id).map(|job| job.name());
        let mut details = Vec::new();
        let (title, approve, cancel, destructive) = match confirm {
            Confirmation::Close => (
                "Discard unsaved job changes?".into(),
                "Discard changes",
                "Keep editing",
                true,
            ),
            Confirmation::Run(id, cascade, blockers) => {
                details.extend(name(id).map(str::to_owned));
                details.extend(
                    blockers
                        .iter()
                        .map(|blocker| Self::blocker(runtime, blocker)),
                );
                let (title, approve) = if *cascade {
                    (
                        "Start this job despite these conditions and continue to eligible successors after success?",
                        "Start with successors",
                    )
                } else {
                    ("Start this job despite these conditions?", "Start job")
                };
                (title.into(), approve, "Cancel", false)
            }
            Confirmation::SyncCascade(review, blockers) => {
                let root = name(review.root()).unwrap_or(review.root().as_str());
                details.push("This confirmation applies to one cascade. Eligible SFTP copies use their existing one-use folder approvals.".into());
                details.push(
                    "Other jobs can still start through their own schedules or Chain approvals."
                        .into(),
                );
                if !blockers.is_empty() {
                    details.push("Only the selected start job may bypass these conditions.".into());
                    details.extend(
                        blockers
                            .iter()
                            .map(|blocker| Self::blocker(runtime, blocker)),
                    );
                }
                for (id, available) in review.copies() {
                    let Some(job) = graph.job(id) else { continue };
                    let role = if id == review.root() {
                        "Start job"
                    } else {
                        "Successor"
                    };
                    details.push(format!("{role} · {} · {id}", job.name()));
                    let action = job.action().remote_action();
                    if let Ok(RemoteAction::Sync(copy)) = &action {
                        let direction = match copy.direction {
                            sync::Direction::Upload => "Upload",
                            sync::Direction::Download => "Download",
                        };
                        if let Some(route) = &job.action().connection {
                            let target = route.target.label();
                            let route = route.jump.as_ref().map_or_else(
                                || target.clone(),
                                |jump| format!("{target} via {}", jump.label()),
                            );
                            details.push(format!("{direction} · {route}"));
                        }
                        details.push(format!("Local · {}", copy.local.display()));
                        details.push(format!("Server · {}", copy.remote.as_str()));
                    }
                    details.push(if available {
                        "Ready to use the saved folder approval."
                    } else if let Some(reason) = review.unavailable_reason(id) {
                        reason
                    } else if matches!(action, Ok(RemoteAction::PrivilegedTreeUpload(_) | RemoteAction::PrivilegedTreeDownload(_))) {
                        "Start this privileged transfer separately. The branch stops if it reaches this job."
                    } else {
                        "Unavailable for this cascade. The branch stops if it reaches this job."
                    }.into());
                }
                (
                    format!("Start {root} and its eligible successors?"),
                    "Start reviewed cascade",
                    "Cancel",
                    false,
                )
            }
            Confirmation::Delete(id, dependents) => {
                details.extend(name(id).map(str::to_owned));
                if !dependents.is_empty() {
                    details.push(format!(
                        "These jobs will drop the dependency ({})",
                        dependents.join(", ")
                    ));
                }
                (
                    "Delete the job? Its run history will remain.".into(),
                    "Delete job",
                    "Cancel",
                    true,
                )
            }
            Confirmation::SwitchChain(id, enabled) => {
                details.extend(name(id).map(str::to_owned));
                let (title, approve) = if *enabled {
                    (
                        "Enable the selected job and all of its successors?",
                        "Enable chain",
                    )
                } else {
                    (
                        "Disable the selected job and all of its successors?",
                        "Disable chain",
                    )
                };
                (title.into(), approve, "Cancel", false)
            }
            Confirmation::DeleteRecord(ids) => {
                let title = if ids.len() == 1 {
                    "Delete this journal entry?".into()
                } else {
                    format!("Delete {} selected journal entries?", ids.len())
                };
                (title, "Delete selected", "Cancel", true)
            }
        };

        let id = self.confirmation_id;
        let parent = NodeId(id);
        let scope = self.review_widget("scope");
        let viewport = self.review_widget("scroll");
        let lines = details.into_iter().enumerate().map(|(index, line)| {
            let node = accessibility::named(Role::Label, &line);
            native::AccessibleNode::new(NodeId(id + 4 + index as u64), node, None)
                .with_parent(parent)
                .wrap(text(line).size(14).into(), |_| None)
        });
        let decision = |label, approve| {
            let message = Message::ConfirmationAnswer(id, approve);
            let focus = self.review_widget(if approve { "approve" } else { "cancel" });
            let content = button(label)
                .style(if approve && destructive {
                    button::danger
                } else {
                    button::secondary
                })
                .on_press(message.clone());
            accessibility::press_in(
                keyboard_table::action_with_id(
                    content.into(),
                    Some(message.clone()),
                    true,
                    Some(focus.clone()),
                ),
                id + if approve { 1 } else { 2 },
                accessibility::named(Role::Button, label),
                Some(focus),
                Some(message),
                Some(parent),
            )
        };
        let mut node = accessibility::named(Role::AlertDialog, &title);
        node.set_modal();
        let body = column![
            text(title).size(19),
            scrollable(column(lines).spacing(8).width(Length::Fill))
                .id(viewport.clone())
                .height(Length::Fill),
            self.status
                .as_deref()
                .map(|status| polite_status(NodeId(id + 3), status)),
            row![decision(cancel, false), decision(approve, true)]
                .spacing(8)
                .wrap(),
        ]
        .spacing(12)
        .height(Length::Fill);
        let dialog = native::control(
            container(body)
                .id(scope.clone())
                .padding(16)
                .style(container::bordered_box)
                .width(Length::Fill)
                .max_width(720)
                .into(),
            parent,
            node,
            None,
            |_| None,
        );
        let dialog = dialog_design::focus::on_tab_cycle(dialog, scope.clone(), scope, viewport);
        dialog_design::on_key_press(
            container(dialog).center(Length::Fill).padding(12).into(),
            move |key, modifiers| {
                (modifiers.is_empty()
                    && *key == iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape))
                .then_some(Message::ConfirmationAnswer(id, false))
            },
        )
    }

    pub(super) fn blocker(runtime: &SchedulerWindow, blocker: &Blocker) -> String {
        let name = runtime
            .scheduler
            .graph()
            .job(&blocker.predecessor)
            .map_or(blocker.predecessor.as_str(), |job| job.name());
        let reason = match blocker.reason {
            BlockReason::NeverRan => "has never run",
            BlockReason::NotSuccessful(_) => "did not succeed",
            BlockReason::TooOld => "last succeeded outside the allowed age",
            BlockReason::NotSinceLastRun => "has not succeeded since this job last ran",
        };
        format!("{name} {reason}")
    }
}

fn table_text<'a>(content: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    text(content).size(13).wrapping(text::Wrapping::None).into()
}

fn journal_press<'a>(
    layout: &Layout,
    content: Element<'a, Message>,
    id: NodeId,
    node: native::Node,
    message: Option<Message>,
    parent: NodeId,
) -> Element<'a, Message> {
    let focus = Id::from(format!("{:?}/journal/action/{}", layout.scope, id.0));
    let content =
        keyboard_table::action_with_id(content, message.clone(), true, Some(focus.clone()));
    accessibility::press_in(content, id.0, node, Some(focus), message, Some(parent))
}

fn job_table_rule(theme: &iced::Theme) -> rule::Style {
    rule::Style {
        color: dialog_design::form_outline(theme),
        ..rule::default(theme)
    }
}

const MIN_JOB_TABLE_WIDTH: f32 = 580.0;
const JOB_COLUMN_HEADINGS: [&str; 5] = ["Job", "Enabled", "Next run", "Depends on", "Journal AI"];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum JobSortColumn {
    Name,
    Enabled,
    NextRun,
    Dependencies,
    JournalUsage,
}

impl JobSortColumn {
    const ALL: [Self; 5] = [
        Self::Name,
        Self::Enabled,
        Self::NextRun,
        Self::Dependencies,
        Self::JournalUsage,
    ];

    fn control(self) -> Control {
        match self {
            Self::Name => Control::JobNameSort,
            Self::Enabled => Control::JobEnabledSort,
            Self::NextRun => Control::JobNextRunSort,
            Self::Dependencies => Control::JobDependenciesSort,
            Self::JournalUsage => Control::JobJournalUsageSort,
        }
    }
}

type JobRow<'a> = (&'a Job<SshCommand>, [Cow<'a, str>; 5]);

pub(super) struct JobSort {
    columns: SortColumns<JobSortColumn>,
    previous_order: RefCell<BTreeMap<JobId, usize>>,
}

impl Default for JobSort {
    fn default() -> Self {
        Self {
            columns: SortColumns::empty(),
            previous_order: RefCell::default(),
        }
    }
}

impl JobSort {
    pub(super) fn select(&mut self, column: JobSortColumn, additive: bool) {
        self.columns.select(column, additive);
    }

    fn order(&self, rows: &mut [JobRow<'_>]) {
        let mut previous = self.previous_order.borrow_mut();
        if self.columns.is_empty() && previous.is_empty() {
            return;
        }
        rows.sort_by(|(left, left_cells), (right, right_cells)| {
            let position = |id| previous.get(id).copied().unwrap_or(usize::MAX);
            self.columns
                .compare(|column| {
                    compare_label(&left_cells[column as usize], &right_cells[column as usize])
                })
                .then_with(|| position(left.id()).cmp(&position(right.id())))
        });
        // Clearing the Java table's sort retains its last row order.
        previous.clear();
        previous.extend(
            rows.iter()
                .enumerate()
                .map(|(index, (job, _))| (job.id().clone(), index)),
        );
    }

    fn header(
        &self,
        layout: &Layout,
        column: JobSortColumn,
        shift: bool,
    ) -> Element<'static, Message> {
        use iced::font::Weight;

        let label = JOB_COLUMN_HEADINGS[column as usize];
        let mut node = accessibility::named(Role::Button, &format!("Sort by {label}"));
        let font = dialog_design::ui_font(Weight::Bold);
        let content = match self.columns.indicator(column, Some(&mut node)) {
            None => job_caption(Cow::Borrowed(label), font),
            Some(indicator) => {
                let inline_width = dialog_design::label_width(label, font)
                    + dialog_design::label_width(&indicator, font)
                    + 4.0;
                responsive(move |size| {
                    let caption = job_caption(Cow::Borrowed(label), font);
                    let direction = text(indicator.clone()).font(font).size(12);
                    if size.width >= inline_width {
                        row![caption, direction]
                            .align_y(Alignment::Center)
                            .spacing(4)
                            .height(Length::Fill)
                            .into()
                    } else {
                        column![caption, direction].height(Length::Fill).into()
                    }
                })
                .into()
            }
        };
        let button = button(content)
            .style(button::text)
            .padding(0)
            .height(Length::Fill)
            .width(Length::Fill);
        sort_header(
            layout,
            column.control(),
            node,
            button,
            shift,
            move |shift| Message::JobSort(column, shift),
        )
    }
}

fn sort_header(
    layout: &Layout,
    control: Control,
    node: native::Node,
    button: button::Button<'static, Message>,
    shift: bool,
    message: impl Fn(bool) -> Message + 'static,
) -> Element<'static, Message> {
    use iced::keyboard::{Key, Modifiers, key::Named};

    let focus = control.focus(layout);
    let activate = message(false);
    let button = keyboard_table::view_with_id(
        button.on_press(message(shift)).into(),
        focus.clone(),
        move |key, modifiers, repeat| {
            if matches!(key, Key::Named(Named::Space | Named::Enter))
                && (modifiers == Modifiers::SHIFT || modifiers.is_empty())
            {
                return TableKey::Handled((!repeat).then(|| message(modifiers.shift())));
            }
            TableKey::Ignored
        },
    );
    accessibility::press(button, control as u64, node, Some(focus), Some(activate))
}

fn job_column_widths<'a, 'b: 'a>(
    width: f32,
    rows: impl ExactSizeIterator<Item = &'a [Cow<'b, str>; 5]>,
) -> [f32; 5] {
    use iced::font::Weight;

    let available = (width - 4.0).max(0.0);
    let even = available / 5.0;
    let minimum = even.min(32.0);
    if even <= minimum || (rows.len() == 0 && width < MIN_JOB_TABLE_WIDTH) {
        return [even; 5];
    }
    let bold = dialog_design::ui_font(Weight::Bold);
    let font = dialog_design::ui_font(Weight::Normal);
    let headings = JOB_COLUMN_HEADINGS.map(|heading| dialog_design::label_width(heading, bold));
    let mut desired = headings;
    for row in rows {
        for (desired, value) in desired.iter_mut().zip(row) {
            if !value.is_empty() {
                *desired = desired.max(dialog_design::label_width(value, font));
            }
        }
    }
    let desired = desired.map(|width| width.min(320.0) + 16.0);
    let mut minimums = [minimum; 5];
    // Keep room for the label used to identify a row, with some room left
    // for the other columns' values and headings in a narrow pane.
    let flexible = available - 5.0 * minimum;
    let name_budget = minimum + flexible * (2.0 / 3.0);
    minimums[0] = desired[0].min(name_budget).max(minimum);
    // A horizontally scrollable table can reserve room for every full heading,
    // including the sort indicator, before allocating space to longer values.
    let heading_minimums = headings.map(|width| width + 34.0);
    if heading_minimums.iter().sum::<f32>() <= available {
        minimums = heading_minimums;
    }

    let demand: [f32; 5] = std::array::from_fn(|index| (desired[index] - minimums[index]).max(0.0));
    let total_demand = demand.iter().sum::<f32>();
    let remaining = (available - minimums.iter().sum::<f32>()).max(0.0);
    let share = if total_demand > remaining {
        remaining / total_demand
    } else {
        1.0
    };
    let spare = (remaining - total_demand).max(0.0) / 5.0;
    std::array::from_fn(|index| minimums[index] + share * demand[index] + spare)
}

fn job_row(cells: [Cow<'_, str>; 5], widths: [f32; 5]) -> Element<'_, Message> {
    let font = dialog_design::ui_font(iced::font::Weight::Normal);
    job_cells(cells.map(|label| job_caption(label, font)), widths, false)
}

fn job_cells(
    cells: [Element<'_, Message>; 5],
    widths: [f32; 5],
    header: bool,
) -> Element<'_, Message> {
    let mut row = row![];
    for (index, (cell, width)) in cells.into_iter().zip(widths).enumerate() {
        if index != 0 {
            row = if header {
                row.push(rule::vertical(1).style(job_table_rule))
            } else {
                row.push(iced::widget::space::horizontal().width(1))
            };
        }
        row = row.push(
            container(cell)
                .padding(iced::Padding {
                    left: 8.0,
                    right: if index == 4 { 10.0 } else { 6.0 },
                    ..iced::Padding::ZERO
                })
                .width(width)
                .height(Length::Fill)
                .clip(true),
        );
    }
    row.height(if header { 32 } else { 28 })
        .width(Length::Fill)
        .into()
}

fn job_caption(label: Cow<'_, str>, font: iced::Font) -> Element<'_, Message> {
    responsive(move |size| {
        let caption = dialog_design::label_with_ellipsis(&label, size.width, |text| {
            dialog_design::label_width(text, font)
        });
        let content = text(caption.to_string())
            .size(dialog_design::TAB_LABEL_SIZE)
            .font(font)
            .shaping(text::Shaping::Advanced)
            .wrapping(text::Wrapping::None)
            .width(Length::Fill);
        if caption == label {
            container(content).center_y(Length::Fill).into()
        } else {
            tooltip(
                container(content).center_y(Length::Fill),
                container(text(label.to_string()).size(13)).max_width(320),
                tooltip::Position::Bottom,
            )
            .style(container::bordered_box)
            .delay(std::time::Duration::from_millis(450))
            .into()
        }
    })
    .into()
}

const MIN_JOURNAL_TABLE_WIDTH: f32 = 720.0;

fn journal_cells(cells: [Element<'_, Message>; 5]) -> Element<'_, Message> {
    columns(
        cells,
        [
            Length::FillPortion(5),
            Length::Fixed(76.0),
            Length::FillPortion(3),
            Length::Fixed(56.0),
            Length::FillPortion(8),
        ],
    )
}

fn journal_row<'a>(
    selection: Element<'a, Message>,
    cells: Element<'a, Message>,
) -> Element<'a, Message> {
    row![container(selection).width(22), cells]
        .spacing(7)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
}

fn columns<const N: usize>(
    cells: [Element<'_, Message>; N],
    widths: [Length; N],
) -> Element<'_, Message> {
    cells
        .into_iter()
        .zip(widths)
        .fold(
            row![].spacing(7).align_y(Alignment::Center),
            |row, (cell, width)| {
                row.push(
                    container(cell)
                        .width(width)
                        .height(22)
                        .align_y(Alignment::Center)
                        .clip(true),
                )
            },
        )
        .width(Length::Fill)
        .into()
}

fn table_with_scroll<'a>(
    header: Element<'a, Message>,
    entries: Element<'a, Message>,
    id: Option<Id>,
) -> Element<'a, Message> {
    let mut body = scrollable(entries).width(Length::Fill).height(Length::Fill);
    if let Some(id) = id {
        body = body.id(id);
    }
    container(
        column![
            container(header)
                .padding([5, 7])
                .style(dialog_design::header),
            body,
        ]
        .height(Length::Fill),
    )
    .style(container::bordered_box)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn table_row_style(active: bool) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |theme, status| {
        if dialog_design::is_normal(theme) {
            let mut style = button::text(theme, status);
            if active {
                style.background = dialog_design::table_row(theme, true, false).background;
            }
            style
        } else if active {
            button::primary(theme, status)
        } else {
            button::subtle(theme, status)
        }
    }
}

fn journal_timestamp(time: SystemTime) -> String {
    jiff::Timestamp::try_from(time).map_or_else(|_| String::new(), |time| time.to_string())
}

fn outcome(outcome: RunOutcome) -> &'static str {
    match outcome {
        RunOutcome::Success => "Successful",
        RunOutcome::Failed { .. } => "Failed",
        RunOutcome::Blocked => "Blocked",
        RunOutcome::Cancelled => "Cancelled",
    }
}

fn trigger(trigger: RunTrigger) -> &'static str {
    match trigger {
        RunTrigger::Manual => "Manual run",
        RunTrigger::Scheduled => "Scheduled run",
        RunTrigger::Dependency => "Chain run",
        RunTrigger::Cascade => "Run with successors",
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn populated_job_columns_give_longer_values_space_without_overflowing() {
        use super::{Cow, job_column_widths};

        let row = [
            "Collect café and 東京 reports",
            "false",
            "",
            "Check backup transfer access and ownership",
            "",
        ]
        .map(Cow::Borrowed);
        assert_eq!(job_column_widths(324.0, std::iter::empty()), [64.0; 5]);
        let headings = JOB_COLUMN_HEADINGS.map(|heading| {
            dialog_design::label_width(heading, dialog_design::ui_font(iced::font::Weight::Bold))
                + 34.0
        });
        for columns in [
            job_column_widths(MIN_JOB_TABLE_WIDTH, std::iter::empty()),
            job_column_widths(MIN_JOB_TABLE_WIDTH, [&row].into_iter()),
        ] {
            assert!((columns.iter().sum::<f32>() + 4.0 - MIN_JOB_TABLE_WIDTH).abs() < 0.01);
            assert!(
                columns
                    .iter()
                    .zip(headings)
                    .all(|(width, heading)| *width >= heading)
            );
        }
        for width in [164.0, 218.0, 342.0, 640.0] {
            let columns = job_column_widths(width, [&row].into_iter());
            assert!((columns.iter().sum::<f32>() + 4.0 - width).abs() < 0.01);
            assert!(columns.iter().all(|value| *value >= 32.0));
            if width > 164.0 {
                assert!(columns[0] > columns[1]);
                assert!(columns[3] > columns[4]);
            }
        }
    }

    #[test]
    fn scheduler_sidebar_keeps_short_job_names_readable() {
        use super::{Cow, dialog_design, job_column_widths};

        let rows = [
            ["Amber", "false", "", "", ""],
            ["Slate", "false", "", "", ""],
            ["Cinder", "false", "", "", ""],
        ]
        .map(|row| row.map(Cow::Borrowed));
        let columns = job_column_widths(252.0, rows.iter());
        let font = dialog_design::ui_font(iced::font::Weight::Normal);
        for row in &rows {
            assert!(dialog_design::label_width(&row[0], font) <= columns[0] - 14.0);
        }
        assert!(columns[1..].iter().all(|width| *width >= 32.0));
        assert!((columns.iter().sum::<f32>() + 4.0 - 252.0).abs() < 0.01);
    }

    #[test]
    fn scheduler_diagram_resolves_auto_without_overwriting_the_saved_mode() {
        let mut view = DiagramView::default();
        assert_eq!(view.theme, Theme::Dark);
        assert!(view.apply_preferences(Some(true), Some(DiagramColorMode::Auto), false));
        assert_eq!(view.direction(), Direction::LeftToRight);
        assert_eq!(view.theme, Theme::Light);
        assert!(view.apply_preferences(Some(true), Some(DiagramColorMode::Auto), true));
        assert_eq!(view.theme, Theme::Dark);
        assert_eq!(
            view.preferences(),
            (Some(true), Some(DiagramColorMode::Auto))
        );
        view.toggle_direction();
        assert_eq!(
            view.preferences(),
            (Some(false), Some(DiagramColorMode::Auto))
        );
    }

    use super::*;

    #[test]
    fn scheduler_journal_resize_rejects_nonfinite_and_clamps_the_saved_ratio() {
        let profile = crate::scheduler_window::tests::Profile::temporary();
        let mut runtime = SchedulerWindow::open(profile.file()).unwrap();
        let mut view = runtime.new_view();
        let pane_grid::Node::Split { id: split, .. } = *view.layout.journal.layout() else {
            panic!("Scheduler requires a journal divider");
        };
        let resize = |ratio| Message::ResizeJournal(pane_grid::ResizeEvent { split, ratio });
        let _ = runtime.update_view(&mut view, resize(0.4));
        assert_eq!(view.journal_divider(), Some(720));
        let _ = runtime.update_view(
            &mut view,
            Message::Page(crate::scheduler_window::Page::Journal),
        );
        let _ = runtime.update_view(&mut view, resize(0.98));
        let _ = runtime.update_view(&mut view, resize(f32::NAN));
        assert_eq!(view.journal_divider(), Some(900));
        let _ = runtime.update_view(&mut view, resize(0.1));
        assert_eq!(view.journal_divider(), Some(200));
    }

    #[test]
    fn scheduler_view_uses_reference_dividers() {
        let layout = Layout::default();
        for (state, expected_axis, expected_ratio) in [
            (&layout.jobs, pane_grid::Axis::Vertical, 0.27),
            (&layout.journal, pane_grid::Axis::Horizontal, 0.72),
        ] {
            let pane_grid::Node::Split { axis, ratio, .. } = state.layout() else {
                panic!("Scheduler requires two panes");
            };
            assert_eq!((*axis, *ratio), (expected_axis, expected_ratio));
        }
    }

    #[test]
    fn scheduler_view_searches_saved_stdout_and_stderr_as_separate_fields() {
        use crate::scheduler_window::tests::Profile;
        use kortty_jobs::{FinishedRunMetadata, Job, JobGraph, RunOutput};

        let fixture = Profile::temporary();
        let path = fixture.file();
        let mut runtime = SchedulerWindow::open(path.clone()).unwrap();
        let job = JobId::new("test-output").unwrap();
        let graph =
            JobGraph::new(vec![Job::new(job.clone(), "Saved output", ()).unwrap()]).unwrap();
        let mut scheduler = Scheduler::new(graph);
        let now = SystemTime::now();
        let id = scheduler.start_manual(&job, now).unwrap().started[0].id;
        let records = scheduler
            .complete(id, RunOutcome::Success, now)
            .unwrap()
            .finished;
        runtime
            .store
            .commit_finished_runs(
                runtime.scheduler.graph(),
                &records,
                FinishedRunMetadata {
                    output: &[(
                        id,
                        RunOutput {
                            stdout: "Artifact ready".into(),
                            stderr: "Stale index".into(),
                        },
                    )],
                    ..Default::default()
                },
            )
            .unwrap();
        drop(runtime);
        let runtime = SchedulerWindow::open(path).unwrap();
        let mut view = runtime.new_view();
        view.journal_search.set_text("ARTIFACT index".into());
        let output = runtime
            .store
            .journal_output(id)
            .expect("saved command output");
        assert_eq!(output.stdout, "Artifact ready");
        assert_eq!(output.stderr, "Stale index");
        assert!(view.journal_record_visible(&runtime, id));

        let search = &mut view.journal_search;
        search.set_mode(JournalSearchMode::SelectedColumns);
        search.toggle_columns();
        search.set_column(JournalColumn::Stdout, true);
        assert!(!view.journal_record_visible(&runtime, id));
        view.journal_search.set_column(JournalColumn::Stderr, true);
        assert!(view.journal_record_visible(&runtime, id));
    }

    #[test]
    fn scheduler_run_detail_copies_the_read_only_selection_and_rejects_hidden_runs() {
        use crate::scheduler_window::tests::Profile;
        use iced::widget::text_editor::{Action, Cursor, Edit, Position};
        use kortty_jobs::{FinishedRunMetadata, Job, JobGraph, RunOutput};

        let fixture = Profile::temporary();
        let mut runtime = SchedulerWindow::open(fixture.file()).unwrap();
        let job = JobId::new("copy-detail").unwrap();
        let graph = JobGraph::new(vec![Job::new(job.clone(), "Copy detail", ()).unwrap()]).unwrap();
        let mut scheduler = Scheduler::new(graph);
        let now = SystemTime::now();
        let id = scheduler.start_manual(&job, now).unwrap().started[0].id;
        let records = scheduler
            .complete(id, RunOutcome::Success, now)
            .unwrap()
            .finished;
        runtime
            .store
            .commit_finished_runs(
                runtime.scheduler.graph(),
                &records,
                FinishedRunMetadata {
                    details: &[(id, "After processing".into())],
                    output: &[(
                        id,
                        RunOutput {
                            stdout: "prefix αlpha\nβeta suffix\n".into(),
                            stderr: "separator\twarning".into(),
                        },
                    )],
                    ..Default::default()
                },
            )
            .unwrap();
        let mut view = runtime.new_view();
        runtime.update_view(&mut view, Message::Page(Page::Journal));
        runtime.update_view(&mut view, Message::SelectRecord(id));
        assert!(runtime.selected_run_detail_text(&view, id, None).is_none());

        let editor = view.run_detail.as_mut().unwrap();
        editor.content.move_to(Cursor {
            position: Position {
                line: 2,
                column: "βeta".len(),
            },
            selection: Some(Position {
                line: 1,
                column: "prefix ".len(),
            }),
        });
        assert_eq!(
            runtime.selected_run_detail_text(&view, id, None).as_deref(),
            Some("αlpha\nβeta")
        );
        runtime.update_view(
            &mut view,
            Message::SelectRunDetail(id, Action::Edit(Edit::Delete)),
        );
        assert_eq!(
            runtime.selected_run_detail_text(&view, id, None).as_deref(),
            Some("αlpha\nβeta")
        );

        runtime.update_view(&mut view, Message::SelectRunDetail(id, Action::SelectAll));
        assert_eq!(
            runtime.selected_run_detail_text(&view, id, None).as_deref(),
            Some(
                "stdout\nprefix αlpha\nβeta suffix\n\n\nstderr\nseparator\twarning\n\nDetail\nAfter processing"
            )
        );
        runtime.update_view(&mut view, Message::JournalSearch("hidden-by-filter".into()));
        assert!(runtime.selected_run_detail_text(&view, id, None).is_none());
        assert!(view.run_detail.is_none());

        runtime.update_view(&mut view, Message::JournalSearch(String::new()));
        runtime.update_view(&mut view, Message::SelectRecord(id));
        runtime.update_view(&mut view, Message::SelectRunDetail(id, Action::SelectAll));
        runtime.store.delete_records(&[id]).unwrap();
        assert!(runtime.selected_run_detail_text(&view, id, None).is_none());
        runtime.sync_view(&mut view);
        assert!(view.run_detail.is_none());
    }

    #[test]
    fn scheduler_run_detail_copies_linked_labels_only_for_the_current_journal_root() {
        use crate::scheduler_window::tests::Profile;
        use crate::session_journal::automation::run_links::{RunJournalRow, RunJournals};
        use iced::widget::text_editor::Action;
        use kortty_jobs::{FinishedRunMetadata, Job, JobGraph};

        let fixture = Profile::temporary();
        let path = fixture.file();
        let root = path.with_file_name("journals");
        let other_root = path.with_file_name("other-journals");
        let mut runtime = SchedulerWindow::open(path).unwrap();
        let job = JobId::new("linked-run").unwrap();
        let graph =
            JobGraph::new(vec![Job::new(job.clone(), "Linked journals", ()).unwrap()]).unwrap();
        let mut scheduler = Scheduler::new(graph);
        let now = SystemTime::now();
        let run = scheduler.start_manual(&job, now).unwrap().started[0].id;
        let records = scheduler
            .complete(run, RunOutcome::Success, now)
            .unwrap()
            .finished;
        let journal = "6bb52e72-ed89-4856-a1e9-51a162f885a7";
        runtime
            .store
            .commit_finished_runs(
                runtime.scheduler.graph(),
                &records,
                FinishedRunMetadata {
                    details: &[(run, "Finished".into())],
                    session_journals: &[(run, &[journal.to_owned()])],
                    ..Default::default()
                },
            )
            .unwrap();
        let mut view = runtime.new_view();
        runtime.update_view(&mut view, Message::Page(Page::Journal));
        runtime.update_view(&mut view, Message::SelectRecord(run));
        view.show_journal_details(
            &runtime,
            run,
            root.clone(),
            super::super::JournalDetails::Ready(Arc::new(RunJournals {
                rows: vec![RunJournalRow {
                    id: journal.to_owned(),
                    journal: None,
                }],
                limited: false,
            })),
        );
        runtime.update_view(&mut view, Message::SelectRunDetail(run, Action::SelectAll));
        assert_eq!(
            runtime.selected_run_detail_text(&view, run, Some(&root)),
            Some(format!(
                "Detail\nFinished\n\nSession Journals\n• Journal unavailable ({journal})"
            ))
        );
        assert!(
            runtime
                .selected_run_detail_text(&view, run, Some(&other_root))
                .is_none()
        );
        assert!(runtime.selected_run_detail_text(&view, run, None).is_none());

        view.retain_run_detail_journal_root(None);
        runtime.sync_view(&mut view);
        assert!(runtime.selected_run_detail_text(&view, run, None).is_none());
        runtime.update_view(&mut view, Message::SelectRunDetail(run, Action::SelectAll));
        assert_eq!(
            runtime
                .selected_run_detail_text(&view, run, None)
                .as_deref(),
            Some("Detail\nFinished")
        );
    }

    #[test]
    fn scheduler_run_detail_selects_dependency_blockers_without_retained_output() {
        use crate::scheduler_window::tests::Profile;
        use iced::widget::text_editor::Action;
        use kortty_jobs::{DependencyMode, FinishedRunMetadata, Job, JobGraph};

        let fixture = Profile::temporary();
        let mut runtime = SchedulerWindow::open(fixture.file()).unwrap();
        let blocked = JobId::new("blocked").unwrap();
        let prerequisite = JobId::new("prerequisite").unwrap();
        let graph = JobGraph::new(vec![
            Job::new(prerequisite.clone(), "Prerequisite", ()).unwrap(),
            Job::new(blocked.clone(), "Blocked", ())
                .unwrap()
                .with_dependencies(DependencyMode::Gate, vec![prerequisite], None),
        ])
        .unwrap();
        let mut scheduler = Scheduler::new(graph);
        let batch = scheduler
            .start_scheduled(&blocked, SystemTime::now())
            .unwrap();
        assert!(batch.started.is_empty());
        let run = batch.finished[0].id;
        runtime
            .store
            .commit_finished_runs(
                runtime.scheduler.graph(),
                &batch.finished,
                FinishedRunMetadata::default(),
            )
            .unwrap();

        let mut view = runtime.new_view();
        runtime.update_view(&mut view, Message::Page(Page::Journal));
        runtime.update_view(&mut view, Message::SelectRecord(run));
        runtime.update_view(&mut view, Message::SelectRunDetail(run, Action::SelectAll));
        assert_eq!(
            runtime
                .selected_run_detail_text(&view, run, None)
                .as_deref(),
            Some("Detail\nprerequisite has never run")
        );
    }
}
