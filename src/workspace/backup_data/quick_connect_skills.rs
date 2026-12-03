//! Reviewable Java skill references for the Quick Connect default selection.

use std::collections::{BTreeMap, BTreeSet};

use roxmltree::Node;
use serde::{Deserialize, Serialize};

use crate::connection_store::MAX_ASSIGNED_AI_SKILLS;

use super::{preference_node, preference_text};

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "Vec<Reference>")]
pub(in crate::workspace) struct Defaults(Vec<Reference>);

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(in crate::workspace) struct Reference {
    id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(in crate::workspace) builtin: Option<String>,
}

impl Reference {
    pub(in crate::workspace) fn label(&self) -> String {
        self.name
            .as_ref()
            .map_or_else(|| self.id.clone(), |name| format!("{name} ({})", self.id))
    }
}

impl TryFrom<Vec<Reference>> for Defaults {
    type Error = &'static str;

    fn try_from(entries: Vec<Reference>) -> Result<Self, Self::Error> {
        let mut ids = BTreeSet::new();
        let mut builtins = BTreeSet::new();
        if entries.len() > MAX_ASSIGNED_AI_SKILLS
            || entries.iter().any(|entry| {
                !safe_label(&entry.id)
                    || !ids.insert(&entry.id)
                    || entry.name.as_deref().is_some_and(|name| !safe_label(name))
                    || entry
                        .builtin
                        .as_ref()
                        .is_some_and(|builtin| !safe_label(builtin) || !builtins.insert(builtin))
            })
        {
            return Err("Invalid imported Quick Connect skill references");
        }
        Ok(Self(entries))
    }
}

impl Defaults {
    pub(in crate::workspace) fn entries(&self) -> &[Reference] {
        &self.0
    }

    pub(super) fn read(root: Node<'_, '_>, omitted: &mut usize) -> Option<Self> {
        let wrapper = match preference_node(root, "defaultConnectionAiSkillIds") {
            Ok(wrapper) => wrapper?,
            Err(()) => {
                *omitted += 1;
                return None;
            }
        };
        let mut ids = BTreeSet::new();
        let mut requested = Vec::new();
        for node in wrapper.children().filter(|node| !node.is_comment()) {
            if node.is_text() && node.text().is_some_and(|value| value.trim().is_empty()) {
                continue;
            }
            let id = (tag(node, "skillId")
                && node.attributes().next().is_none()
                && node.children().count() == 1)
                .then(|| node.text())
                .flatten()
                .map(str::trim)
                .filter(|id| safe_label(id));
            match id {
                Some(id) if requested.len() < MAX_ASSIGNED_AI_SKILLS && ids.insert(id) => {
                    requested.push(id);
                }
                _ => *omitted += 1,
            }
        }
        if requested.is_empty() {
            return None;
        }

        let catalogue = catalogue(root).unwrap_or_default();
        let entries = requested
            .into_iter()
            .map(|id| {
                let (name, builtin) = catalogue.get(id).copied().unwrap_or_default();
                Reference {
                    id: id.into(),
                    name: name.map(str::to_owned),
                    builtin: builtin.map(str::to_owned),
                }
            })
            .collect();
        Some(Self(entries))
    }
}

type Metadata<'a> = (Option<&'a str>, Option<&'a str>);

fn catalogue<'a>(root: Node<'a, '_>) -> Result<BTreeMap<&'a str, Metadata<'a>>, ()> {
    let mut entries = BTreeMap::new();
    let mut uses = BTreeMap::<&str, usize>::new();
    for node in preference_node(root, "aiSkills")?
        .into_iter()
        .flat_map(|list| list.children())
        .filter(|node| tag(*node, "skill"))
    {
        let id = preference_text(node, "id")?.filter(|value| safe_label(value));
        let builtin = preference_text(node, "builtinId")?.filter(|value| safe_label(value));
        if let Some(builtin) = builtin {
            *uses.entry(builtin).or_default() += 1;
        }
        if let Some(id) = id {
            let name = preference_text(node, "name")
                .ok()
                .flatten()
                .filter(|value| safe_label(value));
            entries
                .entry(id)
                .and_modify(|metadata| *metadata = (None, None))
                .or_insert((name, builtin));
        }
    }
    for (_, builtin) in entries.values_mut() {
        *builtin = builtin.filter(|key| uses[key] == 1);
    }
    Ok(entries)
}

fn tag(node: Node<'_, '_>, name: &str) -> bool {
    node.has_tag_name(name) && node.tag_name().namespace().is_none()
}

fn safe_label(label: &str) -> bool {
    !label.is_empty()
        && label.len() <= 128
        && label.trim() == label
        && label
            .chars()
            .all(|ch| !ch.is_control() && crate::session_journal::is_display_character(ch))
}
