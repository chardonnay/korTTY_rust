use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::{
    Id, button, column, container, mouse_area, row, rule, scrollable, space, text, text_input,
};
use iced::{Alignment, Element, Length, Task, Theme};
use iced_runtime::accessibility::{AccessibleNode, Action, Live, NodeId, Role};
use sha2::{Digest, Sha256};

use super::{ConnectionChoice, ConnectionGroup, connection::MAX_SELECTED_GROUPS};
use crate::workspace::dialog_design::{
    self, accessibility,
    keyboard_table::{self, TableKey},
};

mod tree;
const MAX_SELECTION: usize = kortty_jobs::MAX_SWARM_TARGETS + MAX_SELECTED_GROUPS;
const TREE: NodeId = NodeId(2);
const SEARCH_NODE: u64 = 3;
const SUMMARY: NodeId = NodeId(4);
const EMPTY: NodeId = NodeId(5);
const STATUS: NodeId = NodeId(6);
pub(super) const OPENER_NODE: u64 = 700;
pub(super) const OPENER_LABEL: &str = "Choose multiple saved targets…";

pub(super) fn opener_id() -> Id {
    Id::from("scheduler-target-picker-opener")
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Choice {
    Connection(ConnectionChoice),
    Group(ConnectionGroup),
}

impl Choice {
    fn key(&self) -> String {
        let value = match self {
            Self::Connection(ConnectionChoice::Saved { reference, .. }) => {
                format!("connection:{reference:?}")
            }
            Self::Connection(ConnectionChoice::Manual) => "manual".into(),
            Self::Group(group) => format!("group:{group:?}"),
        };
        format!("scheduler-target-{:x}", Sha256::digest(value.as_bytes()))
    }
}

#[derive(Clone, Debug)]
pub enum Event {
    Open,
    Close,
    Focus,
    Traverse(bool),
    RowKey(String, Named, Modifiers),
    FirstRow,
    AllRows,
    Click(Choice),
    Accept(Choice),
    Expand(String),
    Search(String),
    Select(Choice, bool),
    Clear,
    Apply,
}

pub(crate) struct Picker {
    query: String,
    selected: Vec<Choice>,
    collapsed: BTreeSet<String>,
    anchor: Option<Choice>,
    pub(crate) modifiers: Modifiers,
    scope: Id,
    scroll: Id,
    search: Id,
    pending_focus: Option<Id>,
    accessible_rows: RefCell<BTreeMap<String, NodeId>>,
}

impl Default for Picker {
    fn default() -> Self {
        Self {
            query: String::new(),
            selected: Vec::new(),
            collapsed: BTreeSet::new(),
            anchor: None,
            modifiers: Modifiers::default(),
            scope: Id::unique(),
            scroll: Id::unique(),
            search: Id::unique(),
            pending_focus: None,
            accessible_rows: RefCell::default(),
        }
    }
}

impl Picker {
    pub(super) fn new(selected: Vec<Choice>) -> Self {
        Self {
            selected,
            ..Self::default()
        }
    }

    pub(super) fn selected(&self) -> &[Choice] {
        &self.selected
    }

    pub(super) fn search(&mut self, query: String) {
        self.query = query[..query.floor_char_boundary(query.len().min(512))].into();
    }

    pub(super) fn select(&mut self, choice: Choice, selected: bool) {
        if selected {
            if self.selected.len() < MAX_SELECTION && !self.selected.contains(&choice) {
                self.selected.push(choice);
            }
        } else {
            self.selected.retain(|entry| *entry != choice);
        }
    }

    pub(super) fn clear(&mut self) {
        self.selected.clear();
        self.anchor = None;
    }

    pub(super) fn expand(&mut self, key: String) {
        if !self.collapsed.remove(&key) {
            self.collapsed.insert(key);
        }
    }

    fn choose(&mut self, choice: Choice, visible: &[tree::Row], modifiers: Modifiers) {
        let multiple = modifiers.command();
        if modifiers.shift()
            && let Some(anchor) = &self.anchor
            && let (Some(start), Some(end)) = (
                visible
                    .iter()
                    .position(|row| row.choice.as_ref() == Some(anchor)),
                visible
                    .iter()
                    .position(|row| row.choice.as_ref() == Some(&choice)),
            )
        {
            let choices: Vec<_> = visible[start.min(end)..=start.max(end)]
                .iter()
                .filter_map(|row| row.choice.clone())
                .collect();
            if !multiple {
                self.selected.clear();
            }
            for choice in choices {
                self.select(choice, true);
            }
        } else {
            if multiple {
                let selected = !self.selected.contains(&choice);
                self.select(choice.clone(), selected);
            } else {
                self.selected.clear();
                self.select(choice.clone(), true);
            }
            self.anchor = Some(choice);
        }
    }

    pub(super) fn click(&mut self, choice: Choice, rows: &[tree::Row]) {
        self.pending_focus = Some(Id::from(choice.key()));
        self.choose(choice, rows, self.modifiers);
    }

    pub(super) fn key(
        &mut self,
        key: &str,
        action: Named,
        modifiers: Modifiers,
        rows: &[tree::Row],
    ) {
        let Some(index) = rows.iter().position(|row| row.key == key) else {
            return;
        };
        let target = match action {
            Named::ArrowUp => index.saturating_sub(1),
            Named::ArrowDown => (index + 1).min(rows.len().saturating_sub(1)),
            Named::Home => 0,
            Named::End => rows.len().saturating_sub(1),
            Named::ArrowLeft | Named::ArrowRight => {
                if rows[index].branch {
                    if action == Named::ArrowLeft {
                        self.collapsed.insert(key.into());
                    } else {
                        self.collapsed.remove(key);
                    }
                }
                return;
            }
            Named::Space => {
                if let Some(choice) = &rows[index].choice {
                    self.select(choice.clone(), !self.selected.contains(choice));
                    self.anchor = Some(choice.clone());
                }
                return;
            }
            _ => return,
        };
        self.pending_focus = Some(Id::from(rows[target].key.clone()));
        if (!modifiers.command() || modifiers.shift())
            && let Some(choice) = &rows[target].choice
        {
            self.choose(choice.clone(), rows, modifiers);
        }
    }

    pub(crate) fn focus_search<Message: Send + 'static>(&self) -> Task<Message> {
        self.focus_widget(self.search.clone())
    }

    pub(crate) fn traverse<Message: Send + 'static>(&self, backwards: bool) -> Task<Message> {
        use iced::advanced::widget::operation::{focusable, scope};
        let action = if backwards {
            iced_runtime::Action::widget(scope(self.scope.clone(), focusable::focus_previous()))
        } else {
            iced_runtime::Action::widget(scope(self.scope.clone(), focusable::focus_next()))
        };
        iced_runtime::task::effect(action).chain(self.reveal())
    }

    pub(crate) fn take_focus<Message: Send + 'static>(&mut self) -> Task<Message> {
        self.pending_focus
            .take()
            .map_or_else(Task::none, |id| self.focus_widget(id).chain(self.reveal()))
    }

    fn focus_widget<Message: Send + 'static>(&self, id: Id) -> Task<Message> {
        use iced::advanced::widget::operation::{focusable, scope};
        iced_runtime::task::effect(iced_runtime::Action::widget(scope(
            self.scope.clone(),
            focusable::focus(id),
        )))
    }

    fn reveal<Message: Send + 'static>(&self) -> Task<Message> {
        dialog_design::scroll::reveal_focused(self.scope.clone(), self.scroll.clone())
    }

    pub(super) fn matching<'a>(
        &'a self,
        connections: &'a [ConnectionChoice],
        groups: &'a [ConnectionGroup],
        paths: &'a BTreeMap<u64, String>,
    ) -> impl Iterator<Item = (Choice, String)> + 'a {
        let query = self.query.trim().to_lowercase();
        let group_query = query.clone();
        let connections = connections.iter().filter_map(move |choice| {
            let ConnectionChoice::Saved { reference, name } = choice else {
                return None;
            };
            let group = paths.get(&reference.id).map_or("", String::as_str);
            (query.is_empty()
                || [name.as_str(), reference.target.host.as_str(), group]
                    .iter()
                    .any(|field| field.to_lowercase().contains(&query)))
            .then(|| {
                let label = if group.is_empty() {
                    choice.to_string()
                } else {
                    format!("{choice} · {group}")
                };
                (Choice::Connection(choice.clone()), label)
            })
        });
        let groups = groups.iter().filter_map(move |group| {
            let label = group.to_string();
            label
                .to_lowercase()
                .contains(&group_query)
                .then(|| (Choice::Group(group.clone()), format!("Group · {label}")))
        });
        connections.chain(groups)
    }

    pub(super) fn rows(
        &self,
        connections: &[ConnectionChoice],
        groups: &[ConnectionGroup],
        paths: &BTreeMap<u64, String>,
    ) -> Vec<tree::Row> {
        tree::rows(self, connections, groups, paths)
    }

    fn row_node(&self, key: &str) -> NodeId {
        let mut rows = self.accessible_rows.borrow_mut();
        let next = NodeId(16 + 2 * rows.len() as u64);
        *rows.entry(key.into()).or_insert(next)
    }

    fn accessible_row<'a>(
        &self,
        element: Element<'a, Event>,
        item: tree::Row,
        parent: NodeId,
        id: NodeId,
        selected: bool,
        allowed: bool,
    ) -> Element<'a, Event> {
        let mut node = accessibility::named(Role::TreeItem, &item.label);
        node.set_level(item.depth);
        node.add_action(Action::Focus);
        if let Some(detail) = item.detail {
            node.set_description(detail);
        } else if let Some(count) = item.count {
            node.set_description(format!("{count} saved SSH targets"));
        }
        let toggle = item.choice.map(|choice| {
            node.set_selected(selected);
            if allowed {
                node.add_action(Action::Click);
            }
            Event::Select(choice, !selected)
        });
        #[cfg(target_os = "macos")]
        let element = {
            let mut cell = accessibility::named(Role::Cell, &item.label);
            let action = toggle.clone().filter(|_| allowed);
            if action.is_some() {
                cell.add_action(Action::Click);
            }
            AccessibleNode::new(NodeId(id.0 + 1), cell, None)
                .with_parent(id)
                .wrap(element, move |request| {
                    if request.action == Action::Click {
                        action.clone()
                    } else {
                        None
                    }
                })
        };
        if item.branch {
            let filtered = !self.query.trim().is_empty();
            let expanded = filtered || !self.collapsed.contains(&item.key);
            node.set_expanded(expanded);
            if allowed && !filtered {
                node.add_action(if expanded {
                    Action::Collapse
                } else {
                    Action::Expand
                });
            }
        }
        let focus = Id::from(item.key.clone());
        AccessibleNode::new(id, node, Some(focus))
            .with_parent(parent)
            .wrap(element, move |request| match request.action {
                Action::Click => toggle.clone(),
                Action::Expand | Action::Collapse => Some(Event::RowKey(
                    item.key.clone(),
                    if request.action == Action::Expand {
                        Named::ArrowRight
                    } else {
                        Named::ArrowLeft
                    },
                    Modifiers::empty(),
                )),
                _ => None,
            })
    }

    pub(super) fn view(
        &self,
        connections: &[ConnectionChoice],
        groups: &[ConnectionGroup],
        paths: &BTreeMap<u64, String>,
        allowed: bool,
        status: Option<&str>,
    ) -> Element<'_, Event> {
        let rows = self.rows(connections, groups, paths);
        let mut list = column![].spacing(1);
        if rows.is_empty() {
            let message = "No matching saved targets";
            list = list.push(
                AccessibleNode::new(EMPTY, accessibility::named(Role::Label, message), None)
                    .wrap(text(message).size(13).into(), |_| None),
            );
        }
        let mut parents = vec![TREE];
        for item in rows {
            parents.truncate(item.depth + 1);
            let parent = *parents.last().expect("target picker root");
            let id = self.row_node(&item.key);
            if item.branch {
                parents.push(id);
            }
            let selected = item
                .choice
                .as_ref()
                .is_some_and(|choice| self.selected.contains(choice));
            let mut title = text(item.label.clone()).size(13);
            if item.branch {
                title = title.font(dialog_design::ui_font(iced::font::Weight::Bold));
            }
            let labels = column![
                row![
                    title,
                    item.count
                        .map(|count| text(count.to_string()).size(12).style(text::secondary))
                ]
                .spacing(8),
                item.detail
                    .clone()
                    .map(|value| text(value).size(12).style(text::secondary))
            ]
            .spacing(2);
            let icon: Element<'_, Event> = if item.branch {
                let toggle = button(
                    text(
                        if self.collapsed.contains(&item.key) && self.query.trim().is_empty() {
                            "▸"
                        } else {
                            "▾"
                        },
                    )
                    .size(13),
                )
                .padding(2)
                .width(16)
                .style(button::text)
                .on_press(Event::Expand(item.key.clone()));
                row![
                    toggle,
                    crate::connection_window::ConnectionIcon::Folder.widget(16, true)
                ]
                .spacing(10)
                .into()
            } else {
                row![
                    space::horizontal().width(28),
                    crate::connection_window::ConnectionIcon::Server.widget(16, true)
                ]
                .spacing(10)
                .into()
            };
            let choice = item.choice.clone();
            let key = item.key.clone();
            let content = row![
                space::horizontal().width(32 * item.depth as u32),
                icon,
                labels
            ]
            .spacing(6)
            .align_y(Alignment::Center);
            let item_row = container(content)
                .width(Length::Fill)
                .padding([6, 8])
                .style(move |theme: &Theme| dialog_design::table_row(theme, selected, false));
            let keyboard_choice = choice.clone();
            let mut clickable = mouse_area(item_row);
            if allowed && let Some(choice) = choice {
                clickable = clickable
                    .on_press(Event::Click(choice.clone()))
                    .on_double_click(Event::Accept(choice));
            }
            let element = keyboard_table::view_with_id(
                clickable.into(),
                Id::from(item.key.clone()),
                move |key_event, modifiers, repeat| {
                    if repeat && matches!(key_event, Key::Named(Named::Enter | Named::Space)) {
                        return TableKey::Handled(None);
                    }
                    match key_event {
                        Key::Named(Named::Space) if allowed && keyboard_choice.is_some() => {
                            TableKey::Handled(Some(Event::Select(
                                keyboard_choice.clone().unwrap(),
                                !selected,
                            )))
                        }
                        Key::Character(value)
                            if allowed
                                && modifiers.command()
                                && value.eq_ignore_ascii_case("a") =>
                        {
                            TableKey::Handled(Some(Event::AllRows))
                        }
                        Key::Named(Named::Enter) if allowed => {
                            TableKey::Handled(Some(Event::Apply))
                        }
                        Key::Named(
                            action @ (Named::ArrowUp
                            | Named::ArrowDown
                            | Named::ArrowLeft
                            | Named::ArrowRight
                            | Named::Home
                            | Named::End
                            | Named::Space),
                        ) if allowed => {
                            TableKey::Handled(Some(Event::RowKey(key.clone(), *action, modifiers)))
                        }
                        _ => TableKey::Ignored,
                    }
                },
            );
            list = list.push(self.accessible_row(element, item, parent, id, selected, allowed));
        }
        let apply = (allowed && !self.selected.is_empty()).then_some(Event::Apply);
        let action = |label, id, message: Option<Event>| {
            let control = button(text(label).size(13).width(Length::Fill).center())
                .width(if label == "Clear selection" { 110 } else { 70 })
                .on_press_maybe(message.clone());
            let control = if label == "Select" {
                control
            } else {
                control.style(dialog_design::secondary_button)
            };
            accessibility::keyboard_press(
                control.into(),
                id,
                accessibility::named(Role::Button, label),
                Id::from(format!("{:?}/action/{id}", self.scope)),
                message,
                true,
            )
        };
        let search = text_input("Search by name, host or group", &self.query)
            .size(13)
            .style(dialog_design::form_input)
            .id(self.search.clone())
            .vertical_steps(None, Some(Event::FirstRow))
            .on_submit_maybe((allowed && !self.selected.is_empty()).then_some(Event::Apply))
            .on_input(Event::Search);
        let search = accessibility::text_value(
            search.into(),
            SEARCH_NODE,
            "Search saved targets",
            self.search.clone(),
            &self.query,
            Some(Event::Search),
        );
        let mut tree = accessibility::named(Role::Tree, "Saved SSH targets");
        tree.set_multiselectable();
        #[cfg(target_os = "macos")]
        tree.set_column_count(1);
        let list = AccessibleNode::new(TREE, tree, None).wrap(
            scrollable(list)
                .id(self.scroll.clone())
                .height(Length::Fill)
                .width(Length::Fill)
                .into(),
            |_| None,
        );
        let summary = format!("{} selected", self.selected.len());
        let mut summary_node = accessibility::named(Role::Label, &summary);
        summary_node.set_live(Live::Polite);
        let body = column![
            text("Select servers or server groups from the Connection Manager.").size(14),
            rule::horizontal(1),
            row![text("Search:").size(13), search]
                .spacing(10)
                .align_y(Alignment::Center),
            list,
            status.map(|value| {
                let mut node = accessibility::named(Role::Label, value);
                node.set_live(Live::Polite);
                AccessibleNode::new(STATUS, node, None)
                    .wrap(text(value.to_owned()).size(13).into(), |_| None)
            }),
            row![
                AccessibleNode::new(SUMMARY, summary_node, None)
                    .wrap(text(summary).size(12).into(), |_| None),
                space::horizontal(),
                action(
                    "Clear selection",
                    7,
                    (!self.selected.is_empty()).then_some(Event::Clear)
                ),
                action("Cancel", 8, Some(Event::Close)),
                action("Select", 9, apply)
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(10)
        .padding(10)
        .height(Length::Fill);
        let body = dialog_design::on_key_press(
            container(body).id(self.scope.clone()).into(),
            |key, modifiers| {
                if key == &Key::Named(Named::Escape) {
                    Some(Event::Close)
                } else if key == &Key::Named(Named::Tab)
                    && (modifiers - Modifiers::SHIFT).is_empty()
                {
                    Some(Event::Traverse(modifiers.shift()))
                } else {
                    None
                }
            },
        );
        dialog_design::focus::reveal_native_focus(body, self.scope.clone(), self.scroll.clone())
    }
}

