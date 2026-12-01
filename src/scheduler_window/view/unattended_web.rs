use iced::widget::column;
use iced::{Element, Task};

use super::review_controls::{Heading, Markup};
use super::{Message, SchedulerView};
use crate::scheduler_window::agent::{
    Review,
    web_lookup::{MAX_FOLLOWUP_LOOKUPS, MAX_MODEL_LOOKUPS_PER_TARGET},
};

const FRESH: &str = "Review a fresh web lookup at each start";
const TOPIC: &str = "Public research topic (up to 400 bytes)";
const FOLLOWUPS: &str = "Allow follow-up lookups";
const ENVIRONMENT: &str = "Search once for each target after its SSH probe";
const ROUNDS: &str = "Allow reviewed web searches after command batches";
const ROUND_PAGES: &str = "Allow reviewed webpage requests in these rounds";
const MODEL_TOOLS: &str = "Allow reviewed model web tools during a firing";

pub(super) fn view<'a>(markup: &Markup<'_>, review: &'a Review) -> Element<'a, Message> {
    let fresh = review
        .fresh_web_choice()
        .filter(|_| !review.unattended_web_draft_pending())
        .map(|(ticket, enabled)| {
            let current = ticket.to_owned();
            markup.toggle(FRESH, ticket, enabled, move |enabled| {
                Message::RequireFreshWeb(current.clone(), enabled)
            })
        });
    column![
        // Keep the topic's widget position stable when typing hides the fresh lookup option.
        column![fresh],
        (review.approval.requires_fresh_web() && review.approval.web_lookup().is_none()).then(|| {
            markup.paragraph("Each run waits in JobScheduler for you to review the web lookup and approve the excerpts before the model request.", 13)
        }),
        review.unattended_web_review().map(|(ticket, destination)| automatic(markup, review, ticket, destination)),
    ]
    .spacing(5)
    .into()
}

fn automatic<'a>(
    markup: &Markup<'_>,
    review: &'a Review,
    ticket: &str,
    destination: Option<String>,
) -> Element<'a, Message> {
    let topic = review.unattended_web_topic.as_str();
    let grant = review.approval.web_lookup();
    let reviewed = grant.is_some() && !review.unattended_web_draft_pending();
    let mut lookup = column![markup.paragraph("Automatic web lookup", 15)].spacing(6);
    if let Some(destination) = destination {
        let edit_ticket = ticket.to_owned();
        let toggle = |label, checked, action: fn(String, bool) -> Message| {
            let current = ticket.to_owned();
            markup.toggle(label, ticket, checked, move |enabled| {
                action(current.clone(), enabled)
            })
        };
        lookup = lookup
            .push(markup.paragraph("Enter only public information. At each start this profile uses the topic below to choose one query for the search integration. For LM Studio MCP, LM Studio carries out the allowed tool calls. Masked excerpts are reused in this run’s reviewed model requests, including its comparison if enabled.", 13))
            .push(markup.paragraph(format!("Query planner · {} · {}", review.approval.profile.model, review.approval.profile.destination), 13))
            .push(markup.paragraph(destination, 13))
            .push(markup.input(TOPIC, ticket, topic, move |topic| Message::EditUnattendedWebTopic(edit_ticket.clone(), topic), None))
            .push(toggle(FOLLOWUPS, review.unattended_web_followups, Message::EditUnattendedWebFollowups))
            .push(markup.paragraph(format!("Up to {MAX_FOLLOWUP_LOOKUPS} additional lookups per run."), 13));
        if review.unattended_web_followups {
            let page = review.unattended_web_page_destination();
            lookup = lookup.push(markup.paragraph(if page.is_some() {
                "After the first search, the planner receives only the public topic and masked excerpts from this run’s web results. It can search again, read a page linked in a search result from this run, or finish."
            } else {
                "After the first search, the planner receives only the public topic and masked excerpts from this run’s web results. It can search again or finish."
            }, 13));
            lookup = lookup.push(page.map(|page| markup.paragraph(page, 13)));
        }
        if review.supports_unattended_web_environment() {
            lookup = lookup
                .push(toggle(ENVIRONMENT, review.unattended_web_environment, Message::EditUnattendedWebEnvironment))
                .push(review.unattended_web_environment.then(|| markup.paragraph("After a successful reviewed SSH probe, the planner uses the public topic, operating system family, and kernel major and minor version to choose one search query for that target. The query goes to the search provider shown above. SSH identities, paths, raw command output, and other targets’ data are excluded.", 13)));
        }
        if review.supports_unattended_web_rounds() {
            lookup = lookup.push(toggle(
                ROUNDS,
                review.unattended_web_rounds,
                Message::EditUnattendedWebRounds,
            ));
            if review.unattended_web_rounds {
                let page = review.unattended_web_page_destination();
                lookup = lookup.push(markup.paragraph("After a completed command batch, the diagnostic model can propose one lookup for that target in the next round. Review the exact query or page URL before sending it and approve the returned excerpts before the model uses them.", 13));
                if page.is_some() || review.unattended_web_round_pages {
                    lookup = lookup.push(toggle(
                        ROUND_PAGES,
                        review.unattended_web_round_pages,
                        Message::EditUnattendedWebRoundPages,
                    ));
                }
                if review.unattended_web_round_pages {
                    lookup = lookup.push(markup.paragraph(page.unwrap_or_else(|| "The reviewed webpage reader is unavailable. Restore its settings or clear the webpage option.".into()), 13));
                }
            }
        }
        if review.supports_unattended_web_model_tools() || review.unattended_web_model_tools {
            lookup = lookup
                .push(toggle(MODEL_TOOLS, review.unattended_web_model_tools, Message::EditUnattendedWebModelTools))
                .push(review.unattended_web_model_tools.then(|| markup.paragraph(format!("Up to {MAX_MODEL_LOOKUPS_PER_TARGET} Tavily searches or webpage requests per target and firing. Review each exact request and then its excerpts."), 13)));
        }
        let label = if reviewed {
            "Review research topic again"
        } else {
            "Review research topic"
        };
        lookup = lookup.push(
            markup.decision(
                label,
                Some(ticket),
                (!topic.is_empty())
                    .then(|| Message::ReviewUnattendedWeb(ticket.to_owned(), topic.to_owned())),
            ),
        );
    } else {
        lookup = lookup.push(markup.paragraph("The approved search provider is unavailable. Restore its settings or remove automatic web lookup.", 13));
    }
    if let Some(grant) = grant {
        lookup = lookup
            .push(markup.heading(format!("Reviewed public topic · {}", grant.public_topic()), Heading::ReviewedPublicTopic))
            .push(grant.allows_followups().then(|| markup.paragraph(format!("Reviewed scope · Initial search and up to {MAX_FOLLOWUP_LOOKUPS} follow-up lookups"), 13)))
            .push(grant.allows_environment_lookup().then(|| markup.paragraph("Reviewed scope · One additional search per target after its SSH probe", 13)))
            .push(grant.allows_round_lookup().then(|| markup.paragraph(if grant.allows_round_page() {
                "Reviewed scope · One search or webpage proposal per target in a later round after a command batch"
            } else {
                "Reviewed scope · One search proposal per target in a later round after a command batch"
            }, 13)))
            .push(grant.allows_model_tools().then(|| markup.paragraph("Reviewed scope · Model web tools require approval of each request and its excerpts", 13)));
    }
    if grant.is_some() || review.unattended_web_draft_pending() {
        lookup = lookup.push(markup.decision(
            "Remove automatic lookup",
            Some(ticket),
            Some(Message::RemoveUnattendedWeb(ticket.to_owned())),
        ));
    }
    lookup.into()
}

