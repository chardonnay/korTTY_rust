//! Merge closed journals into a new Java v1 journal without changing its sources.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ffi::OsStr;
use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use roxmltree::Document;

use crate::private_files::{Directory, EntryIdentity, nonce};

use super::capture::retrieval;
use super::deletion::{DeletionIdentity, remove_private_stage};
use super::metadata::escape;
use super::viewer::Source;
use super::{
    DOCUMENT, MAX_DOCUMENT_BYTES, MAX_PNG_BYTES, MAX_TIMELINE_ROWS, Summary, boolean,
    bounded_field, check_path, child, display_text, entries, invalid, number, screenshot_reference,
    summary,
};

mod log;
mod xml;

pub(crate) const MAX_SOURCES: usize = 32;
pub(crate) const MAX_TITLE_CHARS: usize = 120;
const READ_BUDGET: u64 = 512 * 1024 * 1024;
const ASSET_BUDGET: u64 = 128 * 1024 * 1024;
const MAX_OUTPUT_PARTS: u32 = 512;

#[derive(Clone, Debug)]
pub(crate) struct Input {
    source: Source,
    identity: DeletionIdentity,
}

impl Input {
    pub(crate) fn new(row: &Summary) -> io::Result<Self> {
        if row.ended_at.is_none() {
            return Err(invalid("Finish recording before merging this journal"));
        }
        Ok(Self {
            source: Source::catalog(row)?,
            identity: row
                .deletion_identity
                .clone()
                .ok_or_else(|| invalid("The selected journal location is unavailable"))?,
        })
    }

    pub(crate) fn matches_recording(&self, capture: &super::Capture) -> bool {
        self.source.same_journal(&Source::capture(capture))
    }

    fn review(&self, root: EntryIdentity) -> io::Result<Summary> {
        if !self.source.belongs_to_root(root) {
            return Err(invalid(
                "All journals must be in the selected journal folder",
            ));
        }
        self.source.with_document(|opened, document| {
            self.identity.require_document(opened.file())?;
            let result = summary(self.source.directory(), document)?;
            if result.ended_at.is_none() {
                return Err(invalid("Finish recording before merging this journal"));
            }
            let meta = child(document.root_element(), "meta")
                .ok_or_else(|| invalid("Missing session journal metadata"))?;
            if boolean(meta, "finishPending")? {
                return Err(invalid(
                    "Wait for the journal's closing pass before merging",
                ));
            }
            Ok(result)
        })
    }
}

#[cfg(test)]
fn closed(
    root_path: &Path,
    inputs: &[Input],
    title: &str,
    cancelled: &dyn Fn() -> bool,
) -> io::Result<PathBuf> {
    closed_with_overview(root_path, inputs, title, cancelled, |_| None).map(|(path, _)| path)
}