impl super::SchedulerWindow {
    pub(super) fn can_open_target_picker(&self) -> bool {
        self.can_edit()
            && (self.connection_choices.len() > 1 || !self.connection_group_choices.is_empty())
    }

    pub(crate) fn target_picker_view<'a>(
        &'a self,
        view: &'a super::SchedulerView,
    ) -> Option<Element<'a, Event>> {
        let picker = view.draft.target_picker.as_ref()?;
        Some(picker.view(
            &self.connection_choices,
            &self.connection_group_choices,
            &self.connection_group_paths,
            self.can_edit() && self.draft_matches(view),
            view.status.as_deref(),
        ))
    }
}

impl super::SchedulerView {
    pub(crate) fn target_picker(&self) -> Option<&Picker> {
        self.draft.target_picker.as_ref()
    }
    pub(crate) fn target_picker_mut(&mut self) -> Option<&mut Picker> {
        self.draft.target_picker.as_mut()
    }
    pub(crate) fn cancel_target_picker(&mut self) {
        self.draft.target_picker = None;
    }
}

#[cfg(test)]
mod keyboard_tests {
    use super::*;
    use crate::settings_search::test_input;
    use iced::{Font, Renderer, Size};
    use iced_runtime::{UserInterface, user_interface::Cache};

    #[test]
    fn native_target_tree_exposes_hierarchy_and_toggles_without_replacing_selection() {
        use iced::advanced::clipboard;
        use iced::mouse;
        use iced_runtime::accessibility::{
            ActionData, ActionRequest, Dispatch, NativeFocus, Snapshot, TreeId,
        };

        let mut alpha = crate::scheduler_window::tests::grouped_connection("alpha.example");
        let mut beta = crate::scheduler_window::tests::grouped_connection("beta.example");
        alpha.id = 1;
        beta.id = alpha.id + 1;
        let connections = [
            ConnectionChoice::Saved {
                reference: (&alpha).into(),
                name: "Alpha target".into(),
            },
            ConnectionChoice::Saved {
                reference: (&beta).into(),
                name: "Beta target".into(),
            },
        ];
        let paths = BTreeMap::from([(alpha.id, "Fleet".into()), (beta.id, "Fleet".into())]);
        let groups = [ConnectionGroup::from("Fleet")];
        let first = Choice::Connection(connections[0].clone());
        let second = Choice::Connection(connections[1].clone());
        let mut picker = Picker::new(vec![first.clone()]);
        let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
        let mut ui = UserInterface::build(
            picker.view(&connections, &groups, &paths, true, None),
            Size::new(500.0, 340.0),
            Cache::default(),
            &mut renderer,
        );
        let snapshot = |ui: &mut UserInterface<'_, Event, iced::Theme, Renderer>,
                        renderer: &Renderer| {
            let mut probe = Snapshot::default();
            ui.operate(renderer, &mut probe);
            probe.finish("JobScheduler targets", 1.0)
        };
        let tree = snapshot(&mut ui, &renderer);
        let find = |name| {
            tree.nodes
                .iter()
                .find(|(_, node)| node.label() == Some(name) && node.role() != Role::Cell)
                .unwrap()
        };
        let root = find("Saved SSH targets");
        let group = find("Fleet");
        let alpha_row = find("Alpha target");
        let beta_row = find("Beta target");
        assert_eq!(root.1.role(), Role::Tree);
        assert!(root.1.is_multiselectable());
        assert_eq!(root.1.children(), [group.0]);
        let nested_rows = group.1.children().iter().copied().filter(|id| {
            tree.nodes
                .iter()
                .any(|(candidate, node)| candidate == id && node.role() == Role::TreeItem)
        });
        assert!(nested_rows.eq([alpha_row.0, beta_row.0]));
        assert_eq!(group.1.is_expanded(), Some(true));
        assert_eq!(beta_row.1.role(), Role::TreeItem);
        assert_eq!(beta_row.1.level(), Some(1));
        assert_eq!(alpha_row.1.is_selected(), Some(true));
        assert_eq!(beta_row.1.is_selected(), Some(false));
        let request = |ui: &mut UserInterface<'_, Event, iced::Theme, Renderer>,
                       renderer: &mut Renderer,
                       node,
                       action,
                       data| {
            let mut dispatch = Dispatch::new(ActionRequest {
                target_tree: TreeId::ROOT,
                target_node: node,
                action,
                data,
            });
            ui.operate(renderer, &mut dispatch);
            let (matched, focus) = dispatch.finish();
            if let Some(focus) = focus {
                ui.operate(renderer, &mut NativeFocus::new(focus));
            }
            let mut events = Vec::new();
            let _ = ui.update(
                &[iced::Event::Window(iced::window::Event::RedrawRequested(
                    std::time::Instant::now(),
                ))],
                mouse::Cursor::Unavailable,
                renderer,
                &mut clipboard::Null,
                &mut events,
            );
            (matched, events)
        };
        let (matched, events) = request(&mut ui, &mut renderer, beta_row.0, Action::Focus, None);
        assert!(matched && events.is_empty());
        assert_eq!(snapshot(&mut ui, &renderer).focus, beta_row.0);
        let (matched, events) = request(&mut ui, &mut renderer, beta_row.0, Action::Click, None);
        assert!(matched);
        assert!(matches!(events.as_slice(), [Event::Select(choice, true)] if choice == &second));
        #[cfg(target_os = "macos")]
        {
            assert_eq!(root.1.column_count(), Some(1));
            let cell = NodeId(beta_row.0.0 + 1);
            assert_eq!(beta_row.1.children(), [cell]);
            assert!(tree.nodes.iter().any(|(id, node)| *id == cell
                && node.role() == Role::Cell
                && node.label() == Some("Beta target")));
            let (matched, events) = request(&mut ui, &mut renderer, cell, Action::Click, None);
            assert!(matched);
            assert!(
                matches!(events.as_slice(), [Event::Select(choice, true)] if choice == &second)
            );
        }
        let (matched, events) = request(&mut ui, &mut renderer, group.0, Action::Collapse, None);
        assert!(matched);
        assert!(
            matches!(events.as_slice(), [Event::RowKey(_, Named::ArrowLeft, modifiers)]
            if modifiers.is_empty())
        );
        let (matched, events) = request(
            &mut ui,
            &mut renderer,
            NodeId(SEARCH_NODE),
            Action::SetValue,
            Some(ActionData::Value("beta".into())),
        );
        assert!(matched);
        assert!(matches!(events.as_slice(), [Event::Search(query)] if query == "beta"));
        let cache = ui.into_cache();
        picker.select(second.clone(), true);
        picker.search("beta".into());
        assert_eq!(picker.selected(), [first, second]);
        let mut filtered = UserInterface::build(
            picker.view(&connections, &groups, &paths, true, None),
            Size::new(500.0, 340.0),
            cache,
            &mut renderer,
        );
        let filtered_tree = snapshot(&mut filtered, &renderer);
        assert!(
            filtered_tree
                .nodes
                .iter()
                .any(|(id, node)| { *id == beta_row.0 && node.is_selected() == Some(true) })
        );
        assert!(
            !request(
                &mut filtered,
                &mut renderer,
                alpha_row.0,
                Action::Click,
                None
            )
            .0
        );
        assert!(
            !request(
                &mut filtered,
                &mut renderer,
                group.0,
                Action::Collapse,
                None
            )
            .0
        );
    }

