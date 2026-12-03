//! Modeless terminal-agent runs bound to the original live stream.

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use iced::{Element, Task, window};
use serde_json::json;

use crate::ai_manager::{ProfileId, ProfileRef};
use crate::clipboard_policy::ClipboardPolicy;
use crate::local_ai;
use crate::session::{SessionId, Status as SessionStatus};
use crate::session_security::IsolationLevel;
use crate::terminal_agent::design::Layout as AgentLayout;
#[cfg(test)]
use crate::terminal_agent::design::Preset as AgentDesign;
use crate::terminal_agent::{
    self as engine, Action, Cancel, Command, Decision, Elevation, LocalDirectory, Mode, Outcome,
    RunPresentation, Shell, Target,
};
use crate::terminal_logging::{Redactor, Secrets};

use super::terminal_ai::mask;
use super::{Message as Desktop, PaneSession, Tab, Workspace, dialog_placement};

use self::binding::{ApprovedExecution, Binding, CommandToRun, Live as LiveBinding, RunTarget};

mod activity_export;
mod ask_attachment;
mod binding;
mod clarification;
mod cursor;
pub(super) mod design;
mod diagnostics;
mod execution_slot;
mod final_evidence;
mod finished_runs;
mod flow;
pub(super) mod font;
mod handoff;
mod history;
mod inline_history;
pub(crate) mod knowledge_review;
pub(super) mod palette;
mod password;
mod planning;
mod policy;
mod request_review;
mod sent_context;
pub(super) mod shortcut;
pub(super) mod spotlight;
pub(in crate::workspace) mod swarm;
mod triage;
mod view;
mod workflow;

const MAX_RUNS: usize = 8;
const MAX_GOAL: usize = 8192;
const MAX_ACTIVITY: usize = 32;

#[derive(Clone, Eq, PartialEq)]
pub struct ProfileChoice {
    id: ProfileId,
    reference: ProfileRef,
    label: String,
    reviewed_https: Option<String>,
    reviewed_cli: Option<String>,
    server_default: Option<String>,
}

impl fmt::Display for ProfileChoice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.label)
    }
}

impl ProfileChoice {
    fn is_reviewed_outbound(&self) -> bool {
        self.reviewed_https.is_some() || self.reviewed_cli.is_some()
    }

    fn transport(
        &self,
        config: &crate::ai_manager::Configuration,
    ) -> Result<(local_ai::Profile, usize), String> {
        self.transport_for_mode(config, Mode::Ask)
    }

    fn transport_for_mode(
        &self,
        config: &crate::ai_manager::Configuration,
        mode: Mode,
    ) -> Result<(local_ai::Profile, usize), String> {
        if config.resolve_profile_reference(&self.reference) != Some(self.id) {
            return Err("The agent profile changed. Start a new review.".into());
        }
        if let Some(destination) = &self.reviewed_cli {
            config.reviewed_agent_cli_transport(&self.reference, destination)
        } else if let Some(destination) = &self.server_default {
            config.foreground_agent_default_transport(
                &self.reference,
                destination,
                self.reviewed_https.is_some(),
                mode == Mode::Plan,
            )
        } else if let Some(destination) = &self.reviewed_https {
            config.reviewed_agent_https_transport(&self.reference, destination)
        } else {
            config.agent_transport_for_reference(&self.reference)
        }
    }
}

#[derive(Clone)]
pub enum Message {
    Goal(String),
    DirectoryChoice(String),
    Profile(ProfileChoice),
    Start,
    StartFromShortcut,
    ReviewModel(request_review::Message),
    ConfirmDirectory(u64),
    Approve(u64),
    ApproveBatch(u64),
    ApproveRemaining(u64),
    PanelReview(design::PanelReviewAction),
    ConfirmEveryCommand(bool),
    DebugMessages(bool),
    Diagnostic(u64, Arc<diagnostics::Update>),
    RuntimeMessages(bool),
    MirrorFinalAnswer(bool),
    AutoApproveRoot(bool),
    Clarification(clarification::Message),
    Implement(u64),
    StartPlanWithoutProbe,
    SkipPlanProbe(u64),
    AskAttachment(
        u64,
        Result<Arc<super::terminal_ai::attachment::Snapshot>, String>,
    ),
    Planning(planning::Message),
    Triage(triage::Message),
    History(history::Message),
    ActivityExport(activity_export::Message),
    Design(design::Message),
    DesignAction(design::Action),
    SelectLogDetail(u64, iced::widget::text_editor::Action),
    SelectPresentedRun(u64, window::Id),
    DockResize(design::DockResize),
    Zoom(font::View, bool),
    RememberActivityFont(bool),
    ActivityPanel(design::ActivityChange),
    ChatFollowUp(u64, String),
    ConversationPrompt(u64, String),
    ContinueConversation(u64),
    ContinueInChat(u64),
    DismissChatHandoff(u64),
    ChatHandoffLoaded(Arc<handoff::Loaded>),
    InlineDetails,
    Pip(design::pip::Message),
    PipOwned(window::Id, Box<Message>),
    Password(password::Message),
    Swarm(swarm::Message),
    Workflow(workflow::Message),
    Pause,
    Cancel,
    Copy,
    Focus,
    Close,
    Directory(u64, Result<LocalDirectory, String>),
    SavedReady(
        u64,
        Result<Arc<engine::swarm::headless::Review>, &'static str>,
    ),
    ScriptRevision(u64, Result<(), &'static str>),
    Progress(u64, engine::usage::Progress),
    Decision(u64, Arc<engine::usage::Report<Decision>>),
    Command(u64, Arc<Result<Outcome, String>>),
}

impl fmt::Debug for Message {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Terminal agent action")
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Setup,
    AskAttachment,
    ModelReview,
    DirectoryConfirmation,
    Directory,
    ReviewedDirectory { probe: bool },
    SavedPreflight,
    ProbeApproval,
    Probe,
    Thinking,
    FinalAdvice,
    Approval,
    Question,
    Running,
    Elevated,
    SudoPreflight,
    SudoChallenge,
    SudoPassword,
    SudoRunning,
    ScriptValidation,
    Paused,
    PlanReady,
    PlanImplementationReview,
    PlanHandedOff,
    PlanQuestions,
    PlanOptions,
    TriageChoice,
    PlanLibrary,
    PlanStorage,
    Finished,
    Failed,
    Blocked,
    Cancelled,
}

impl Phase {
    fn working(self) -> bool {
        matches!(
            self,
            Self::AskAttachment
                | Self::Directory
                | Self::ReviewedDirectory { .. }
                | Self::SavedPreflight
                | Self::Probe
                | Self::Thinking
                | Self::FinalAdvice
                | Self::Running
                | Self::Elevated
                | Self::SudoChallenge
                | Self::SudoPassword
                | Self::SudoRunning
                | Self::ScriptValidation
                | Self::PlanStorage
        )
    }

    fn deciding(self) -> bool {
        matches!(self, Self::Thinking | Self::FinalAdvice)
    }

    fn finished(self) -> bool {
        matches!(
            self,
            Self::PlanHandedOff | Self::Finished | Self::Failed | Self::Blocked | Self::Cancelled
        )
    }

