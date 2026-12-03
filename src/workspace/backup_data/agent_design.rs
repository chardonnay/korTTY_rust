//! Role-scoped Agent Design combinations from Java profile archives.

use std::collections::{BTreeMap, BTreeSet};
use std::io;

use roxmltree::Node;
use serde::{Deserialize, Serialize};

use crate::terminal_agent::design::{
    self, Approval, Arrangement, Catalog, History, JavaDesign, Layout, MAX_DESIGNS, Preset, Status,
};

use super::{RawFields, preference, preference_node};

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Import {
    #[serde(skip_serializing_if = "Option::is_none")]
    default_id: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    designs: Vec<JavaDesign>,
}

impl Import {
    pub(super) fn read(root: Node<'_, '_>, omitted: &mut usize) -> Self {
        let mut import = Self {
            default_id: preference(root, "aiAgentDesignDefaultId", omitted, |id| {
                design::valid_id(id).then(|| id.to_owned())
            }),
            ..Self::default()
        };
        match preference_node(root, "aiAgentDesignCombinations") {
            Ok(Some(wrapper)) => {
                let mut ids = BTreeSet::new();
                for node in wrapper.children().filter(Node::is_element) {
                    match read_design(node) {
                        Some(design)
                            if import.designs.len() < MAX_DESIGNS
                                && ids.insert(design.id.clone()) =>
                        {
                            import.designs.push(design);
                        }
                        _ => *omitted += 1,
                    }
                }
            }
            Ok(None) => {}
            Err(()) => *omitted += 1,
        }
        if import.default_id.as_deref().is_some_and(|id| {
            builtin(id).is_none() && !import.designs.iter().any(|entry| entry.id == id)
        }) {
            import.default_id = None;
            *omitted += 1;
        }
        import
    }

    pub(super) fn is_empty(&self) -> bool {
        self.count() == 0
    }

    pub(super) fn count(&self) -> usize {
        self.designs.len() + usize::from(self.default_id.is_some())
    }

    pub(super) fn validate(&self) -> io::Result<()> {
        let ids = self
            .designs
            .iter()
            .map(|entry| &entry.id)
            .collect::<BTreeSet<_>>();
        if ids.len() != self.designs.len()
            || ids.len() > MAX_DESIGNS
            || self.designs.iter().any(|entry| !entry.valid())
            || self
                .default_id
                .as_ref()
                .is_some_and(|id| builtin(id).is_none() && !ids.contains(id))
        {
            return Err(io::Error::other("Invalid Java Agent Design catalogue"));
        }
        Ok(())
    }

    pub(super) fn merge(
        &self,
        local: &Catalog,
        fields: &mut RawFields,
    ) -> io::Result<(BTreeMap<String, String>, bool)> {
        if self.is_empty() {
            return Ok((BTreeMap::new(), false));
        }
        let mut catalog = local.clone();
        let ids = self
            .designs
            .iter()
            .filter_map(|entry| {
                let id = catalog.adopt_java_design(entry)?;
                Some((entry.id.clone(), id))
            })
            .collect::<BTreeMap<_, _>>();
        let mut changed = false;
        if let Some(id) = self.default_id.as_deref()
            && !fields.contains_key("ai_agent_design")
            && !catalog.has_custom_default()
        {
            if let Some(preset) = builtin(id) {
                fields.insert(
                    "ai_agent_design".into(),
                    serde_json::value::to_raw_value(&preset)?,
                );
                changed = true;
            } else if let Some(id) = ids.get(id) {
                catalog.set_custom_default(id);
            }
        }
        if &catalog != local {
            fields.insert(
                "ai_agent_designs".into(),
                serde_json::value::to_raw_value(&catalog)?,
            );
            changed = true;
        }
        Ok((ids, changed))
    }
}

fn builtin(id: &str) -> Option<Preset> {
    match id {
        "standard" => Some(Preset::Standard),
        "classic" => Some(Preset::Classic),
        _ => None,
    }
}

fn read_design(node: Node<'_, '_>) -> Option<JavaDesign> {
    if node.tag_name().namespace().is_some()
        || !node.has_tag_name("combination")
        || node.children().any(|child| {
            child.is_element() || child.text().is_some_and(|text| !text.trim().is_empty())
        })
    {
        return None;
    }
    let id = node.attribute("id")?.trim();
    let name = node
        .attribute("name")
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or(id);
    let module = |role| node.attribute(role).unwrap_or_default().trim();
    let design = JavaDesign {
        id: id.to_owned(),
        name: name.to_owned(),
        layout: Layout {
            history: match module("history") {
                "classic" => History::Transcript,
                "d02" => History::Timeline,
                "d06" => History::PlanExecution,
                "d07" => History::CardStack,
                "d09" => History::Tmux,
                "d13" => History::Conversation,
                "d16" => History::LogTable,
                "d17" => History::Focus,
                _ => History::InlineBlocks,
            },
            status: match module("status") {
                "none" => Status::Hidden,
                "d01" => Status::Powerline,
                "d04" => Status::Hud,
                "d05" => Status::Spotlight,
                "d10" => Status::Toasts,
                "d11" => Status::Minimap,
                "d12" => Status::TopBar,
                "d15" => Status::Orbit,
                "d18" => Status::Neon,
                _ => Status::Metro,
            },
            approval: match module("approval") {
                "d14" => Approval::Cursor,
                _ => Approval::BelowActivity,
            },
            arrangement: match module("arrangement") {
                "d19" => Arrangement::PictureInPicture,
                "d20" => Arrangement::Adaptive,
                _ => Arrangement::Normal,
            },
        },
    };
    design.valid().then_some(design)
}