    #[test]
    fn down_leaves_search_then_moves_within_the_tree() {
        let picker = Picker::default();
        let connections = [ConnectionChoice::Saved {
            reference: (&crate::scheduler_window::tests::grouped_connection("keyboard.example"))
                .into(),
            name: "Keyboard target".into(),
        }];
        let paths = BTreeMap::new();
        let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
        let mut ui = UserInterface::build(
            picker.view(&connections, &[], &paths, true, None),
            Size::new(500.0, 340.0),
            Cache::default(),
            &mut renderer,
        );
        test_input::apply(
            &mut ui,
            &renderer,
            iced::widget::operation::focus(picker.search.clone()),
        );
        assert!(matches!(
            test_input::press(&mut ui, &mut renderer, Key::Named(Named::ArrowDown), None)
                .as_slice(),
            [Event::FirstRow]
        ));
        let rows = picker.rows(&connections, &[], &paths);
        test_input::apply(
            &mut ui,
            &renderer,
            iced::widget::operation::focus(Id::from(rows[0].key.clone())),
        );
        assert!(matches!(
            test_input::press(&mut ui, &mut renderer, Key::Named(Named::ArrowDown), None)
                .as_slice(),
            [Event::RowKey(_, Named::ArrowDown, _)]
        ));
        assert!(matches!(
            test_input::press(&mut ui, &mut renderer, Key::Named(Named::Space), None).as_slice(),
            [Event::Select(_, true)]
        ));
    }
}