    fn notice(self, before: Self) -> Option<super::terminal_notifications::AiRunNotice> {
        use super::terminal_notifications::AiRunNotice;

        if self == before {
            return None;
        }
        match self {
            Self::ProbeApproval
            | Self::Approval
            | Self::SudoPreflight
            | Self::PlanOptions
            | Self::TriageChoice => Some(AiRunNotice::Approval),
            Self::SudoPassword => Some(AiRunNotice::Password),
            Self::Finished => Some(AiRunNotice::Finished),
            Self::Failed | Self::Blocked if before != Self::Setup => Some(AiRunNotice::Stopped),
            _ => None,
        }
    }
}

struct Run {
    binding: Binding,
    mode: Mode,
    surface: RunPresentation,
    phase: Phase,
    label: String,
    target: Option<RunTarget>,
    manual_directory: Option<String>,
    goal: String,
    context: String,
    ask_file: ask_attachment::State,
    model_review: Option<request_review::Review>,
    plan: Option<String>,
    planning: Option<planning::Flow>,
    triage: triage::State,
    history: history::State,
    activity_export: activity_export::Export,
    question: Option<clarification::Question>,
    profiles: Vec<ProfileChoice>,
    profile_pending: bool,
    purpose: Purpose,
    swarm: bool,
    swarm_web: Option<swarm::web_evidence::Evidence>,
    design: AgentLayout,
    fonts: font::Sizes,
    presentation: design::Presentation,
    started_order: u64,
    reopened_history: bool,
    spotlight_submission: Option<spotlight::Submission>,
    chat_handoff_id: Option<String>,
    chat_follow_up: String,
    conversation_prompt: String,
    conversation_parent: Option<window::Id>,
    conversation_enabled: bool,
    chat_handoff_dismissed: bool,
    chat_handoff_pending: bool,
    chat_handoff_enabled: bool,
    chat_handoff_notice: Option<String>,
    chat_handoff_elapsed_ms: Option<u64>,
    chat_journal: Option<super::journal_agent_chat::AgentJournal>,
    inline: Option<inline_history::History>,
    transport: Option<(local_ai::Profile, usize)>,
    redactor: Redactor,
    learned_sudo: Option<crate::terminal_logging::RedactionSecrets>,
    notice: String,
    activity: VecDeque<String>,
    diagnostics: diagnostics::State,
    mirror_final_answer: bool,
    mirror_choice_edited: bool,
    activity_steps: HashMap<usize, u64>,
    journal_commands: HashMap<usize, Option<Arc<AtomicBool>>>,
    swarm_conclusion: Option<String>,
    final_evidence: final_evidence::Evidence,
    commands: VecDeque<ReviewedCommand>,
    batch_commands: Option<Box<swarm::batch::Pending>>,
    run_approval: Option<policy::RunApproval>,
    confirm_every_command: bool,
    auto_approve_root: bool,
    probe_reviewed: bool,
    epoch: u64,
    turns: usize,
    questions: usize,
    clarification_answers: Vec<clarification::Answer>,
    paused: bool,
    closing: bool,
    cancel: Cancel,
    ai_cancel: Option<local_ai::Cancel>,
    password: Option<password::Pending>,
    sudo_preflight: Option<password::AuthenticationReview>,
    sudo_preflight_attempts: u8,
    sudo_terminal: Option<password::Authenticated>,
    #[cfg(unix)]
    local_sudo_available: bool,
}

struct ReviewedCommand {
    proposal: Command,
    sudo: Option<Sudo>,
}

enum Sudo {
    Passwordless(engine::PasswordlessSudo),
    Password(Box<password::Review>),
}

impl ReviewedCommand {
    fn text(&self) -> &str {
        match &self.sudo {
            Some(Sudo::Passwordless(sudo)) => sudo.command(),
            Some(Sudo::Password(sudo)) => sudo.wire(),
            None => &self.proposal.command,
        }
    }

    fn into_command(self) -> Result<CommandToRun, &'static str> {
        match self.sudo {
            Some(Sudo::Passwordless(sudo)) => Ok(CommandToRun::PasswordlessSudo(sudo)),
            Some(Sudo::Password(_)) => Err("Password sudo requires its owned approval workflow."),
            None => Ok(CommandToRun::Plain(self.proposal.command)),
        }
    }
}

enum Purpose {
    Agent(ProfileChoice),
    Script(swarm::snippet::Review),
}

struct RunSetup {
    binding: Binding,
    mode: Mode,
    label: String,
    context: String,
    manual_directory: Option<String>,
    profiles: Vec<ProfileChoice>,
    purpose: Purpose,
    swarm: bool,
    design: AgentLayout,
    redactor: Redactor,
}

fn profile_choices(config: &crate::ai_manager::Configuration) -> Vec<ProfileChoice> {
    config
        .agent_profiles()
        .filter_map(|(id, name, model, _)| {
            Some(ProfileChoice {
                id,
                reference: config.profile_reference(id)?,
                label: format!("{name} · {model}"),
                reviewed_https: None,
                reviewed_cli: None,
                server_default: None,
            })
        })
        .collect()
}

fn server_default_profile_choices(
    config: &crate::ai_manager::Configuration,
    mode: Mode,
) -> impl Iterator<Item = ProfileChoice> {
    config
        .foreground_default_profiles(mode == Mode::Plan)
        .filter_map(|(id, name, destination, remote)| {
            Some(ProfileChoice {
                id,
                reference: config.profile_reference(id)?,
                label: format!("{name} · Server selects the model"),
                reviewed_https: remote.then(|| destination.clone()),
                reviewed_cli: None,
                server_default: Some(destination),
            })
        })
}

fn https_profile_choices(
    config: &crate::ai_manager::Configuration,
) -> impl Iterator<Item = ProfileChoice> {
    config
        .reviewed_agent_https_profiles()
        .filter_map(|(id, name, model, destination)| {
            Some(ProfileChoice {
                id,
                reference: config.profile_reference(id)?,
                label: format!("{name} · {model} · HTTPS"),
                reviewed_https: Some(destination),
                reviewed_cli: None,
                server_default: None,
            })
        })
}

fn cli_profile_choices(
    config: &crate::ai_manager::Configuration,
) -> impl Iterator<Item = ProfileChoice> {
    config
        .reviewed_agent_cli_profiles()
        .filter_map(|(id, name, model, destination)| {
            Some(ProfileChoice {
                id,
                reference: config.profile_reference(id)?,
                label: format!("{name} · {model} · CLI"),
                reviewed_https: None,
                reviewed_cli: Some(destination),
                server_default: None,
            })
        })
}

