use iced::keyboard::{Key, key::Named};
use iced::widget::{Id, column, container, row, rule, scrollable, space};
use iced::{Element, Length, Task};
use iced_runtime::accessibility::{self as native, Live, Role};

use super::review_controls::{Heading, Markup};
use super::{Control, Message, Page, SchedulerView};
use crate::workspace::dialog_design;
use crate::workspace::terminal_ai::web::{Lookup, Message as Web, State};

const OPEN: &str = "Web search…";
const REMOVE: &str = "Remove web excerpts";
const CANCEL: &str = "Cancel web request";
const CLOSE: &str = "Close web search";
const REOPEN: &str = "Review fresh web request…";
const HEADING: &str = "Running web review heading";

#[derive(Clone, Copy)]
pub(crate) enum RunningWebKind {
    Fresh,
    Round { page_allowed: bool },
    ModelTool,
}

pub(crate) struct RunningWebReview<'a> {
    pub(crate) kind: RunningWebKind,
    pub(crate) stamp: String,
    pub(crate) title: String,
    pub(crate) target: Option<String>,
    pub(crate) topic: Option<&'a str>,
    pub(crate) status: Option<&'a str>,
    pub(crate) state: &'a State,
}

fn input_label(lookup: Lookup) -> &'static str {
    match lookup {
        Lookup::Search => "Web search query",
        Lookup::Page => "Webpage URL",
    }
}

fn stamp(preview: &str, revision: u64) -> String {
    format!("{preview}/{revision}")
}

pub(super) fn trigger(
    markup: &Markup<'_>,
    state: &State,
    preview: &str,
    revision: u64,
) -> Element<'static, Message> {
    let (label, message) = if state.included().is_some() {
        (REMOVE, Web::Close)
    } else {
        (OPEN, Web::Open)
    };
    markup.decision(
        label,
        Some(&stamp(preview, revision)),
        Some(Message::ProposalWeb(preview.to_owned(), revision, message)),
    )
}

pub(super) fn view<'a>(
    markup: &Markup<'_>,
    state: &'a State,
    preview: &str,
    revision: u64,
) -> Element<'a, Message> {
    let stamp = stamp(preview, revision);
    let preview = preview.to_owned();
    let action = move |message| Message::ProposalWeb(preview.clone(), revision, message);
    let cancel = action(Web::Close);
    let content = controls(markup, state, &stamp, None, action);
    dialog_design::on_unhandled_key_press(content, move |key, modifiers| {
        (*key == Key::Named(Named::Escape) && modifiers.is_empty()).then(|| cancel.clone())
    })
}

fn close_label(kind: Option<RunningWebKind>, state: &State) -> &'static str {
    match kind {
        Some(RunningWebKind::Round { .. }) => "Skip lookup",
        Some(RunningWebKind::ModelTool) => "Decline tool",
        _ if matches!(state, State::Pending { .. }) => CANCEL,
        _ => CLOSE,
    }
}