#[cfg(test)]
mod activation_tests {
    use super::*;
    use iced::advanced::clipboard;
    use iced::{Font, Point, Renderer, Size, mouse};
    use iced_runtime::{UserInterface, user_interface::Cache};

    #[test]
    fn a_target_row_publishes_double_click_and_repeated_arrow_navigation() {
        let picker = Picker::default();
        let connections = [ConnectionChoice::Saved {
            reference: (&crate::scheduler_window::tests::grouped_connection("mouse.example"))
                .into(),
            name: "Mouse target".into(),
        }];
        let paths = BTreeMap::new();
        let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
        let mut ui = UserInterface::build(
            picker.view(&connections, &[], &paths, true, None),
            Size::new(500.0, 340.0),
            Cache::default(),
            &mut renderer,
        );
        let mut messages = Vec::new();
        let _ = ui.update(
            &[
                iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
                iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            ],
            mouse::Cursor::Available(Point::new(240.0, 105.0)),
            &mut renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        assert!(
            messages
                .iter()
                .any(|message| matches!(message, Event::Click(_)))
        );
        assert!(
            messages
                .iter()
                .any(|message| matches!(message, Event::Accept(_)))
        );
        messages.clear();
        let _ = ui.update(
            &[iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key: Key::Named(Named::ArrowDown),
                modified_key: Key::Named(Named::ArrowDown),
                physical_key: iced::keyboard::key::Physical::Unidentified(
                    iced::keyboard::key::NativeCode::Unidentified,
                ),
                location: iced::keyboard::Location::Standard,
                modifiers: Modifiers::empty(),
                text: None,
                repeat: true,
            })],
            mouse::Cursor::Unavailable,
            &mut renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        assert!(matches!(
            messages.as_slice(),
            [Event::RowKey(_, Named::ArrowDown, _)]
        ));
    }
}