impl Run {
    fn from_setup(setup: RunSetup) -> Self {
        Self {
            binding: setup.binding,
            mode: setup.mode,
            surface: RunPresentation::TerminalWindow,
            phase: Phase::Setup,
            label: setup.label,
            target: None,
            manual_directory: setup.manual_directory,
            goal: String::new(),
            context: setup.context,
            ask_file: ask_attachment::State::default(),
            model_review: None,
            plan: None,
            planning: None,
            triage: triage::State::default(),
            history: history::State::default(),
            activity_export: activity_export::Export::default(),
            question: None,
            profiles: setup.profiles,
            profile_pending: false,
            purpose: setup.purpose,
            swarm: setup.swarm,
            swarm_web: None,
            design: setup.design,
            fonts: font::Sizes::default(),
            presentation: design::Presentation::default(),
            started_order: 0,
            reopened_history: false,
            spotlight_submission: None,
            chat_handoff_id: None,
            chat_follow_up: String::new(),
            conversation_prompt: String::new(),
            conversation_parent: None,
            conversation_enabled: false,
            chat_handoff_dismissed: false,
            chat_handoff_pending: false,
            chat_handoff_enabled: false,
            chat_handoff_notice: None,
            chat_handoff_elapsed_ms: None,
            chat_journal: None,
            inline: None,
            transport: None,
            redactor: setup.redactor,
            learned_sudo: None,
            notice: String::new(),
            activity: VecDeque::new(),
            diagnostics: diagnostics::State::default(),
            mirror_final_answer: true,
            mirror_choice_edited: false,
            activity_steps: HashMap::new(),
            journal_commands: HashMap::new(),
            swarm_conclusion: None,
            final_evidence: final_evidence::Evidence::default(),
            commands: VecDeque::new(),
            batch_commands: None,
            run_approval: None,
            confirm_every_command: false,
            auto_approve_root: false,
            probe_reviewed: false,
            epoch: 0,
            turns: 0,
            questions: 0,
            clarification_answers: Vec::new(),
            paused: false,
            closing: false,
            cancel: Cancel::default(),
            ai_cancel: None,
            password: None,
            sudo_terminal: None,
            sudo_preflight: None,
            sudo_preflight_attempts: 0,
            #[cfg(unix)]
            local_sudo_available: false,
        }
    }

    fn revoke_command_approval(&mut self) -> bool {
        if let Some(approval) = self.run_approval.take() {
            approval.revoke();
            true
        } else {
            false
        }
    }

    fn profile(&self) -> Option<&ProfileChoice> {
        match &self.purpose {
            Purpose::Agent(profile) if !self.profile_pending => Some(profile),
            _ => None,
        }
    }

    fn passwordless_sudo_target(&self) -> Option<&Target> {
        if self.swarm || self.mode != Mode::Run {
            return None;
        }
        match self.target.as_ref()? {
            RunTarget::Attached(target) if target.supports_passwordless_sudo() => Some(target),
            _ => None,
        }
    }

    fn reviewing_sudo(&self) -> bool {
        self.phase == Phase::Approval
            && self
                .commands
                .front()
                .is_some_and(|command| command.sudo.is_some())
    }

    fn active(&self) -> bool {
        self.phase != Phase::Setup && !self.phase.finished()
    }

    fn awaiting_input(&self) -> bool {
        !self.cancel.requested()
            && matches!(
                self.phase,
                Phase::ModelReview
                    | Phase::DirectoryConfirmation
                    | Phase::ProbeApproval
                    | Phase::Approval
                    | Phase::Question
                    | Phase::SudoPreflight
                    | Phase::SudoPassword
                    | Phase::PlanReady
                    | Phase::PlanImplementationReview
                    | Phase::PlanQuestions
                    | Phase::PlanOptions
                    | Phase::TriageChoice
                    | Phase::PlanLibrary
            )
    }

    fn next(&mut self, phase: Phase, notice: &str) -> u64 {
        if self.phase.deciding() {
            let state = if phase == Phase::Cancelled {
                crate::terminal_agent::design::inline::StepState::Cancelled
            } else {
                crate::terminal_agent::design::inline::StepState::Failed
            };
            self.finish_model_decision_without_report(state);
        }
        self.epoch += 1;
        self.presentation.close_status_run_menu();
        if phase.finished() && !self.phase.finished() {
            self.presentation.finished(std::time::Instant::now());
        }
        self.phase = phase;
        if phase.finished() {
            self.diagnostics.freeze_output();
            self.ask_file.cancel = None;
            self.probe_reviewed = false;
            self.auto_approve_root = false;
            self.revoke_command_approval();
            self.model_review = None;
            self.sudo_preflight = None;
            self.sudo_terminal = None;
            self.chat_handoff_notice = Some(notice.into());
        }
        self.presentation.review(phase);
        self.notice = notice.into();
        self.initialize_inline();
        self.sync_log_approval();
        self.epoch
    }

    fn record(&mut self, text: String) {
        if self.activity.len() == MAX_ACTIVITY {
            let oldest = self.presentation.identity(0);
            self.journal_commands.remove(&oldest);
            self.activity_steps.remove(&oldest);
            self.activity.pop_front();
            self.presentation.evict();
        }
        self.activity.push_back(text);
    }

    fn bind_activity_step(&mut self, step: Option<u64>) {
        if let Some(step) = step {
            let index = self.activity.len() - 1;
            self.activity_steps
                .insert(self.presentation.identity(index), step);
        }
    }

    fn record_command(&mut self, preview: String, probe: bool) -> Option<Arc<AtomicBool>> {
        let dispatch = (self.swarm && !probe).then(|| Arc::new(AtomicBool::new(false)));
        self.diagnostics.record(&preview);
        self.record(preview);
        if self.swarm {
            self.journal_commands.insert(
                self.presentation.identity(self.activity.len() - 1),
                dispatch.clone(),
            );
        }
        dispatch
    }

    fn stop(&mut self, notice: &str) {
        self.auto_approve_root = false;
        self.revoke_command_approval();
        self.cancel.request();
        self.diagnostics.freeze_output();
        self.ai_cancel = None;
        self.ask_file.cancel = None;
        self.model_review = None;
        self.triage.choice = None;
        self.commands.clear();
        self.batch_commands = None;
        self.question = None;
        self.password = None;
        self.sudo_preflight = None;
        self.sudo_terminal = None;
        if self.phase.working() {
            self.notice = "Cancelling the active agent operation…".into();
        } else {
            if !self.phase.finished() {
                self.presentation.finished(std::time::Instant::now());
            }
            self.phase = Phase::Cancelled;
            self.notice = notice.into();
            self.chat_handoff_notice = Some(notice.into());
        }
        self.sync_log_approval();
    }

    fn block(&mut self, error: String) {
        self.revoke_command_approval();
        self.next(Phase::Blocked, &error);
        self.commands.clear();
        self.batch_commands = None;
        self.question = None;
        self.triage.choice = None;
        self.ai_cancel = None;
        self.password = None;
    }
}

impl Run {
    fn runs_in_chat_tab(&self) -> bool {
        self.surface == RunPresentation::ChatTab
    }

    fn has_terminal_presentation(&self) -> bool {
        self.mode == Mode::Ask || !self.runs_in_chat_tab()
    }

    fn can_mirror_final_answer(&self) -> bool {
        !self.swarm && self.mode == Mode::Run && !self.runs_in_chat_tab()
    }

    fn ordinary_command_review(&self) -> bool {
        self.mode == Mode::Run
            && self.phase == Phase::Approval
            && self.profile().is_some()
            && self.commands.front().is_some_and(|command| {
                command.sudo.is_none() && swarm::batch::ordinary(&command.proposal)
            })
    }

    fn offers_remaining_approval(&self) -> bool {
        !self.confirm_every_command && self.ordinary_command_review()
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        self.revoke_command_approval();
        self.cancel.request();
    }
}