fn controls<'a, M: Clone + 'static>(
    markup: &Markup<'_>,
    state: &'a State,
    stamp: &str,
    kind: Option<RunningWebKind>,
    action: impl Fn(Web) -> M + Clone + 'a,
) -> Element<'a, M> {
    let button = |label: &'static str, message: Option<Web>| {
        markup.decision(label, Some(stamp), message.map(&action))
    };
    let (heading, body) = match state {
        State::Draft(scope, draft, lookup) => {
            let page = *lookup == Lookup::Page;
            let can_switch = !matches!(
                kind,
                Some(RunningWebKind::Round {
                    page_allowed: false
                })
            ) && scope.page_review().is_some();
            let switches = can_switch.then(|| {
                row![
                    button("Search by query", page.then_some(Web::PageMode(false))),
                    button("Read a webpage", (!page).then_some(Web::PageMode(true))),
                ]
                .spacing(6)
                .wrap()
            });
            let review = if page {
                "Review page request"
            } else if matches!(kind, Some(RunningWebKind::Round { .. })) {
                "Review public query"
            } else {
                "Review search"
            };
            let submit = action(Web::Review);
            let edit = action.clone();
            let input = markup.input(
                input_label(*lookup),
                stamp,
                draft,
                move |value| edit(Web::Edit(value)),
                Some(submit),
            );
            (
                "Web search",
                column![
                    switches,
                    page.then(|| markup.paragraph(
                        "Query parameters and fragments are removed before review.",
                        13
                    )),
                    input,
                    button(review, Some(Web::Review)),
                ]
                .spacing(6),
            )
        }
        State::Reviewed(scope, query, lookup) => {
            let page = *lookup == Lookup::Page;
            let destination = if page {
                scope.page_review().unwrap_or_default()
            } else {
                scope.search_review()
            };
            let label = if page {
                "Exact webpage URL sent to the provider"
            } else {
                "Exact masked query"
            };
            let send = if page { "Request page" } else { "Send search" };
            ("Review web request", column![
                markup.paragraph(destination, 14),
                (!page && scope.search_uses_server_default_model()).then(|| markup.paragraph("The server selects the model for this search.", 13)),
                page.then(|| markup.paragraph("The provider may follow redirects when retrieving the page.", 13)),
                (!page && !scope.uses_direct_tools()).then(|| markup.paragraph("LM Studio can call the listed tools with model-generated arguments from this query. Installed plugins use their LM Studio configuration.", 13)),
                markup.paragraph(label, 13),
                markup.code(query, 14),
                row![button("Edit", Some(Web::Back)), button(send, Some(Web::Send))].spacing(6).wrap(),
            ].spacing(6))
        }
        State::Pending { .. } => (
            "Web request in progress",
            column![markup.paragraph("Waiting for web results…", 14)],
        ),
        State::Results(_, results) => {
            let mut body = column![].spacing(8);
            for (source, excerpt) in results.review_rows() {
                body = body.push(
                    column![markup.paragraph(source, 14), markup.paragraph(excerpt, 14)].spacing(4),
                );
            }
            if results.is_empty() {
                body = body.push(markup.paragraph("No usable excerpts were returned.", 14));
            }
            body = body.push(button(
                if matches!(kind, Some(RunningWebKind::ModelTool)) {
                    "Return excerpts to model"
                } else {
                    "Use excerpts in next AI review"
                },
                (!results.is_empty()).then_some(Web::Include),
            ));
            ("Review web excerpts", body)
        }
        State::Closed => ("Web search", column![button(REOPEN, Some(Web::Open))]),
        State::Included(..) => unreachable!("only a pending review is rendered"),
    };
    let node = if kind.is_some() {
        markup.decision_node(HEADING, Some(stamp))
    } else {
        markup.heading_node(Heading::Web)
    };
    column![
        markup.focusable_heading(heading, node),
        body,
        state
            .active()
            .then(|| button(close_label(kind, state), Some(Web::Close))),
    ]
    .spacing(8)
    .into()
}

impl SchedulerView {
    pub(crate) fn focus_proposal_web<M: Send + 'static>(&self) -> Task<M> {
        let Some(review) = &self.agent_review else {
            return self.focus_agent_review_trigger();
        };
        let Some((web, skills)) = review
            .model
            .as_ref()
            .and_then(|model| model.web.as_ref().zip(model.skills.as_ref()))
        else {
            return Task::none();
        };
        let markup = Markup::new(&self.layout, review.instance);
        let stamp = stamp(&skills.preview, web.revision);
        let widget = match &web.state {
            State::Draft(_, _, lookup) => markup.decision_focus(input_label(*lookup), &stamp),
            State::Reviewed(..) | State::Results(..) => {
                Heading::Web.focus(&self.layout, review.instance)
            }
            State::Pending { .. } => markup.decision_focus(CANCEL, &stamp),
            State::Closed => markup.decision_focus(OPEN, &stamp),
            State::Included(..) => markup.decision_focus(REMOVE, &stamp),
        };
        self.focus_action_form(widget)
    }
}

impl SchedulerView {
    pub(crate) fn can_show_running_web(&self) -> bool {
        self.confirm.is_none()
            && self.hosted_close.is_none()
            && self.directory_browser.is_none()
            && self.ownership_review.is_none()
            && self.target_picker().is_none()
            && !self.close_pending()
    }

