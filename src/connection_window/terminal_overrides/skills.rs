use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

use iced::keyboard::{Key, key::Named};
use iced::widget::{Id, checkbox, column, container, scrollable, text};
use iced::{Element, Length, Task};
use iced_runtime::accessibility::{AccessibleNode, Action, NodeId, Role, control};

use crate::workspace::dialog_design::{
    self, accessibility,
    keyboard_table::{self, TableKey},
};

use super::Edit;

const LIST_NODE: NodeId = NodeId(290);

#[derive(Default)]
pub(super) struct Nodes(RefCell<BTreeMap<u64, NodeId>>);

impl Nodes {
    fn for_skill(&self, skill: u64) -> NodeId {
        static NEXT: AtomicU64 = AtomicU64::new(1 << 43);
        *self
            .0
            .borrow_mut()
            .entry(skill)
            .or_insert_with(|| NodeId(NEXT.fetch_add(1, Ordering::Relaxed)))
    }
}

pub(super) struct Row {
    pub id: u64,
    pub name: String,
    pub checked: bool,
    pub enabled: bool,
}

impl Row {
    fn checkbox(self) -> checkbox::Checkbox<'static, Edit> {
        let id = self.id;
        checkbox(self.checked).label(self.name).on_toggle_maybe(
            self.enabled
                .then_some(move |checked| Edit::AiSkill(id, checked)),
        )
    }
}

pub(super) fn local(rows: Vec<Row>) -> Element<'static, Edit> {
    if rows.is_empty() {
        return empty();
    }
    column(rows.into_iter().map(|row| row.checkbox().into()))
        .spacing(5)
        .into()
}

pub(super) fn ssh(
    list: Id,
    nodes: &Nodes,
    rows: Vec<Row>,
    cursor: Option<u64>,
) -> Element<'static, Edit> {
    if rows.is_empty() {
        return panel(list, empty());
    }
    let entries: Vec<_> = rows
        .iter()
        .map(|row| (row.id, row.checked, row.enabled))
        .collect();
    let selected = cursor
        .and_then(|id| entries.iter().position(|entry| entry.0 == id))
        .unwrap_or(0);
    let items = rows.into_iter().enumerate().map(|(index, row)| {
        let id = row_id(&list, row.id);
        let active = index == selected;
        let skill = row.id;
        let checked = row.checked;
        let mut node = accessibility::checked(Role::CheckBox, &row.name, checked);
        if row.enabled {
            node.add_action(Action::Click);
            node.add_action(Action::Focus);
            node.add_action(Action::ScrollIntoView);
        } else {
            node.set_disabled();
        }
        let content = container(row.checkbox().width(Length::Fill))
            .id(id)
            .padding([3, 4])
            .width(Length::Fill)
            .style(move |theme| dialog_design::table_row(theme, active, index % 2 != 0))
            .into();
        AccessibleNode::new(nodes.for_skill(skill), node, None)
            .with_parent(LIST_NODE)
            .wrap(content, move |request| match request.action {
                Action::Click => Some(Edit::AiSkill(skill, !checked)),
                Action::Focus | Action::ScrollIntoView => Some(Edit::AiSkillNavigate(skill)),
                _ => None,
            })
    });
    let content = column(items).into();
    let mut node = accessibility::named(Role::List, "Connection skills");
    node.add_action(Action::Focus);
    node.set_active_descendant(nodes.for_skill(entries[selected].0));
    let panel = control(
        panel(list.clone(), content),
        LIST_NODE,
        node,
        Some(list.clone()),
        |_| None,
    );
    let active = Cell::new(selected);
    keyboard_table::view_with_id(panel, list, move |key, modifiers, repeat| {
        if !modifiers.is_empty() {
            return TableKey::Ignored;
        }
        let selected = active.get();
        let index = match key {
            Key::Named(Named::ArrowDown) => (selected + 1).min(entries.len() - 1),
            Key::Named(Named::ArrowUp) => selected.saturating_sub(1),
            Key::Named(Named::Home) => 0,
            Key::Named(Named::End) => entries.len() - 1,
            Key::Named(Named::Space) => {
                let (id, checked, enabled) = entries[selected];
                return TableKey::Handled(
                    (enabled && !repeat).then_some(Edit::AiSkill(id, !checked)),
                );
            }
            _ => return TableKey::Ignored,
        };
        active.set(index);
        TableKey::Handled((index != selected).then_some(Edit::AiSkillNavigate(entries[index].0)))
    })
}