#[derive(Default)]
pub(super) struct State {
    runs: HashMap<window::Id, Run>,
    shell_slots: execution_slot::ShellSlots,
    spotlights: HashMap<window::Id, spotlight::Composer>,
    spotlight_exits: HashMap<window::Id, spotlight::Departure>,
    cursor_keys: u8,
    inline_details_held: bool,
    cursor_takeover: Option<cursor::Pending>,
    cursor_departure: Option<crate::terminal_view::agent_cursor::Departure>,
    presented_runs: HashMap<SessionId, (u64, window::Id)>,
    next_run_order: u64,
    swarms: HashMap<window::Id, swarm::Group>,
    workflows: HashMap<window::Id, workflow::Dialog>,
    activity: activity_export::Archive,
    finished_runs: finished_runs::Archive,
    chat_handoffs: VecDeque<handoff::Snapshot>,
    pending_chat_handoffs: HashMap<String, handoff::Pending>,
}

impl State {
    pub(super) fn title(&self, id: window::Id) -> Option<&'static str> {
        if self.workflows.contains_key(&id) {
            return Some("kortty · Generate Workflow Script");
        }
        if self.pip_run_for_window(id).is_some() {
            return Some("kortty · Agent history");
        }
        if self.swarms.contains_key(&id) {
            return Some("kortty · AI Swarm");
        }
        let run = self.runs.get(&id).filter(|run| !run.swarm)?;
        Some(match run.mode {
            Mode::Run => "kortty · AI Agent",
            Mode::Ask => "kortty · Ask Agent",
            Mode::Plan => "kortty · AI Planning",
        })
    }

    pub(super) fn is_empty(&self) -> bool {
        self.runs.is_empty() && self.swarms.is_empty() && self.workflows.is_empty()
    }

    pub(super) fn owns_session(&self, session: SessionId) -> bool {
        self.runs
            .values()
            .any(|run| run.binding.session() == Some(session) && run.active())
    }

    pub(super) fn holds_mirrored_input(&self, session: SessionId) -> bool {
        self.runs.values().any(|run| {
            run.mode == Mode::Run && run.binding.session() == Some(session) && run.active()
        })
    }

    fn owns_saved(&self, connection: u64) -> bool {
        self.runs.values().any(|run| {
            run.active()
                && run
                    .binding
                    .saved()
                    .is_some_and(|source| source.reference.id == connection)
        })
    }

    pub(super) fn needs_tick(&self) -> bool {
        self.runs.values().any(Run::active)
            || self.swarms.values().any(swarm::Group::running)
            || !self.workflows.is_empty()
    }

    pub(super) fn running_window(&self) -> Option<window::Id> {
        self.swarms
            .iter()
            .find_map(|(&id, group)| group.running().then_some(id))
            .or_else(|| {
                self.runs.iter().find_map(|(&id, run)| {
                    (!run.swarm
                        && (run.phase.working()
                            || run.history.writing()
                            || run.activity_export.writing()))
                    .then_some(id)
                })
            })
            .or_else(|| {
                self.workflows
                    .iter()
                    .find_map(|(&id, dialog)| dialog.running().then_some(id))
            })
    }

    pub(super) fn invalidate_session(&mut self, session: SessionId) {
        self.activity.remove_session(session);
        self.finished_runs.remove_session(session);
        self.presented_runs.remove(&session);
        for (&id, run) in self
            .runs
            .iter_mut()
            .filter(|(_, run)| run.binding.session() == Some(session))
        {
            run.activity_export.cancel();
            for dialog in self
                .workflows
                .values_mut()
                .filter(|dialog| dialog.belongs_to(id))
            {
                dialog.invalidate();
            }
            if !run.phase.finished() {
                run.stop("The source terminal disconnected.");
            }
        }
    }

    pub(super) fn request_cancel(&mut self, id: window::Id) {
        if let Some(run) = self.runs.get_mut(&id) {
            run.activity_export.cancel();
            if !run.phase.finished() {
                run.stop("Agent run cancelled.");
            }
        }
    }

    fn window_run(&self, id: window::Id) -> Option<&Run> {
        let run = self
            .workflows
            .get(&id)
            .map(workflow::Dialog::run_id)
            .or_else(|| self.pip_run_for_window(id))
            .unwrap_or(id);
        self.runs.get(&run).or_else(|| self.swarm_focused_run(id))
    }
}

impl Workspace {
    pub(super) fn agent_window_view(&self, id: window::Id) -> Option<Element<'_, Message>> {
        use iced::widget::container;
        let state = &self.terminal_agents;
        let palette = self.agent_window_palette(id);
        let reduced_motion = !self.window_settings.agent_animations();
        let approvals = self.agent_approval_options();