    pub(crate) fn running_web_panel<'a, M: Clone + 'static>(
        &'a self,
        review: RunningWebReview<'a>,
        action: impl Fn(Web) -> M + Clone + 'a,
        cancel_run: Option<M>,
    ) -> Element<'a, M> {
        let markup = Markup::running(&self.layout);
        let RunningWebReview {
            kind,
            stamp,
            title,
            target,
            topic,
            status,
            state,
        } = review;
        let announcement = |value: &str, size, label, identity: &str| {
            let mut node = dialog_design::accessibility::named(Role::Status, value);
            node.set_live(Live::Polite);
            native::control(
                iced::widget::text(value.to_owned()).size(size).into(),
                markup.decision_node(label, Some(identity)),
                node,
                None,
                |_| None,
            )
        };
        let context = column![
            announcement(&title, 17, "Running web review context", &title),
            target.map(|target| markup.paragraph(target, 13)),
        ]
        .spacing(2)
        .padding([6, 12]);
        let content = column![
            topic.map(|topic| markup.paragraph(format!("Reviewed public topic · {topic}"), 13)),
            markup.paragraph(match kind {
                RunningWebKind::Fresh => "Review the lookup and excerpts before this run's model requests start.",
                RunningWebKind::Round { .. } => "Review the public request and excerpts before the next model request for this target.",
                RunningWebKind::ModelTool => "Review the exact request and excerpts before returning a tool result to the model.",
            }, 13),
            status.map(|value| announcement(value, 13, "Running web review status", &stamp)),
            controls(&markup, state, &stamp, Some(kind), action),
            cancel_run.map(|message| markup.decision("Cancel run", Some(&stamp), Some(message))),
        ]
        .spacing(8)
        .padding(12);
        // A superseded run or phase must not inherit input focus or a pressed button.
        use dialog_design::keyboard_table::{self, TableKey};
        let content = keyboard_table::control_with_id_enabled(
            content.into(),
            Id::from(stamp),
            false,
            |_, _, _| TableKey::Ignored,
        );
        let panel = scrollable(content)
            .id(self.layout.running_web_scroll.clone())
            .width(Length::Fill)
            .height(Length::Fill);
        let panel = dialog_design::focus::reveal_native_focus(
            container(panel)
                .id(self.layout.running_web_panel.clone())
                .into(),
            self.layout.running_web_panel.clone(),
            self.layout.running_web_scroll.clone(),
        );
        column![context, panel].height(Length::Fill).into()
    }

    pub(crate) fn with_running_web_panel<'a, M: 'a>(
        &self,
        panel: Option<Element<'a, M>>,
        scheduler: Element<'a, M>,
        traverse: impl Fn(bool) -> M + 'a,
    ) -> Element<'a, M> {
        let showing = panel.is_some();
        let height = if showing {
            Length::FillPortion(2)
        } else {
            Length::Fixed(0.0)
        };
        // Keep the Scheduler body at the same position in the widget tree.
        let body = column![
            container(panel.unwrap_or_else(|| space::vertical().into())).height(height),
            rule::horizontal(if showing { 1.0 } else { 0.0 }),
            container(scheduler).height(Length::FillPortion(3)),
        ]
        .height(Length::Fill);
        dialog_design::on_key_press(
            container(body)
                .id(self.layout.running_web_root.clone())
                .into(),
            move |key, modifiers| {
                (showing
                    && *key == Key::Named(Named::Tab)
                    && !modifiers.control()
                    && !modifiers.logo()
                    && !modifiers.alt())
                .then(|| traverse(modifiers.shift()))
            },
        )
    }

    pub(crate) fn focus_running_web<M: Send + 'static>(
        &self,
        review: &RunningWebReview<'_>,
        only_if_vacant: bool,
    ) -> Task<M> {
        let markup = Markup::running(&self.layout);
        let label = match review.state {
            State::Draft(_, _, lookup) => input_label(*lookup),
            State::Reviewed(..) | State::Results(..) => HEADING,
            State::Pending { .. } => close_label(Some(review.kind), review.state),
            State::Closed => REOPEN,
            State::Included(..) => return Task::none(),
        };
        let widget = markup.decision_focus(label, &review.stamp);
        let root = self.layout.running_web_root.clone();
        let focus = if only_if_vacant {
            dialog_design::focus::restore_if_vacant(
                root.clone(),
                widget,
                std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)),
            )
        } else {
            use iced::advanced::widget::operation::{focusable, scope};
            iced_runtime::task::effect(iced_runtime::Action::widget(scope(
                root.clone(),
                focusable::focus(widget),
            )))
        };
        focus.chain(dialog_design::scroll::reveal_focused(
            self.layout.running_web_panel.clone(),
            self.layout.running_web_scroll.clone(),
        ))
    }

    pub(crate) fn restore_after_running_web<M: Send + 'static>(&self) -> Task<M> {
        let tab = match self.page {
            Page::Job => Control::JobTab,
            Page::Action => Control::ActionTab,
            Page::Journal => Control::JournalTab,
            Page::Diagram => Control::Diagram,
        };
        dialog_design::focus::restore_if_vacant(
            self.layout.scope.clone(),
            tab.focus(&self.layout),
            std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)),
        )
    }
}
