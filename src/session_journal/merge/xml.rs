//! Rewrite known references while retaining notes, annotations and chat snapshots.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io;

use roxmltree::{Document, Node};

use crate::private_files::nonce;

use super::super::{bounded_field, child, entries, export::normalize_marker, invalid, number};
use super::{Assets, Merged, label_text, tag};

pub(super) struct LogMap {
    pub(super) offset: u64,
    pub(super) parts: BTreeMap<u32, u32>,
    pub(super) anchors: BTreeMap<u64, u32>,
}

pub(super) fn anchors(document: &Document<'_>) -> io::Result<BTreeSet<u64>> {
    let mut anchors = BTreeSet::new();
    for entry in entries(document) {
        for name in ["logStartSeq", "logEndSeq"] {
            anchors.extend(number::<u64>(entry, name)?);
        }
    }
    Ok(anchors)
}

pub(super) fn markers(
    merged: &mut Merged,
    document: &Document<'_>,
) -> io::Result<HashMap<String, String>> {
    let mut map = HashMap::new();
    if let Some(definitions) = child(document.root_element(), "markerDefinitions") {
        for original in definitions
            .children()
            .filter(|node| node.has_tag_name("marker"))
        {
            let id = bounded_field(original, "id")?;
            let Some(key) = normalize_marker(&id) else {
                continue;
            };
            if map.contains_key(&key) {
                continue;
            }
            if merged.markers.len() == super::super::markers::MAX_DEFINITIONS {
                return Err(invalid(
                    "The combined journal has too many marker definitions",
                ));
            }
            let target = if merged.marker_ids.insert(key.clone()) {
                id.into_owned()
            } else {
                let target = nonce()?;
                merged.marker_ids.insert(target.clone());
                target
            };
            let mut fields = BTreeMap::new();
            fields.insert("id", Some(tag("id", &target)));
            let xml = rewrite(original, "marker", fields);
            merged.account_xml(xml.len())?;
            merged.markers.push(xml);
            map.insert(key, target);
        }
    }
    Ok(map)
}

pub(super) struct Entry {
    pub(super) last: u64,
    pub(super) xml: String,
}

pub(super) fn entry(
    merged: &mut Merged,
    node: Node<'_, '_>,
    label: &str,
    map: &LogMap,
    markers: &HashMap<String, String>,
    assets: &mut Assets<'_>,
) -> io::Result<Entry> {
    let mut fields = BTreeMap::new();
    let id = bounded_field(node, "id")?;
    if id.is_empty() || !merged.entry_ids.insert(id.into_owned()) {
        let id = nonce()?;
        merged.entry_ids.insert(id.clone());
        fields.insert("id", Some(tag("id", &id)));
    }
    let old_label = bounded_field(node, "terminalSource")?;
    let label = if old_label.is_empty() {
        label.into()
    } else {
        format!("{label} / {old_label}")
    };
    fields.insert(
        "terminalSource",
        Some(tag("terminalSource", &label_text(&label, 128))),
    );
    let marker = bounded_field(node, "markerId")?;
    if let Some(key) = normalize_marker(&marker)
        && let Some(target) = markers.get(&key)
    {
        fields.insert("markerId", Some(tag("markerId", target)));
    }
    let screenshot = bounded_field(node, "screenshotFile")?;
    if !screenshot.is_empty() {
        let target = assets.copy(&screenshot)?;
        fields.insert("screenshotFile", Some(tag("screenshotFile", &target)));
        if bounded_field(node, "kind")? == "SCREENSHOT" {
            merged.screenshots += 1;
        }
    }
    if let Some(chat) = child(node, "chatSnapshot") {
        let frozen = BTreeMap::from([("frozen", Some(tag("frozen", "true")))]);
        fields.insert("chatSnapshot", Some(rewrite(chat, "chatSnapshot", frozen)));
    }

    let mut last = map.offset;
    let mut part = None;
    for name in ["logStartSeq", "logEndSeq"] {
        if let Some(old) = number::<u64>(node, name)? {
            let seq = old
                .checked_add(map.offset)
                .ok_or_else(|| invalid("The capture sequence is too large to merge"))?;
            fields.insert(name, Some(tag(name, &seq.to_string())));
            part = part.or_else(|| map.anchors.get(&old).copied());
            last = last.max(seq);
        }
    }
    if let Some(old) = number::<u32>(node, "logPart")? {
        part = part.or_else(|| map.parts.get(&old).copied());
    }
    fields.insert(
        "logPart",
        part.map(|part| tag("logPart", &part.to_string())),
    );
    Ok(Entry {
        xml: rewrite(node, "entry", fields),
        last,
    })
}

/// Preserve unmodified child XML byte for byte, including future optional fields.
fn rewrite(node: Node<'_, '_>, name: &str, mut fields: BTreeMap<&str, Option<String>>) -> String {
    let source = node.document().input_text();
    let range = node.range();
    let raw = &source[range.clone()];
    let Some(close) = raw.rfind("</") else {
        return format!(
            "<{name}>{}</{name}>",
            fields.into_values().flatten().collect::<String>()
        );
    };
    let mut xml = String::new();
    let mut from = range.start;
    for field in node.children().filter(Node::is_element) {
        let Some(replacement) = fields.remove(field.tag_name().name()) else {
            continue;
        };
        let range = field.range();
        xml.push_str(&source[from..range.start]);
        if let Some(replacement) = replacement {
            xml.push_str(&replacement);
        }
        from = range.end;
    }
    xml.push_str(&source[from..range.start + close]);
    xml.extend(fields.into_values().flatten());
    xml.push_str(&raw[close..]);
    xml
}