        let view = if let Some(dialog) = state.workflows.get(&id) {
            dialog.view().map(Message::Workflow)
        } else if let Some(run_id) = state.pip_run_for_window(id) {
            return Some(super::ui_font_scale::unscaled(design::pip::detached_view(
                state,
                run_id,
                palette,
                reduced_motion,
                self.panel_review(run_id, &state.runs[&run_id], Some(id)),
            )));
        } else if state.swarms.contains_key(&id) {
            let chat_palette = self.chat_palette();
            return state
                .swarm_view(
                    id,
                    self.swarm_status_animated(id),
                    chat_palette,
                    approvals,
                    self.swarm_web_available(id),
                    || self.automation_summary_providers(),
                )
                .map(|view| {
                    super::ui_font_scale::unscaled(chat_palette.wrap(view.map(Message::Swarm)))
                });
        } else {
            state.runs.get(&id).filter(|run| !run.swarm)?.view(
                palette,
                approvals.remaining,
                reduced_motion,
                (state, id),
            )
        };
        Some(super::ui_font_scale::unscaled(
            if let Some(palette) = palette {
                palette::panel(
                    Some(palette),
                    container(view)
                        .width(iced::Length::Fill)
                        .height(iced::Length::Fill),
                )
            } else {
                view
            },
        ))
    }
    fn agent_window_palette(&self, id: window::Id) -> Option<palette::Palette> {
        let theme = self
            .terminal_agents
            .window_run(id)
            .and_then(|run| run.binding.live().ok())
            .filter(|source| {
                self.sessions
                    .get(&source.session)
                    .is_some_and(|pane| pane.stream_generation == source.stream)
            })
            .map_or_else(
                || self.window_settings.themes.selected(),
                |source| self.pane_theme_id(source.session),
            );
        self.agent_panel_palette(theme)
    }

    fn agent_panel_palette(
        &self,
        theme: Option<crate::terminal_theme::Id>,
    ) -> Option<palette::Palette> {
        let id = theme?;
        let themes = &self.window_settings.themes;
        Some(palette::Palette::new(
            themes.find(id)?.scheme,
            themes.agent_panel_colors(id)?,
        ))
    }

    fn agent_pane(&self, session: SessionId) -> Option<(window::Id, &PaneSession, &Tab)> {
        let pane = self.sessions.get(&session)?;
        let (owner, tab) = self.windows.iter().find_map(|(&owner, window)| {
            let (index, _) = window.pane_location(session)?;
            Some((owner, window.tabs.get(index)?.terminal()?))
        })?;
        Some((owner, pane, tab))
    }

    pub(super) fn terminal_agent_available(&self, session: SessionId, mode: Mode) -> bool {
        self.agent_pane(session)
            .is_some_and(|(_, pane, _)| self.agent_policy(pane, mode).is_ok())
    }

    fn agent_policy(&self, pane: &PaneSession, mode: Mode) -> Result<(), &'static str> {
        if !self.ai_features_enabled() || self.clipboard.policy.problem.is_some() {
            return Err("AI is unavailable under the current settings.");
        }
        policy::agent_mode(&self.clipboard.policy, mode)?;
        Self::agent_source_available(pane)?;
        if let Some(ssh) = &pane.ssh
            && (ssh.blocked_server(self).is_some()
                || ssh.isolation < self.clipboard.policy.minimum_isolation)
        {
            return Err("Managed policy blocks the source SSH route.");
        }
        if mode != Mode::Run {
            return Ok(());
        }
        self.require_agent_execution_enabled()?;
        if self
            .terminal_overrides(pane)
            .is_some_and(|settings| settings.ai_agent_disabled)
        {
            return Err("Agent command execution is disabled for this connection.");
        }
        self.agent_execution_target(pane)
    }

    fn agent_source_available(pane: &PaneSession) -> Result<(), &'static str> {
        if pane.frame.status != SessionStatus::Running
            || pane.frame.password_prompt
            || (pane.ssh.is_none() && pane.local_security.is_none())
        {
            return Err("The source shell is unavailable.");
        }
        Ok(())
    }

    fn agent_execution_target(&self, pane: &PaneSession) -> Result<(), &'static str> {
        if let Some(settings) = &pane.local_security {
            if settings
                .isolation
                .max(self.clipboard.policy.minimum_isolation)
                != IsolationLevel::None
                || settings.command.is_some() && flow::local_agent_shell(pane).is_err()
            {
                return Err(
                    "The configured local shell or isolation level does not support the agent command runner.",
                );
            }
        } else if pane.session.exec_opener().is_none() {
            return Err("The authenticated SSH command channel is unavailable.");
        }
        Ok(())
    }

    fn swarm_script_policy(&self, pane: &PaneSession) -> Result<(), &'static str> {
        self.swarm_policy()?;
        Self::agent_source_available(pane)?;
        self.agent_execution_target(pane)
    }

    fn current_agent_pane(
        &self,
        binding: LiveBinding,
        mode: Mode,
    ) -> Result<(window::Id, &PaneSession), &'static str> {
        let (owner, pane, tab) = self
            .agent_pane(binding.session)
            .ok_or("The source terminal closed.")?;
        if pane.stream_generation != binding.stream || tab.incognito != binding.private {
            return Err("The source terminal changed. Open a new agent run.");
        }
        self.agent_policy(pane, mode)?;
        Ok((owner, pane))
    }

    fn current_run_pane(&self, run: &Run) -> Result<(window::Id, &PaneSession), &'static str> {
        let binding = run.binding.live()?;
        if matches!(run.purpose, Purpose::Agent(_)) {
            if run.swarm {
                self.swarm_ai_policy(run.mode)?;
            }
            return self.current_agent_pane(binding, run.mode);
        }
        let (owner, pane, tab) = self
            .agent_pane(binding.session)
            .ok_or("The source terminal closed.")?;
        if tab.incognito || pane.stream_generation != binding.stream {
            return Err("The selected terminal changed. Start a new review.");
        }
        self.swarm_script_policy(pane)?;
        Ok((owner, pane))
    }

    fn check_run_destination(&self, run: &Run) -> Result<(), String> {
        if let Some(source) = run.binding.saved() {
            self.saved_swarm_connection(source, run.mode, run.profile().is_some())?;
        } else {
            self.current_run_pane(run)?;
        }
        self.agent_dispatch_policy(run)?.check()
    }

    pub(super) fn open_terminal_agent(
        &mut self,
        owner: window::Id,
        session: SessionId,
        mode: Mode,
    ) -> Task<Desktop> {
        let result = self
            .build_agent(session, mode, None, None, true)
            .map(|run| (run, false));
        self.open_agent_result(owner, result)
    }

    fn open_agent_result(
        &mut self,
        owner: window::Id,
        result: Result<(Run, bool), String>,
    ) -> Task<Desktop> {
        match result {
            Ok((mut run, direct)) => {
                run.chat_handoff_enabled = self.ai_chat_enabled();
                if !run.swarm {
                    run.surface = match run.mode {
                        Mode::Run => self.agent_run_presentation(),
                        Mode::Ask | Mode::Plan => RunPresentation::ChatTab,
                    };
                }
                let (id, opened) = self.open_agent_surface(owner, &run);
                self.terminal_agents.runs.insert(id, run);
                if direct {
                    opened.chain(self.update_terminal_agent(id, Message::StartFromShortcut))
                } else {
                    opened
                }
            }
            Err(error) => {
                self.notice(owner, error);
                Task::none()
            }
        }
    }

    fn agent_run_presentation(&self) -> RunPresentation {
        self.ai_configuration()
            .map_or_else(RunPresentation::default, |config| {
                config.agent_run_presentation()
            })
    }

    pub(super) fn hosted_agent_title(&self, id: window::Id) -> &'static str {
        match self.terminal_agents.runs.get(&id).map(|run| run.mode) {
            Some(Mode::Ask) => "Ask Agent",
            Some(Mode::Plan) => "AI Planning",
            _ => "AI Agent",
        }
    }

    fn open_agent_surface(&mut self, owner: window::Id, run: &Run) -> (window::Id, Task<Desktop>) {
        if run.runs_in_chat_tab() {
            let id = window::Id::unique();
            (
                id,
                self.host_tool(owner, super::tool_tabs::Kind::TerminalAgent, id),
            )
        } else {
            let (kind, settings) = design::window(run.design);
            let (id, opened) = self.open_placed_dialog(kind, settings);
            (id, opened.map(|_| Desktop::Noop))
        }
    }

    pub(super) fn focus_agent_surface(
        &mut self,
        id: window::Id,
        source: Option<window::Id>,
    ) -> Task<Desktop> {
        self.focus_hosted_tool(id).unwrap_or_else(|| {
            if self
                .terminal_agents
                .runs
                .get(&id)
                .is_some_and(Run::runs_in_chat_tab)
            {
                Task::none()
            } else {
                let focus = source.map_or_else(
                    || window::gain_focus(id),
                    |source| iced_runtime::window::gain_focus_from(id, source),
                );
                window::minimize(id, false).chain(focus)
            }
        })
    }

    fn close_agent_container(&mut self, id: window::Id, surface: RunPresentation) -> Task<Desktop> {
        match surface {
            RunPresentation::ChatTab => Task::none(),
            RunPresentation::TerminalWindow => self.close_placed_dialog(id),
        }
    }

    fn new_agent_with_purpose(
        &self,
        session: SessionId,
        mode: Mode,
        purpose: Purpose,
    ) -> Result<Run, String> {
        self.build_agent(session, mode, Some(purpose), None, false)
    }

    fn build_agent(
        &self,
        session: SessionId,
        mode: Mode,
        purpose: Option<Purpose>,
        profile_override: Option<ProfileId>,
        include_selection: bool,
    ) -> Result<Run, String> {
        if self.terminal_agents.runs.len() >= MAX_RUNS {
            return Err("Close an agent activity window before opening another.".into());
        }
        let (_, pane, tab) = self
            .agent_pane(session)
            .ok_or("The source terminal is unavailable.")?;
        let swarm = purpose.is_some();
        let mut profile_pending = false;
        let (purpose, profiles) = match purpose {
            Some(purpose @ Purpose::Script(_)) => {
                self.swarm_script_policy(pane)?;
                (purpose, Vec::new())
            }
            requested => {
                self.agent_policy(pane, mode)?;
                if swarm {
                    self.swarm_ai_policy(mode)?;
                }
                let policy = ClipboardPolicy::load();
                policy::agent_mode(&policy, mode)?;
                if pane
                    .ssh
                    .as_ref()
                    .is_some_and(|route| !route.workflow_route_allowed(&policy))
                {
                    return Err("Managed policy blocks the source SSH route.".into());
                }
                let config = self
                    .ai_configuration()
                    .ok_or("AI is unavailable under the current settings.")?;
                let profiles =
                    self.live_agent_profile_choices(&config, &policy, mode, tab.incognito, swarm);
                let (connection, _) = self.terminal_ai_assignments(pane);
                let role_https = config.preferred_agent_https_id();
                let foreground_role = config.foreground_agent_default_role_id().filter(|id| {
                    profiles
                        .iter()
                        .any(|profile| profile.id == *id && profile.server_default.is_some())
                });
                let connection_id = connection
                    .and_then(|reference| config.resolve_profile_reference(reference))
                    .filter(|id| {
                        !config.is_server_selected_profile(*id)
                            || profiles.iter().any(|profile| profile.id == *id)
                    });
                let preferred = profile_override.or_else(|| {
                    if connection_id.is_some() || matches!(connection, Some(ProfileRef::Policy(_)))
                    {
                        connection_id
                    } else {
                        foreground_role
                            .or_else(|| config.agent_profile_id())
                            .or_else(|| config.preferred_agent_cli_id())
                            .or(role_https)
                    }
                });
                let cli_fallback = preferred.is_some_and(|id| config.is_terminal_cli_profile(id));
                let preferred = preferred.and_then(|id| {
                    profiles.iter().find(|profile| {
                        profile.id == id
                            && (profile.reviewed_https.is_none()
                                || profile.server_default.is_some()
                                || profile_override.is_some()
                                || role_https == Some(id)
                                || matches!(profile.reference, ProfileRef::Policy(_)))
                    })
                });
                let fallback_allowed = profile_override.is_none()
                    && !matches!(connection, Some(ProfileRef::Policy(_)))
                    && !config.has_named_agent_profile();
                let profile = if let Some(Purpose::Agent(profile)) = requested {
                    if !profiles.contains(&profile) {
                        return Err("The selected agent profile changed. Review it again.".into());
                    }
                    profile
                } else if let Some(profile) = preferred {
                    profile_pending = if profile.server_default.is_some() {
                        connection_id != Some(profile.id) && foreground_role != Some(profile.id)
                    } else {
                        profile.reviewed_https.is_some() && profile_override.is_none()
                    };
                    profile.clone()
                } else if fallback_allowed
                    && cli_fallback
                    && let Some(profile) = profiles.iter().find(|profile| {
                        !profile.is_reviewed_outbound() && profile.server_default.is_none()
                    })
                {
                    profile.clone()
                } else if fallback_allowed
                    && let Some(outbound) = profiles.iter().find(|profile| {
                        profile.is_reviewed_outbound() || profile.server_default.is_some()
                    })
                {
                    profile_pending = true;
                    outbound.clone()
                } else {
                    return Err("Choose an available agent profile in AI Manager.".into());
                };
                (Purpose::Agent(profile), profiles)
            }
        };
        let redactor = self.agent_source_redactor(pane)?;
        let label = pane
            .ssh
            .as_ref()
            .map_or_else(|| "Local shell".into(), |ssh| ssh.label());
        let label = mask::prompt(&redactor, &label)?;
        let (context, ask_filename) = match pane
            .selection
            .filter(|_| mode == Mode::Ask && include_selection)
        {
            Some(selection) => {
                let text =
                    zeroize::Zeroizing::new(selection.visible_joined_text(&pane.frame.screen));
                if text.len() > 24 * 1024 {
                    return Err("Select at most 24 KiB of terminal context.".into());
                }
                let masked = mask::prompt(&redactor, &text)?;
                let name = (text.as_str() == masked)
                    .then(|| ask_attachment::filename(&text).map(str::to_owned))
                    .flatten();
                (masked, name)
            }
            None => (String::new(), None),
        };
        let design_id = self
            .terminal_overrides(pane)
            .and_then(|settings| settings.ai_agent_design.as_deref())
            .or_else(|| {
                pane.teamwork_ssh
                    .as_ref()?
                    .connection()
                    .terminal
                    .ai_agent_design
                    .as_deref()
            });
        let manual_directory = if cfg!(windows) {
            pane.local_security.as_ref().map(|settings| {
                settings
                    .working_directory
                    .as_deref()
                    .and_then(|path| path.to_str())
                    .unwrap_or_default()
                    .to_owned()
            })
        } else {
            None
        };
        let mut run = Run::from_setup(RunSetup {
            binding: Binding::Live(LiveBinding {
                session,
                stream: pane.stream_generation,
                private: tab.incognito,
            }),
            mode,
            label,
            manual_directory,
            context,
            profiles,
            purpose,
            swarm,
            design: self
                .window_settings
                .ai_agent_designs
                .resolve(design_id, self.window_settings.ai_agent_design),
            redactor,
        });
        if let Some(config) = self.ai_configuration() {
            run.diagnostics = diagnostics::State::configured(&config, mode);
        }
        run.profile_pending = profile_pending;
        run.mirror_final_answer = self
            .window_settings
            .agent_mirror_final_answer
            .unwrap_or(true);
        run.ask_file.filename = ask_filename;
        run.fonts = font::Sizes::load(&self.window_settings);
        run.presentation.load_activity(&self.window_settings);
        Ok(run)
    }

    fn live_agent_profile_choices(
        &self,
        config: &crate::ai_manager::Configuration,
        policy: &ClipboardPolicy,
        mode: Mode,
        private: bool,
        swarm: bool,
    ) -> Vec<ProfileChoice> {
        let mut profiles = profile_choices(config);
        if !private && !swarm {
            profiles.extend(server_default_profile_choices(config, mode));
        }
        if !private && matches!(mode, Mode::Ask | Mode::Run) {
            profiles.extend(https_profile_choices(config));
            if local_ai::cli::allowed(policy, false)
                && local_ai::cli::allowed(&self.clipboard.policy, false)
            {
                profiles.extend(cli_profile_choices(config));
            }
        }
        profiles
    }

    fn agent_source_redactor(&self, pane: &PaneSession) -> Result<Redactor, String> {
        let secrets = match pane.session.journal_redaction_secrets() {
            Some(secrets) => secrets,
            None if pane.ssh.is_some() => {
                return Err("Could not verify the source terminal's credential mask.".into());
            }
            None => Secrets::default()
                .seal()
                .map_err(|error| error.to_string())?,
        };
        Ok(Redactor::for_journal(
            secrets,
            self.clipboard.policy.terminal_logging.clone(),
        ))
    }

    pub(super) fn update_terminal_agent(
        &mut self,
        id: window::Id,
        message: Message,
    ) -> Task<Desktop> {
        if let Message::PanelReview(action) = message {
            return self.update_panel_review(id, action);
        }
        if let Message::ChatHandoffLoaded(loaded) = message {
            return self.finish_agent_chat(loaded);
        }
        if let Message::DockResize(resize) = message {
            if let Some(owner) = self.resize_agent_dock(id, resize) {
                self.save_window_settings(Some(owner));
            }
            return Task::none();
        }
        if let Message::PipOwned(run_id, message) = message {
            let current = self.terminal_agents.runs.get(&run_id).is_some_and(|run| {
                !run.closing
                    && run.binding.live().ok().is_some_and(|source| {
                        self.agent_pane(source.session)
                            .is_some_and(|(_, pane, _)| pane.stream_generation == source.stream)
                    })
            });
            return if current && self.terminal_agents.pip_run_for_window(id) == Some(run_id) {
                self.update_terminal_agent(run_id, *message)
            } else {
                Task::none()
            };
        }
        if self.terminal_agents.pip_run_for_window(id).is_some() {
            return if matches!(message, Message::Close) {
                self.close_agent_pip(id).unwrap_or_else(Task::none)
            } else {
                Task::none()
            };
        }
        match message {
            Message::Zoom(view, increase) => {
                self.zoom_agent_font(id, view, increase);
                return Task::none();
            }
            Message::RememberActivityFont(remember) => {
                self.remember_agent_activity_font(id, remember);
                return Task::none();
            }
            Message::ActivityPanel(change) => {
                self.change_agent_activity_panel(id, change);
                return Task::none();
            }
            _ => {}
        }
        if let Message::Pip(message) = message {
            return self.agent_pip_action(id, message);
        }
        if matches!(
            message,
            Message::DesignAction(_) | Message::SelectPresentedRun(..)
        ) && let Some(run) = self.terminal_agents.runs.get_mut(&id)
        {
            run.presentation.update(
                design::Message::LogTable(design::log_table::Message::CloseMenu),
                run.activity.len(),
            );
        }
        if let Message::DesignAction(action) = message {
            return self.agent_design_action(id, action);
        }
        if let Message::SelectPresentedRun(epoch, selected) = message {
            return self.select_presented_agent_run(id, epoch, selected);
        }
        if let Message::Swarm(message) = message {
            return self.swarm_action(id, message);
        }
        if let Message::Workflow(message) = message {
            return self.workflow_action(id, message);
        }
        if matches!(
            message,
            Message::ChatFollowUp(..) | Message::ContinueInChat(_) | Message::DismissChatHandoff(_)
        ) {
            return self.agent_chat_action(id, message);
        }
        if matches!(
            message,
            Message::ConversationPrompt(..) | Message::ContinueConversation(_)
        ) {
            return self.agent_conversation_action(id, message);
        }
        if let Message::Design(design::Message::ConversationOutput(key)) = message {
            return self.toggle_conversation_output(id, key);
        }
        if let Message::Design(design::Message::EarlierConversationStep(key, surface, item)) =
            message
        {
            return self.earlier_conversation_step_action(id, key, surface, item);
        }
        let group = self.terminal_agents.swarm_for_member(id);
        if matches!(message, Message::Close) {
            return self.close_terminal_agent(id).unwrap_or_else(Task::none);
        }
        if let Message::Implement(epoch) = message {
            return self.implement_agent_plan(id, epoch);
        }
        if matches!(message, Message::Focus) {
            let source = self
                .terminal_agents
                .runs
                .get(&id)
                .filter(|run| !run.swarm && !run.closing)
                .and_then(|run| run.binding.live().ok());
            let owner = source.and_then(|source| {
                self.agent_pane(source.session)
                    .filter(|(_, pane, _)| pane.stream_generation == source.stream)
                    .map(|(owner, _, _)| owner)
            });
            return owner.map_or_else(Task::none, |owner| {
                self.focus_agent_surface(id, Some(owner))
            });
        }
        if matches!(message, Message::Copy) {
            let transcript = self
                .terminal_agents
                .runs
                .get(&id)
                .filter(|run| !run.swarm)
                .map(|run| {
                    run.activity
                        .iter()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("\n\n")
                });
            return transcript.map_or_else(Task::none, |text| self.write_clipboard(text));
        }
        let cursor = matches!(
            message,
            Message::Approve(_) | Message::ApproveRemaining(_) | Message::Cancel
        )
        .then(|| self.cursor_departure_binding(id))
        .flatten();
        let Some(mut run) = self.terminal_agents.runs.remove(&id) else {
            return Task::none();
        };
        if run.swarm && group.is_none() {
            return Task::none();
        }
        let before = run.phase;
        let before_epoch = run.epoch;
        let remember_mirror = matches!(message, Message::Start)
            && run.mirror_choice_edited
            && run.can_mirror_final_answer()
            && !run.binding.private();
        let start_requested = matches!(
            message,
            Message::Start | Message::StartFromShortcut | Message::StartPlanWithoutProbe
        );
        let task = self.agent_action(id, &mut run, message);
        if let Some(binding) = cursor
            && (run.phase != before || run.epoch != before_epoch)
        {
            self.begin_cursor_departure(binding);
        }
        run.sync_log_detail();
        let started = start_requested && run.epoch != before_epoch && run.active();
        let spotlight_submission = if start_requested {
            run.spotlight_submission.take()
        } else {
            None
        };
        if started {
            if remember_mirror
                && self.window_settings.agent_mirror_final_answer != Some(run.mirror_final_answer)
            {
                self.window_settings.agent_mirror_final_answer = Some(run.mirror_final_answer);
                let owner = self.current_run_pane(&run).ok().map(|(owner, _)| owner);
                self.save_window_settings(owner);
            }
            if let Some(submission) = spotlight_submission {
                self.show_spotlight_departure(submission, self.run_uses_spotlight_status(&run));
            }
            self.terminal_agents.next_run_order =
                self.terminal_agents.next_run_order.saturating_add(1);
            run.started_order = self.terminal_agents.next_run_order;
            if !run.swarm
                && let Ok(source) = run.binding.live()
            {
                run.chat_handoff_id = crate::private_files::nonce().ok();
                run.chat_follow_up.clear();
                run.conversation_prompt.clear();
                run.chat_handoff_dismissed = false;
                run.chat_handoff_pending = false;
                run.chat_handoff_elapsed_ms = None;
                run.chat_journal = None;
                if run.is_terminal_command_run() {
                    self.terminal_agents
                        .dismiss_finished_terminal_chat_offers(source);
                }
            }
        }
        if !run.swarm
            && !run.closing
            && (started
                || run.awaiting_input() && (before != run.phase || before_epoch != run.epoch))
            && let Ok(source) = run.binding.live()
            && self
                .agent_pane(source.session)
                .is_some_and(|(_, pane, _)| pane.stream_generation == source.stream)
        {
            self.terminal_agents.presented_runs.remove(&source.session);
            run.presentation.set_dock_hidden(false);
        }
        if let Some(history) = &run.inline {
            run.presentation.sync_status(
                history.status_transcript(),
                run.phase.finished(),
                run.awaiting_input(),
                std::time::Instant::now(),
            );
        }
        self.publish_agent_inline_history(&run);
        if run.phase.finished() && !before.finished() && !run.closing {
            self.publish_agent_answer(&run);
            self.terminal_agents.activity.capture(&mut run);
        }
        if before != run.phase
            && (run.phase.finished() || run.phase == Phase::PlanReady)
            && let Ok(source) = run.binding.live()
            && self
                .agent_pane(source.session)
                .is_some_and(|(_, pane, tab)| {
                    pane.stream_generation == source.stream && tab.incognito == source.private
                })
        {
            run.chat_handoff_elapsed_ms = run.agent_history_elapsed_ms();
            self.remember_chat_handoff(&mut run);
        }
        if run.closing
            && !run.phase.working()
            && !run.history.writing()
            && !run.activity_export.writing()
        {
            let workflow = self.close_run_workflow(id);
            self.retain_finished_agent_run(id, &mut run);
            let closed = Task::batch([
                self.close_agent_container(id, run.surface),
                self.follow_released_agent_pip(&mut run),
                workflow,
            ]);
            return if self.should_exit_after_window_close() {
                Task::batch([closed, self.quit()])
            } else {
                closed
            };
        }
        let notice = (!run.swarm && !run.closing && !run.binding.private())
            .then(|| {
                let target = run.binding.live().ok()?;
                Some((target.session, target.stream, run.phase.notice(before)?))
            })
            .flatten();
        self.terminal_agents.runs.insert(id, run);
        let followed = self.reconcile_agent_pip();
        let task = if followed.units() == 0 {
            task
        } else {
            Task::batch([task, followed])
        };
        if let Some(group) = group {
            Task::batch([task, self.advance_swarm(group)])
        } else if let Some((session, stream, notice)) = notice {
            let notice = if notice == super::terminal_notifications::AiRunNotice::Password {
                let epoch = self.terminal_agents.runs[&id].epoch;
                self.notify_agent_password(id, epoch, session, stream)
            } else {
                self.notify_agent_run(id, session, stream, notice)
            };
            if notice.units() == 0 {
                task
            } else {
                Task::batch([task, notice])
            }
        } else {
            task
        }
    }

    pub(super) fn close_terminal_agent(&mut self, id: window::Id) -> Option<Task<Desktop>> {
        if let Some(close) = self.close_workflow_window(id) {
            return Some(close);
        }
        if let Some(task) = self.close_agent_pip(id) {
            return Some(task);
        }
        if self.terminal_agents.swarms.contains_key(&id) {
            return Some(self.swarm_action(id, swarm::Message::Close));
        }
        if self.terminal_agents.runs.contains_key(&id) && self.hosted_tool_owner(id).is_some() {
            return Some(self.request_hosted_tool_close(id));
        }
        let run = self
            .terminal_agents
            .runs
            .get_mut(&id)
            .filter(|run| !run.swarm)?;
        if run.activity_export.writing() {
            run.closing = true;
            run.activity_export.cancel();
            return Some(Task::none());
        }
        if run.phase.working() || run.history.writing() {
            run.closing = true;
            run.stop("Cancelling the owned agent operation before closing…");
            self.publish_agent_inline_history(&self.terminal_agents.runs[&id]);
            return Some(Task::none());
        }
        let surface = run.surface;
        let workflow = self.close_run_workflow(id);
        let pip = if let Some(mut run) = self.terminal_agents.runs.remove(&id) {
            let finished = run.phase.finished();
            if run.active() {
                run.stop("Agent run cancelled.");
            }
            self.publish_agent_inline_history(&run);
            if finished {
                self.retain_finished_agent_run(id, &mut run);
            }
            self.follow_released_agent_pip(&mut run)
        } else {
            Task::none()
        };
        let closed = Task::batch([self.close_agent_container(id, surface), pip, workflow]);
        Some(if self.should_exit_after_window_close() {
            Task::batch([closed, self.quit()])
        } else {
            closed
        })
    }

    pub(super) fn cancel_terminal_agent_activity(&mut self, id: window::Id) -> Task<Desktop> {
        if self.terminal_agents.swarms.contains_key(&id) {
            self.swarm_action(id, swarm::Message::CancelAll)
        } else if self.terminal_agents.workflows.contains_key(&id) {
            self.workflow_action(id, workflow::Message::Cancel)
        } else {
            let cursor = self.cursor_departure_binding(id);
            self.terminal_agents.request_cancel(id);
            if let Some(run) = self.terminal_agents.runs.get(&id) {
                self.publish_agent_inline_history(run);
                if let Some(binding) = cursor {
                    self.begin_cursor_departure(binding);
                }
            }
            Task::none()
        }
    }

    pub(super) fn reconcile_terminal_agents(&mut self) -> Task<Desktop> {
        let pip = self.reconcile_agent_pip();
        for run in self.terminal_agents.runs.values() {
            if run.activity_export.writing() && self.agent_export_pane(run).is_err() {
                run.activity_export.cancel();
            }
        }
        let invalid: Vec<_> = self
            .terminal_agents
            .runs
            .iter()
            .filter_map(|(&id, run)| {
                if run.phase.finished() || run.cancel.requested() {
                    return None;
                }
                let available = if let Some(password) = &run.password {
                    self.revalidate_password_sudo(run, password)
                } else if let Some(terminal) = &run.sudo_terminal {
                    self.revalidate_sudo_terminal(run, terminal)
                } else if let Some(source) = run.binding.saved() {
                    self.saved_swarm_policy(source, run.mode, run.profile().is_some())
                        .map_err(str::to_owned)
                } else {
                    self.current_run_pane(run)
                        .map(|_| ())
                        .map_err(str::to_owned)
                };
                available.err().map(|error| (id, error))
            })
            .collect();
        for (id, error) in invalid {
            if let Some(run) = self.terminal_agents.runs.get_mut(&id) {
                run.stop(&error);
            }
            if let Some(run) = self.terminal_agents.runs.get(&id) {
                self.publish_agent_inline_history(run);
            }
        }
        let groups: Vec<_> = self.terminal_agents.swarms.keys().copied().collect();
        self.tick_agent_inline_history();
        let workflows = self.reconcile_agent_workflows();
        Task::batch(
            [pip, workflows]
                .into_iter()
                .chain(groups.into_iter().map(|id| self.advance_swarm(id))),
        )
    }
}

#[cfg(test)]
#[track_caller]
fn assert_only_agent_notice_task(task: Task<Desktop>, owner: window::Id) {
    use iced::futures::{StreamExt as _, executor::block_on};
    use iced_runtime::Action;
    use iced_runtime::window::Action as WindowAction;

    let units = task.units();
    assert!(units <= usize::from(cfg!(any(windows, target_os = "macos"))));
    if units == 0 {
        assert!(iced_runtime::task::into_stream(task).is_none());
        return;
    }
    let mut stream = iced_runtime::task::into_stream(task).expect("native notification task");
    assert!(matches!(
        block_on(stream.next()),
        Some(Action::Window(WindowAction::Run(id, _))) if id == owner
    ));
    assert!(block_on(stream.next()).is_none());
}
