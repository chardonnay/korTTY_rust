//! Keyboard selection and scrolling for knowledge-store inventories.

use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::Id;
use iced::{Element, Task};

use super::{
    Dialog, Message, State,
    knowledge::{SourceKey, Store},
    knowledge_settings,
};
use crate::workspace::dialog_design::{
    keyboard_table::{self, TableKey},
    scroll,
};

pub(super) fn store_list_id() -> Id {
    Id::new("ai-manager-knowledge-stores")
}
pub(super) fn store_row_id() -> Id {
    Id::new("ai-manager-current-knowledge-store")
}
pub(super) fn source_list_id() -> Id {
    Id::new("ai-manager-knowledge-sources")
}
pub(super) fn source_columns_id() -> Id {
    Id::new("ai-manager-knowledge-source-columns")
}
pub(super) fn source_row_id() -> Id {
    Id::new("ai-manager-current-knowledge-source")
}
fn stores_focus_id() -> Id {
    Id::new("ai-manager-knowledge-store-table")
}
fn sources_focus_id() -> Id {
    Id::new("ai-manager-knowledge-source-table")
}

pub(super) fn stores<'a>(
    table: Element<'a, Message>,
    count: usize,
    current: Option<usize>,
    editable: bool,
) -> Element<'a, Message> {
    if !editable || count == 0 {
        return table;
    }
    keyboard_table::control_with_id(table, stores_focus_id(), move |key, modifiers, repeat| {
        if !modifiers.is_empty() {
            return TableKey::Ignored;
        }
        let Key::Named(key) = key else {
            return TableKey::Ignored;
        };
        match key {
            Named::Enter => TableKey::Handled((!repeat && current.is_some()).then_some(
                Message::KnowledgeSettings(knowledge_settings::Action::Open { create: false }),
            )),
            Named::Space => TableKey::Handled(
                (!repeat).then_some(Message::NavigateKnowledgeStore(current.unwrap_or(0))),
            ),
            _ => navigation_destination(count, current, *key).map_or(TableKey::Ignored, |target| {
                TableKey::Handled(target.map(Message::NavigateKnowledgeStore))
            }),
        }
    })
}

pub(super) fn sources<'a>(
    table: Element<'a, Message>,
    store: Option<usize>,
    rows: Vec<SourceKey>,
    lead: Option<SourceKey>,
    advanced: Option<Message>,
    horizontal_scroll: bool,
    editable: bool,
) -> Element<'a, Message> {
    let Some(store) = store.filter(|_| editable) else {
        return table;
    };
    let current = lead
        .as_ref()
        .and_then(|lead| rows.iter().position(|row| row == lead));
    keyboard_table::control_with_id(table, sources_focus_id(), move |key, modifiers, repeat| {
        if modifiers.command()
            && !modifiers.shift()
            && !modifiers.alt()
            && matches!(key, Key::Character(value) if value.eq_ignore_ascii_case("a"))
        {
            return TableKey::Handled(
                (!repeat).then_some(Message::NavigateKnowledgeSource(store, None, modifiers)),
            );
        }
        if !(modifiers.is_empty() || modifiers == Modifiers::SHIFT) {
            return TableKey::Ignored;
        }
        let Key::Named(key) = key else {
            return TableKey::Ignored;
        };
        match key {
            Named::ArrowLeft | Named::ArrowRight if horizontal_scroll && modifiers.is_empty() => {
                let offset = if *key == Named::ArrowLeft {
                    -120.0
                } else {
                    120.0
                };
                TableKey::Handled(Some(Message::ScrollKnowledgeSourceColumns(offset)))
            }
            Named::Enter if modifiers.is_empty() => {
                TableKey::Handled((!repeat).then(|| advanced.clone()).flatten())
            }
            Named::Space => TableKey::Handled(
                (!repeat)
                    .then(|| rows.get(current.unwrap_or(0)))
                    .flatten()
                    .map(|row| {
                        Message::NavigateKnowledgeSource(store, Some(row.clone()), modifiers)
                    }),
            ),
            _ => navigation_destination(rows.len(), current, *key).map_or(
                TableKey::Ignored,
                |target| {
                    TableKey::Handled(target.and_then(|i| rows.get(i)).map(|row| {
                        Message::NavigateKnowledgeSource(store, Some(row.clone()), modifiers)
                    }))
                },
            ),
        }
    })
}

