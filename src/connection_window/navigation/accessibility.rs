//! Native controls share the visible results and actions of the Connection Manager.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

use iced::Element;
use iced::keyboard::Modifiers;
use iced_runtime::accessibility::{AccessibleNode, Action, NodeId, Role, control};

use super::{ConnectionWindow, Message, Navigation, RowKey, VisualRow};
use crate::workspace::dialog_design::accessibility;

const RESULTS: NodeId = NodeId(400);
const SEARCH: u64 = 401;

#[derive(Default)]
pub(super) struct Nodes {
    buttons: RefCell<BTreeMap<String, NodeId>>,
    rows: RefCell<BTreeMap<RowKey, NodeId>>,
}

fn next_node() -> NodeId {
    static NEXT: AtomicU64 = AtomicU64::new(1 << 44);
    NodeId(NEXT.fetch_add(1, Ordering::Relaxed))
}

impl Nodes {
    pub(super) fn button(&self, key: &str) -> NodeId {
        let mut nodes = self.buttons.borrow_mut();
        if let Some(&id) = nodes.get(key) {
            return id;
        }
        let id = next_node();
        nodes.insert(key.to_owned(), id);
        id
    }

    fn row(&self, key: &RowKey) -> NodeId {
        let mut nodes = self.rows.borrow_mut();
        if let Some(&id) = nodes.get(key) {
            return id;
        }
        let id = next_node();
        nodes.insert(key.clone(), id);
        id
    }
}

impl Navigation {
    pub(in crate::connection_window) fn accessible_search<'a>(
        &self,
        content: Element<'a, Message>,
        query: &str,
        enabled: bool,
    ) -> Element<'a, Message> {
        accessibility::text_value(
            content,
            SEARCH,
            "Search connections",
            self.search.clone(),
            query,
            enabled.then_some(Message::Search),
        )
    }

    pub(super) fn accessible_results<'a>(
        &self,
        content: Element<'a, Message>,
        active: Option<&RowKey>,
        enabled: bool,
    ) -> Element<'a, Message> {
        let mut node = accessibility::named(Role::List, "Connection results");
        if enabled {
            node.add_action(Action::Focus);
        } else {
            node.set_disabled();
        }
        if let Some(key) = active {
            node.set_active_descendant(self.native_nodes.row(key));
        }
        control(content, RESULTS, node, Some(self.tree.clone()), |_| None)
    }
}

impl ConnectionWindow {
    pub(in crate::connection_window) fn accessible_result<'a>(
        &self,
        row: &VisualRow<'_>,
        key: RowKey,
        content: Element<'a, Message>,
    ) -> Element<'a, Message> {
        let mut group = None;
        let name = match row {
            VisualRow::Connection(entry, _) => Cow::Borrowed(entry.name.as_str()),
            VisualRow::Shared(entry, _) => Cow::Borrowed(entry.connection.name.as_str()),
            VisualRow::Local(entry, _) => Cow::Borrowed(entry.name.as_str()),
            VisualRow::Serial(entry, _) => Cow::Owned(entry.display_name()),
            VisualRow::Telnet(entry, _) => Cow::Owned(entry.terminal_label()),
            VisualRow::Group {
                path, collapsed, ..
            }
            | VisualRow::SharedGroup {
                path, collapsed, ..
            } => {
                group = Some(*collapsed);
                Cow::Borrowed(path.rsplit('/').next().unwrap_or(path))
            }
        };
        let mut node = accessibility::named(Role::ListItem, &name);
        node.set_selected(self.selection.contains(&key));
        let toggle = group.and_then(|collapsed| {
            node.set_expanded(!collapsed);
            let message = match &key {
                RowKey::Group(path) => Message::ToggleGroup(path.clone()),
                RowKey::SharedGroup(path) => Message::ToggleSharedGroup(path.clone()),
                _ => return None,
            };
            (self.can_browse() && self.query.trim().is_empty()).then_some((
                if collapsed {
                    Action::Expand
                } else {
                    Action::Collapse
                },
                message,
            ))
        });
        if self.can_browse() {
            node.add_action(Action::Click);
            node.add_action(Action::Focus);
            node.add_action(Action::ScrollIntoView);
            if let Some((action, _)) = &toggle {
                node.add_action(*action);
            }
        } else {
            node.set_disabled();
        }
        AccessibleNode::new(self.navigation.native_nodes.row(&key), node, None)
            .with_parent(RESULTS)
            .wrap(content, move |request| match request.action {
                Action::Click => Some(Message::NavigateSelection(
                    key.clone(),
                    Modifiers::empty(),
                    false,
                )),
                Action::Focus | Action::ScrollIntoView => Some(Message::FocusAccessibleRow(
                    key.clone(),
                    request.action == Action::Focus,
                )),
                action => toggle
                    .as_ref()
                    .filter(|(supported, _)| *supported == action)
                    .map(|(_, message)| message.clone()),
            })
    }
}
