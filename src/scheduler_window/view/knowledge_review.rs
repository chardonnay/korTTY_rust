use iced::widget::{column, pick_list, row, text};
use iced::{Element, Length, Task};

use super::action_controls::Picker;
use super::review_controls::{Heading, Markup};
use super::{Layout, Message, SchedulerView};
use crate::workspace::terminal_agent::knowledge_review::{Message as KnowledgeMessage, Review};

const STORE: &str = "Knowledge store";
const RETRIEVE: &str = "Retrieve reviewed query";
const CANCEL: &str = "Cancel retrieval";

pub(super) fn view<'a>(
    layout: &Layout,
    markup: &Markup<'_>,
    review: &'a Review,
    preview: &str,
) -> Element<'a, Message> {
    let revision = review.revision();
    let (choices, selected) = review.choices();
    let picker = if review.busy() {
        let value = selected.to_string();
        Picker::Knowledge.read_only(STORE, &value, text(value.clone()).into())
    } else {
        let preview = preview.to_owned();
        Picker::Knowledge
            .bind(
                &layout.scope,
                STORE,
                pick_list(choices, Some(selected), move |choice| {
                    Message::ProposalKnowledge(
                        preview.clone(),
                        revision,
                        KnowledgeMessage::Select(choice.index),
                    )
                })
                .width(Length::Fill),
            )
            .into()
    };
    let mut body = column![row![text(STORE), picker].spacing(8)].spacing(5);
    if let Some(plan) = review.plan() {
        body = body
            .push(markup.paragraph(
                format!("Embedding destination · {} · {}", plan.endpoint, plan.model),
                13,
            ))
            .push(plan.qdrant_destination().map(|destination| {
                markup.paragraph(format!("Qdrant destination · {destination}"), 13)
            }))
            .push(markup.paragraph(
                if plan.qdrant_destination().is_some() {
                    "The embedding service receives the masked goal. Qdrant receives its vector and the index selection."
                } else {
                    "The embedding service receives the masked goal below."
                },
                13,
            ))
            .push(markup.code(review.query(), 13));
    }
    if let Some(retrieved) = review.retrieved() {
        body = body
            .push(markup.heading("Retrieved knowledge excerpts", Heading::KnowledgeExcerpts))
            .push(markup.code(retrieved.context(), 13))
            .push(markup.paragraph(
                "Review these excerpts before approving the model request.",
                13,
            ));
    } else if review.plan().is_some() {
        let (label, action) = if review.busy() {
            body = body.push(markup.paragraph("Retrieving reviewed knowledge…", 13));
            (CANCEL, KnowledgeMessage::Cancel)
        } else {
            (RETRIEVE, KnowledgeMessage::Retrieve)
        };
        body = body.push(markup.decision(
            label,
            Some(&control_ticket(preview, revision)),
            Some(Message::ProposalKnowledge(
                preview.to_owned(),
                revision,
                action,
            )),
        ));
    }
    body.into()
}

fn control_ticket(preview: &str, revision: u64) -> String {
    format!("{preview}/{revision}")
}

impl SchedulerView {
    pub(crate) fn focus_knowledge_store<M: Send + 'static>(&self) -> Task<M> {
        self.focus_action_form(Picker::Knowledge.focus(&self.layout.scope))
    }

    pub(crate) fn focus_knowledge_result<M: Send + 'static>(&self) -> Task<M> {
        let Some(review) = &self.agent_review else {
            return self.focus_agent_review_trigger();
        };
        let Some(model) = &review.model else {
            return Task::none();
        };
        let Some((knowledge, skills)) = model.knowledge.as_ref().zip(model.skills.as_ref()) else {
            return Task::none();
        };
        if knowledge.ready() {
            let heading = Heading::KnowledgeExcerpts;
            return self.focus_action_form(heading.focus(&self.layout, review.instance));
        }
        let stamp = control_ticket(&skills.preview, knowledge.revision());
        let markup = Markup::new(&self.layout, review.instance);
        let label = if knowledge.busy() { CANCEL } else { RETRIEVE };
        self.focus_action_form(markup.decision_focus(label, &stamp))
    }
}