/// The optional refinement sees only the collected summary sections. It runs
/// before publication so a cancelled or failed merge cannot edit either source.
pub(crate) fn closed_with_overview(
    root_path: &Path,
    inputs: &[Input],
    title: &str,
    cancelled: &dyn Fn() -> bool,
    refine: impl FnOnce(&[String]) -> Option<String>,
) -> io::Result<(PathBuf, bool)> {
    let title = title.trim();
    if title.is_empty()
        || title.chars().count() > MAX_TITLE_CHARS
        || title
            .chars()
            .any(|c| c.is_control() || !super::is_display_character(c))
    {
        return Err(invalid("Enter a journal title of up to 120 characters"));
    }
    if !(2..=MAX_SOURCES).contains(&inputs.len()) {
        return Err(invalid("Select between 2 and 32 closed journals"));
    }
    check_path(root_path)?;
    let root = Directory::open(root_path, false)?;
    let id = root.identity()?;
    let mut reviewed = Vec::with_capacity(inputs.len());
    for input in inputs {
        check_cancelled(cancelled)?;
        if reviewed
            .iter()
            .any(|(previous, _): &(&Input, Summary)| previous.source.same_journal(&input.source))
        {
            return Err(invalid("The same journal was selected more than once"));
        }
        reviewed.push((input, input.review(id)?));
    }
    reviewed.sort_by_key(|(_, row)| row.started_at.or(row.ended_at));

    let staged = Stage::new(&root)?;
    let output = staged
        .folder
        .create_private_subdirectory(OsStr::new(&staged.id))?;
    let screenshots = output.create_private_subdirectory(OsStr::new("screenshots"))?;
    let mut merged = Merged::default();
    let mut logs = log::Writer::new(&output, &staged.id);
    let mut capture_budget = READ_BUDGET;
    let mut asset_budget = ASSET_BUDGET;
    for (index, (input, row)) in reviewed.iter().enumerate() {
        check_cancelled(cancelled)?;
        let label = format!("Terminal {} · {}", index + 1, label_text(&row.title, 80));
        input.source.with_document(|opened, document| {
            input.identity.require_document(opened.file())?;
            let mut assets = Assets {
                source: &input.source,
                target: &screenshots,
                number: index + 1,
                mapped: HashMap::new(),
                budget: &mut asset_budget,
            };
            let anchors = xml::anchors(document)?;
            let offset = logs
                .sequence()
                .checked_add(1)
                .ok_or_else(|| invalid("The capture sequence is too large to merge"))?;
            let started = row
                .started_at
                .or(row.ended_at)
                .expect("reviewed closed journal");
            let boundary_part = logs.begin_source(offset, started, &label)?;
            let mut log_parts = BTreeMap::new();
            let mut anchor_parts = BTreeMap::new();
            let mut failure = None;
            let meta = child(document.root_element(), "meta")
                .ok_or_else(|| invalid("Missing session journal metadata"))?;
            merged.ai_summaries_off |= boolean(meta, "aiSummariesOff")?;
            let declared = number(meta, "logParts")?.unwrap_or(0);
            let status = retrieval::visit(
                opened,
                input.source.id(),
                declared,
                None,
                &mut capture_budget,
                cancelled,
                |entry| {
                    let result = (|| {
                        let file = entry
                            .file
                            .as_deref()
                            .map(|name| assets.copy(name))
                            .transpose()?;
                        let new_part =
                            logs.record(&entry.record, offset, &label, file.as_deref())?;
                        log_parts.entry(entry.part).or_insert(new_part);
                        if anchors.contains(&entry.record.sequence) {
                            anchor_parts.insert(entry.record.sequence, new_part);
                        }
                        Ok(())
                    })();
                    match result {
                        Ok(()) => true,
                        Err(error) => {
                            failure = Some(error);
                            false
                        }
                    }
                },
            )?;
            if let Some(error) = failure {
                return Err(error);
            }
            if status.skipped_lines != 0
                || status.missing_parts != 0
                || status.unreadable_parts != 0
                || status.unclosed_parts != 0
                || status.limited
            {
                return Err(invalid(
                    "A selected journal has incomplete or unreadable capture logs",
                ));
            }
            let map = xml::LogMap {
                offset,
                parts: log_parts,
                anchors: anchor_parts,
            };
            let last = merged.add(document, row, &label, boundary_part, &map, &mut assets)?;
            logs.advance(last);
            Ok(())
        })?;
    }

    let stats = logs.finish()?;
    check_cancelled(cancelled)?;
    let refined = (!merged.ai_summaries_off && !merged.summaries.is_empty())
        .then(|| refine(&merged.summaries))
        .flatten()
        .filter(|text| !text.trim().is_empty() && text.len() <= super::entry_edit::MAX_FIELD_BYTES);
    check_cancelled(cancelled)?;
    let refined_overview = refined.is_some();
    let xml = merged.finish(&staged.id, title, reviewed.len(), stats, refined)?;
    let document = super::parse_document(&xml)?;
    super::journal(&root_path.join(&staged.id), &document)?;
    output.publish_copy(DOCUMENT, xml.as_bytes())?;
    output.sync()?;
    drop(screenshots);
    drop(output);
    for (input, _) in &reviewed {
        check_cancelled(cancelled)?;
        input.review(id)?;
    }
    if !root.same_as(&Directory::open(root_path, false)?)? {
        return Err(invalid("The journal folder changed during the merge"));
    }
    let path = root_path.join(&staged.id);
    staged.publish()?;
    root.sync().map_err(|error| io::Error::new(error.kind(), format!(
        "The merged journal was published at {}, but the journal folder could not be synced ({error})", path.display()
    )))?;
    Ok((path, refined_overview))
}

fn check_cancelled(cancelled: &dyn Fn() -> bool) -> io::Result<()> {
    if cancelled() {
        return Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "Journal merge cancelled",
        ));
    }
    Ok(())
}

struct Stage<'a> {
    root: &'a Directory,
    folder: Directory,
    identity: EntryIdentity,
    name: String,
    id: String,
}

impl<'a> Stage<'a> {
    fn new(root: &'a Directory) -> io::Result<Self> {
        let id = nonce()?;
        let name = format!(".kortty-journal-merge-{id}");
        let folder = root.create_private_subdirectory(OsStr::new(&name))?;
        let identity = folder.identity()?;
        Ok(Self {
            root,
            folder,
            identity,
            name,
            id,
        })
    }

    fn publish(&self) -> io::Result<()> {
        let reopened = self.root.private_deletion_child(OsStr::new(&self.name))?;
        if reopened.identity()? != self.identity {
            return Err(invalid("The journal staging folder changed"));
        }
        self.folder.move_entry(OsStr::new(&self.id), self.root)
    }
}

