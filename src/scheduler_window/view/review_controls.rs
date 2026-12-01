use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

use iced::widget::{Id, button, checkbox, column, text, text_input};
use iced::{Element, Font};
use iced_runtime::accessibility::{self as native, Action, NodeId, Role};

use super::{Layout, Message};
use crate::workspace::dialog_design::{accessibility, keyboard_table};

#[derive(Default)]
pub(super) struct Nodes {
    instance: Option<u64>,
    labels: Vec<NodeId>,
    decisions: BTreeMap<&'static str, (Option<String>, NodeId)>,
}

fn new_node() -> NodeId {
    static NEXT: AtomicU64 = AtomicU64::new((1 << 52) + (1 << 48));
    NodeId(NEXT.fetch_add(1, Ordering::Relaxed))
}

#[derive(Clone, Copy)]
pub(in crate::scheduler_window) enum Heading {
    Review,
    Comparison,
    KnowledgeExcerpts,
    Web,
    ReviewedPublicTopic,
}

impl Heading {
    fn node(self, instance: u64) -> NodeId {
        NodeId((1 << 52) + 8 * instance + self as u64)
    }

    pub(super) fn focus(self, layout: &Layout, instance: u64) -> Id {
        widget_id(&layout.scope, self.node(instance))
    }
}

fn widget_id(scope: &Id, node: NodeId) -> Id {
    Id::from(format!("{scope:?}/review/{}", node.0))
}

pub(in crate::scheduler_window) struct Markup<'a> {
    scope: &'a Id,
    nodes: &'a RefCell<Nodes>,
    instance: u64,
    next_label: Cell<usize>,
}

impl<'a> Markup<'a> {
    pub(super) fn new(layout: &'a Layout, instance: u64) -> Self {
        let mut nodes = layout.agent_review_nodes.borrow_mut();
        if nodes.instance != Some(instance) {
            *nodes = Nodes {
                instance: Some(instance),
                ..Nodes::default()
            };
        }
        Self {
            scope: &layout.scope,
            nodes: &layout.agent_review_nodes,
            instance,
            next_label: Cell::new(0),
        }
    }

    pub(super) fn running(layout: &'a Layout) -> Self {
        Self {
            scope: &layout.running_web_root,
            nodes: &layout.running_web_nodes,
            instance: 0,
            next_label: Cell::new(0),
        }
    }

    pub(in crate::scheduler_window) fn heading(
        &self,
        label: impl Into<String>,
        heading: Heading,
    ) -> Element<'static, Message> {
        self.focusable_heading(label, self.heading_node(heading))
    }

    pub(super) fn heading_node(&self, heading: Heading) -> NodeId {
        heading.node(self.instance)
    }

    pub(super) fn focusable_heading<M: 'static>(
        &self,
        label: impl Into<String>,
        node_id: NodeId,
    ) -> Element<'static, M> {
        let id = widget_id(self.scope, node_id);
        let label = label.into();
        let mut node = accessibility::named(Role::Heading, &label);
        node.add_action(Action::Focus);
        let title = keyboard_table::view_with_id(
            text(label)
                .size(17)
                .wrapping(text::Wrapping::WordOrGlyph)
                .into(),
            id.clone(),
            |_, _, _| keyboard_table::TableKey::Ignored,
        );
        native::control(title, node_id, node, Some(id), |_| None)
    }

    pub(in crate::scheduler_window) fn paragraph<M: 'static>(
        &self,
        label: impl Into<String>,
        size: u32,
    ) -> Element<'static, M> {
        self.field(label.into(), size, None)
    }

    pub(in crate::scheduler_window) fn code<M: 'static>(
        &self,
        label: impl Into<String>,
        size: u32,
    ) -> Element<'static, M> {
        self.field(label.into(), size, Some(Font::MONOSPACE))
    }

    fn field<M: 'static>(
        &self,
        label: String,
        size: u32,
        font: Option<Font>,
    ) -> Element<'static, M> {
        let index = self.next_label.get();
        self.next_label.set(index + 1);
        let mut nodes = self.nodes.borrow_mut();
        if nodes.labels.len() == index {
            nodes.labels.push(new_node());
        }
        let id = nodes.labels[index];
        let node = accessibility::named(Role::Label, &label);
        let body = text(label).size(size).wrapping(text::Wrapping::WordOrGlyph);
        let body = if let Some(font) = font {
            body.font(font)
        } else {
            body
        };
        native::control(body.into(), id, node, None, |_| None)
    }

    pub(in crate::scheduler_window) fn cli_payload(
        &self,
        request: &crate::local_ai::cli::Request,
    ) -> Element<'static, Message> {
        let (label, payload) = request.primary();
        column![
            self.paragraph(label, 13),
            self.code(payload, 14),
            request.secondary().map(|input| column![
                self.paragraph("Exact UTF-8 user-prompt.txt", 13),
                self.code(input, 14),
            ]
            .spacing(4)),
        ]
        .spacing(4)
        .into()
    }

    pub(in crate::scheduler_window) fn decision<M: Clone + 'static>(
        &self,
        label: &'static str,
        ticket: Option<&str>,
        message: Option<M>,
    ) -> Element<'static, M> {
        let id = self.decision_node(label, ticket);
        accessibility::keyboard_press(
            button(label).on_press_maybe(message.clone()).into(),
            id.0,
            accessibility::named(Role::Button, label),
            widget_id(self.scope, id),
            message,
            true,
        )
    }

    pub(super) fn decision_focus(&self, label: &'static str, ticket: &str) -> Id {
        widget_id(self.scope, self.decision_node(label, Some(ticket)))
    }

    pub(super) fn input<'input, M: Clone + 'static>(
        &self,
        label: &'static str,
        ticket: &str,
        value: &'input str,
        edit: impl Fn(String) -> M + Clone + 'input,
        submit: Option<M>,
    ) -> Element<'input, M> {
        let node = self.decision_node(label, Some(ticket));
        let focus = widget_id(self.scope, node);
        accessibility::text_value(
            text_input(label, value)
                .id(focus.clone())
                .on_input(edit.clone())
                .on_submit_maybe(submit)
                .into(),
            node.0,
            label,
            focus,
            value,
            Some(edit),
        )
    }

    pub(super) fn toggle(
        &self,
        label: &'static str,
        ticket: &str,
        checked: bool,
        toggle: impl Fn(bool) -> Message + 'static,
    ) -> Element<'static, Message> {
        let id = self.decision_node(label, Some(ticket));
        let message = toggle(!checked);
        accessibility::keyboard_press(
            checkbox(checked).label(label).on_toggle(toggle).into(),
            id.0,
            accessibility::checked(Role::CheckBox, label, checked),
            widget_id(self.scope, id),
            Some(message),
            false,
        )
    }

    pub(super) fn decision_node(&self, label: &'static str, ticket: Option<&str>) -> NodeId {
        let mut nodes = self.nodes.borrow_mut();
        let (current, id) = nodes
            .decisions
            .entry(label)
            .or_insert_with(|| (ticket.map(str::to_owned), new_node()));
        if current.as_deref() != ticket {
            *current = ticket.map(str::to_owned);
            *id = new_node();
        }
        *id
    }
}