fn empty() -> Element<'static, Edit> {
    let label = "No matching skills";
    control(
        text(label).style(text::secondary).into(),
        NodeId(303),
        accessibility::named(Role::Label, label),
        None,
        |_| None,
    )
}

fn panel(list: Id, content: Element<'static, Edit>) -> Element<'static, Edit> {
    container(
        scrollable(container(content).width(Length::Fill).padding(8))
            .id(list)
            .height(200),
    )
    .width(Length::Fill)
    .style(container::bordered_box)
    .into()
}

fn row_id(list: &Id, id: u64) -> Id {
    Id::from(format!("connection-ai-skill/{list:?}/{id}"))
}

pub(super) fn reveal<Message: 'static>(page: Id, list: Id, id: u64) -> Task<Message> {
    let row = row_id(&list, id);
    iced::widget::operation::focus(list.clone())
        .chain(dialog_design::scroll::reveal_row(list.clone(), row.clone()))
        .chain(dialog_design::scroll::reveal_nested_row(page, list, row))
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced_runtime::accessibility::{ActionRequest, Dispatch, Snapshot, Toggled, TreeId};
    use iced_runtime::{UserInterface, user_interface::Cache};

    #[test]
    fn native_skill_rows_keep_identity_across_filtering_and_reject_inactive_actions() {
        let list = Id::unique();
        let nodes = Nodes::default();
        let marked = u64::MAX;
        let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, 16.0.into());
        let mut cache = Cache::default();
        let mut build = |filtered: Option<bool>, requested: Option<NodeId>| {
            let mut rows = Vec::new();
            if filtered.is_some() {
                rows.push(Row {
                    id: marked,
                    name: "Assigned fixture".into(),
                    checked: true,
                    enabled: true,
                });
            }
            if filtered == Some(false) {
                rows.push(Row {
                    id: 7,
                    name: "Unavailable assignment".into(),
                    checked: false,
                    enabled: false,
                });
            }
            let view: Element<'_, Edit> = iced::widget::keyed_column![(
                filtered,
                ssh(list.clone(), &nodes, rows, Some(marked))
            )]
            .into();
            let mut ui = UserInterface::build(
                view,
                iced::Size::new(500.0, 300.0),
                std::mem::take(&mut cache),
                &mut renderer,
            );
            let mut snapshot = Snapshot::default();
            ui.operate(&renderer, &mut snapshot);
            let matched = requested.is_some_and(|target_node| {
                let mut action = Dispatch::new(ActionRequest {
                    action: Action::Click,
                    target_node,
                    target_tree: TreeId::ROOT,
                    data: None,
                });
                ui.operate(&renderer, &mut action);
                action.finish().0
            });
            let mut messages = Vec::new();
            ui.update(
                &[iced::Event::Window(iced::window::Event::RedrawRequested(
                    std::time::Instant::now(),
                ))],
                iced::mouse::Cursor::Unavailable,
                &mut renderer,
                &mut iced::advanced::clipboard::Null,
                &mut messages,
            );
            cache = ui.into_cache();
            (snapshot.finish("Skill assignments", 1.0), matched, messages)
        };
        let (tree, _, _) = build(Some(false), None);
        let group = &tree
            .nodes
            .iter()
            .find(|(id, _)| *id == LIST_NODE)
            .unwrap()
            .1;
        let [assigned, disabled] = group.children() else {
            panic!("expected two rows");
        };
        let state = &tree.nodes.iter().find(|(id, _)| id == assigned).unwrap().1;
        assert_eq!(state.toggled(), Some(Toggled::True));
        assert_eq!(group.active_descendant(), Some(*assigned));
        assert!(!build(Some(false), Some(*disabled)).1);
        let (empty, matched, messages) = build(None, Some(*assigned));
        assert!(!matched && messages.is_empty());
        assert!(
            empty
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("No matching skills"))
        );
        let (filtered, matched, messages) = build(Some(true), Some(*disabled));
        assert!(!matched && messages.is_empty());
        assert!(filtered.nodes.iter().any(|(id, _)| id == assigned));
        assert!(!filtered.nodes.iter().any(|(id, _)| id == disabled));
        let (_, matched, messages) = build(Some(true), Some(*assigned));
        assert!(
            matched && matches!(messages.first(), Some(Edit::AiSkill(id, false)) if *id == marked)
        );
    }
}