impl Drop for Stage<'_> {
    fn drop(&mut self) {
        let _ = remove_private_stage(self.root, OsStr::new(&self.name), self.identity);
    }
}

struct Assets<'a> {
    source: &'a Source,
    target: &'a Directory,
    number: usize,
    mapped: HashMap<String, String>,
    budget: &'a mut u64,
}

impl Assets<'_> {
    fn copy(&mut self, reference: &str) -> io::Result<String> {
        if let Some(mapped) = self.mapped.get(reference) {
            return Ok(mapped.clone());
        }
        let name = screenshot_reference(reference)
            .and_then(|path| path.strip_prefix("screenshots/"))
            .filter(|name| !name.ends_with(".orig.png"))
            .ok_or_else(|| invalid("Invalid screenshot reference in a selected journal"))?;
        let journal = Directory::open(self.source.directory(), false)?;
        self.source
            .require_location(self.source.directory(), &journal)?;
        let folder = journal.subdirectory("screenshots", false)?;
        let stem = format!("shot-{}-{}", self.number, self.mapped.len() + 1);
        let target = format!("{stem}.png");
        self.copy_image(&folder, name, &target)?;

        let original = format!(
            "{}.orig.png",
            name.strip_suffix(".png").expect("validated PNG name")
        );
        if folder.has_entry(&original)? {
            self.copy_image(&folder, &original, &format!("{stem}.orig.png"))?;
        }
        self.source
            .require_location(self.source.directory(), &journal)?;
        if !folder.same_as(&journal.subdirectory("screenshots", false)?)? {
            return Err(invalid(
                "The journal screenshot folder changed during the merge",
            ));
        }
        let reference_new = format!("screenshots/{target}");
        self.mapped.insert(reference.into(), reference_new.clone());
        Ok(reference_new)
    }

    fn copy_image(&mut self, folder: &Directory, name: &str, target: &str) -> io::Result<()> {
        let bytes = super::export::screenshot_bytes(
            || super::viewer::screenshot::open_published_image(folder, name),
            MAX_PNG_BYTES.min(*self.budget),
        )?;
        *self.budget -= bytes.len() as u64;
        self.target.publish_copy(target, &bytes)
    }
}

#[derive(Default)]
struct Merged {
    rows: Vec<(Option<super::tree::DateOrder>, String)>,
    markers: Vec<String>,
    entry_ids: HashSet<String>,
    marker_ids: HashSet<String>,
    keywords: BTreeSet<String>,
    summaries: Vec<String>,
    ai_summaries_off: bool,
    descriptions: Vec<String>,
    began: Option<Timestamp>,
    ended: Option<Timestamp>,
    commands: u64,
    screenshots: usize,
    xml_bytes: usize,
}

fn label_text(value: &str, limit: usize) -> String {
    display_text(value)
        .chars()
        .filter(|c| !c.is_control())
        .take(limit)
        .collect()
}

fn tag(name: &str, value: &str) -> String {
    format!("<{name}>{}</{name}>", escape(value))
}

impl Merged {
    fn account_xml(&mut self, bytes: usize) -> io::Result<()> {
        self.xml_bytes += bytes;
        if self.xml_bytes as u64 > MAX_DOCUMENT_BYTES {
            return Err(invalid(
                "The combined journal exceeds the document size limit",
            ));
        }
        Ok(())
    }