enum Focus {
    Control(&'static str),
    ReviewedTopic,
    Removed,
}

pub(crate) struct FocusChange {
    before: String,
    target: Focus,
}

impl SchedulerView {
    pub(crate) fn prior_unattended_web_focus(&self, message: &Message) -> Option<FocusChange> {
        let (ticket, target) = match message {
            Message::RequireFreshWeb(ticket, _) => (ticket, Focus::Control(FRESH)),
            Message::EditUnattendedWebFollowups(ticket, _) => (ticket, Focus::Control(FOLLOWUPS)),
            Message::EditUnattendedWebEnvironment(ticket, _) => {
                (ticket, Focus::Control(ENVIRONMENT))
            }
            Message::EditUnattendedWebRounds(ticket, _) => (ticket, Focus::Control(ROUNDS)),
            Message::EditUnattendedWebRoundPages(ticket, _) => {
                (ticket, Focus::Control(ROUND_PAGES))
            }
            Message::EditUnattendedWebModelTools(ticket, _) => {
                (ticket, Focus::Control(MODEL_TOOLS))
            }
            Message::ReviewUnattendedWeb(ticket, _) => (ticket, Focus::ReviewedTopic),
            Message::RemoveUnattendedWeb(ticket) => (ticket, Focus::Removed),
            _ => return None,
        };
        (self.firing_review_ticket() == Some(ticket)).then(|| FocusChange {
            before: ticket.clone(),
            target,
        })
    }

    pub(crate) fn focus_after_unattended_web<M: Send + 'static>(
        &self,
        change: Option<FocusChange>,
    ) -> Task<M> {
        let Some(change) = change else {
            return Task::none();
        };
        let Some(review) = &self.agent_review else {
            return Task::none();
        };
        let Some(ticket) = review
            .firing_review_ticket()
            .filter(|ticket| *ticket != change.before)
        else {
            return Task::none();
        };
        match change.target {
            Focus::ReviewedTopic => self.focus_action_form(
                Heading::ReviewedPublicTopic.focus(&self.layout, review.instance),
            ),
            Focus::Removed => self.focus_unattended_topic(),
            Focus::Control(label) => {
                let markup = Markup::new(&self.layout, review.instance);
                self.focus_action_form(markup.decision_focus(label, ticket))
            }
        }
    }

    pub(crate) fn focus_unattended_topic<M: Send + 'static>(&self) -> Task<M> {
        let Some(review) = &self.agent_review else {
            return Task::none();
        };
        let Some((ticket, Some(_))) = review.unattended_web_review() else {
            return self.focus_agent_review();
        };
        let markup = Markup::new(&self.layout, review.instance);
        self.focus_action_form(markup.decision_focus(TOPIC, ticket))
    }
}