#[cfg(test)]
mod focus_scope_tests {
    use super::*;
    use crate::settings_search::test_input;
    use iced::advanced::widget::{
        Operation,
        operation::{Outcome, focusable, scope},
    };
    use iced::widget::column;
    use iced::{Font, Renderer, Size};
    use iced_runtime::{UserInterface, user_interface::Cache};

    #[test]
    fn focusing_a_shared_row_identity_does_not_move_another_pickers_focus() {
        let mut first = Picker::default();
        let second = Picker::default();
        let connections = [ConnectionChoice::Saved {
            reference: (&crate::scheduler_window::tests::grouped_connection("scope.example"))
                .into(),
            name: "Shared row identity".into(),
        }];
        let paths = BTreeMap::new();
        first.pending_focus = Some(Id::from(
            first.rows(&connections, &[], &paths)[0].key.clone(),
        ));
        let focus_first = first.take_focus::<Event>();
        let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
        let mut ui = UserInterface::build(
            column![
                first.view(&connections, &[], &paths, true, None),
                second.view(&connections, &[], &paths, true, None)
            ],
            Size::new(700.0, 900.0),
            Cache::default(),
            &mut renderer,
        );
        test_input::apply(&mut ui, &renderer, second.focus_search());
        test_input::apply(&mut ui, &renderer, focus_first);
        let mut find = scope(second.scope.clone(), focusable::find_focused());
        ui.operate(
            &renderer,
            &mut iced::advanced::widget::operation::black_box(&mut find),
        );
        assert!(matches!(find.finish(), Outcome::Some(id) if id == second.search));
    }
}