    fn add(
        &mut self,
        document: &Document<'_>,
        row: &Summary,
        label: &str,
        boundary_part: u32,
        map: &xml::LogMap,
        assets: &mut Assets<'_>,
    ) -> io::Result<u64> {
        let started = row
            .started_at
            .or(row.ended_at)
            .expect("reviewed closed journal");
        let ended = row.ended_at.expect("reviewed closed journal");
        self.began = Some(self.began.map_or(started, |other| other.min(started)));
        self.ended = Some(self.ended.map_or(ended, |other| other.max(ended)));
        self.commands = self.commands.saturating_add(row.command_count.unwrap_or(0));
        self.keywords.extend(row.keywords.iter().cloned());
        if !row.description.trim().is_empty() {
            self.descriptions
                .push(format!("{label}\n{}", row.description));
        }
        let marker_map = xml::markers(self, document)?;
        let boundary = format!(
            "<entry>{}{}{}{}{}{}{}</entry>",
            tag("id", &nonce()?),
            tag("kind", "SYSTEM"),
            tag("createdAt", &started.to_string()),
            tag("title", label),
            tag("logPart", &boundary_part.to_string()),
            tag("logStartSeq", &map.offset.to_string()),
            tag("logEndSeq", &map.offset.to_string()),
        );
        self.account_xml(boundary.len())?;
        self.rows.push((started.to_string().parse().ok(), boundary));
        let mut last = map.offset;
        let mut final_summaries = Vec::new();
        let mut summaries = Vec::new();
        for entry in entries(document) {
            if self.rows.len() >= MAX_TIMELINE_ROWS.saturating_sub(1) {
                return Err(invalid("The combined timeline has too many entries"));
            }
            let kind = bounded_field(entry, "kind")?;
            if !matches!(bounded_field(entry, "state")?.as_ref(), "RAW" | "FAILED") {
                let target = match kind.as_ref() {
                    "SESSION_SUMMARY" => Some(&mut final_summaries),
                    "AI_SUMMARY" => Some(&mut summaries),
                    _ => None,
                };
                if let Some(target) = target {
                    let text = bounded_field(entry, "text")?;
                    if !text.trim().is_empty() && !target.iter().any(|prior| prior == &text) {
                        target.push(text);
                    }
                }
            }
            let date: Option<super::tree::DateOrder> = number(entry, "createdAt")?;
            if let Some(date) = &date {
                let time = date.timestamp();
                self.began = self.began.map(|other| other.min(time));
                self.ended = self.ended.map(|other| other.max(time));
            }
            let result = xml::entry(self, entry, label, map, &marker_map, assets)?;
            last = last.max(result.last);
            self.account_xml(result.xml.len())?;
            self.rows.push((date, result.xml));
        }
        if !final_summaries.is_empty() {
            summaries = final_summaries;
        }
        if !summaries.is_empty() {
            let text = format!("{label}\n{}", summaries.join("\n\n"));
            self.account_xml(text.len())?;
            self.summaries.push(text);
        }
        Ok(last)
    }

    fn finish(
        mut self,
        id: &str,
        title: &str,
        sources: usize,
        stats: log::Stats,
        refined: Option<String>,
    ) -> io::Result<String> {
        self.rows
            .sort_by(|(left, _), (right, _)| match (left, right) {
                (Some(left), Some(right)) => left.cmp(right),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            });
        let mut xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<session-journal formatVersion=\"1\" id=\"{id}\"><meta>"
        );
        let ended = self.ended.expect("merged closed journals").to_string();
        let description = self.descriptions.join("\n\n");
        if description.len() > super::entry_edit::MAX_FIELD_BYTES {
            return Err(invalid(
                "The combined description exceeds the journal text limit",
            ));
        }
        for (name, value) in [
            ("title", title.to_owned()),
            ("titleManuallySet", "true".into()),
            ("description", description),
            ("connectionName", format!("{sources} merged terminals")),
            (
                "startedAt",
                self.began.expect("merged closed journals").to_string(),
            ),
            ("endedAt", ended.clone()),
            ("logFormat", "JSON".into()),
            ("merged", "true".into()),
            ("logParts", stats.parts.to_string()),
            ("logEntryCount", stats.records.to_string()),
            ("commandCount", self.commands.to_string()),
            ("screenshotCount", self.screenshots.to_string()),
            ("lastSummarizedSeq", stats.last.to_string()),
        ] {
            xml.push_str(&tag(name, &value));
        }
        if self.ai_summaries_off {
            xml.push_str("<aiSummariesOff>true</aiSummariesOff>");
        }
        xml.push_str("<aiKeywords>");
        for keyword in self.keywords {
            xml.push_str(&tag("keyword", &keyword));
        }
        xml.push_str("</aiKeywords></meta><entries>");
        for (_, row) in self.rows {
            xml.push_str(&row);
        }
        if !self.summaries.is_empty() {
            let overview = refined.unwrap_or_else(|| self.summaries.join("\n\n"));
            if overview.len() > super::entry_edit::MAX_FIELD_BYTES {
                return Err(invalid(
                    "The combined overview exceeds the journal text limit",
                ));
            }
            let _ = write!(
                xml,
                "<entry>{}{}{}{}{}{}</entry>",
                tag("id", &nonce()?),
                tag("kind", "SESSION_SUMMARY"),
                tag("state", "SUMMARIZED"),
                tag("createdAt", &ended),
                tag("title", "Merged session overview"),
                tag("text", &overview),
            );
        }
        xml.push_str("</entries><markerDefinitions>");
        for marker in self.markers {
            xml.push_str(&marker);
        }
        xml.push_str("</markerDefinitions></session-journal>");
        if xml.len() as u64 > MAX_DOCUMENT_BYTES {
            return Err(invalid(
                "The combined journal exceeds the document size limit",
            ));
        }
        Ok(xml)
    }
}

#[cfg(test)]
mod tests;