// An outer Some means the key belongs to the list, including a boundary with no move.
fn navigation_destination(
    count: usize,
    current: Option<usize>,
    key: Named,
) -> Option<Option<usize>> {
    let target = match key {
        Named::Home => (count > 0).then_some(0),
        Named::End => count.checked_sub(1),
        Named::ArrowDown => Some(current.map_or(0, |i| i + 1)).filter(|i| *i < count),
        Named::ArrowUp => current.map_or_else(|| count.checked_sub(1), |i| i.checked_sub(1)),
        _ => return None,
    };
    Some(target)
}

pub(super) fn advanced_action(index: usize, store: &Store, key: &SourceKey) -> Option<Message> {
    match key {
        (super::SourceKind::File, path) if store.sources.contains(path) => {
            Some(Message::ConfigureFileSize(index, path.clone()))
        }
        (super::SourceKind::Folder, path) => store
            .folders
            .iter()
            .position(|folder| folder.root == *path)
            .map(Message::ConfigureFolder),
        _ => None,
    }
}

impl Dialog {
    pub(in crate::ai_manager) fn knowledge_navigation_open(&self) -> bool {
        !self.busy()
            && self.knowledge_settings_title().is_none()
            && !self.knowledge_source_picker_open()
    }

    pub(super) fn knowledge_source_lead(&self, visible: &[SourceKey]) -> Option<SourceKey> {
        self.source_lead
            .as_ref()
            .filter(|key| visible.contains(key) && self.selected_sources.contains(key))
            .cloned()
            .or_else(|| {
                visible
                    .iter()
                    .find(|key| self.selected_sources.contains(key))
                    .cloned()
            })
    }

    pub(super) fn select_knowledge_source(
        &mut self,
        state: &State,
        index: usize,
        row: Option<SourceKey>,
        modifiers: Modifiers,
    ) {
        let Some(store) = state
            .stores
            .get(index)
            .filter(|_| self.selected == Some(index))
        else {
            return;
        };
        let visible: Vec<_> = store.source_keys().collect();
        let previous = self.knowledge_source_lead(&visible);
        if row.as_ref().is_some_and(|row| !visible.contains(row)) {
            return;
        }
        self.selected_sources.retain(|key| visible.contains(key));
        self.source_removal = None;
        self.source_sync_editor = None;
        if let Some(row) = row {
            if self
                .source_anchor
                .as_ref()
                .is_none_or(|anchor| !visible.contains(anchor))
            {
                self.source_anchor = previous.clone();
            }
            crate::input::select_row(
                &mut self.selected_sources,
                &mut self.source_anchor,
                row.clone(),
                &visible,
                modifiers,
            );
            self.source_lead = self.selected_sources.contains(&row).then_some(row);
        } else {
            self.selected_sources.extend(visible.iter().cloned());
            self.source_lead = previous.or_else(|| visible.first().cloned());
            if self.source_anchor.is_none() {
                self.source_anchor = self.source_lead.clone();
            }
        }
        self.source_lead = self.knowledge_source_lead(&visible);
    }

    pub(in crate::ai_manager) fn reveal_knowledge_navigation(
        &self,
        event: &Message,
        outer: Id,
    ) -> Task<Message> {
        let (list, row, frame) = match event {
            Message::NavigateKnowledgeStore(_) => {
                (store_list_id(), store_row_id(), stores_focus_id())
            }
            Message::NavigateKnowledgeSource(..) => {
                (source_list_id(), source_row_id(), sources_focus_id())
            }
            _ => return Task::none(),
        };
        crate::settings_search::scroll_to_row(list, row).chain(scroll::reveal_row(outer, frame))
    }
}
