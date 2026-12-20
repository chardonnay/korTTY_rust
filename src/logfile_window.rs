use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use iced::keyboard::Modifiers;
use iced::widget::{
    button, checkbox, column, container, mouse_area, pick_list, rich_text, row, scrollable, space,
    text, text_input, tooltip,
};
use iced::{Color, Element, Font, Length, Point, Task};

use crate::profile;
use crate::terminal_theme::Rgb;
use crate::workspace::dialog_design;
use crate::workspace::dialog_design::table_sort::SortColumns;

mod badge_editor;
#[cfg(test)]
pub(crate) use badge_editor::Message as BadgeMessage;
pub(crate) mod catalog;
mod deletion;
pub(crate) mod document;
mod navigation;
mod range;
pub(crate) mod style;
pub(crate) mod zstandard;

use catalog::{Compression, Entry, Format, Report, badges};
use document::{Document, ExportFormat, PAGE_LINES, Page};

const CATALOG_PAGE: usize = 100;
pub(crate) const MANAGER_TITLE: &str = "Logfile Manager";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FileType {
    Any,
    Format(Format),
}

impl fmt::Display for FileType {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::Any => "All types",
            Self::Format(format) => format.label(),
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Packing {
    Any,
    Compression(Compression),
}

impl fmt::Display for Packing {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::Any => "All compression",
            Self::Compression(compression) => compression.label(),
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DateRange {
    Any,
    Today,
    Week,
    Month,
}

impl fmt::Display for DateRange {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::Any => "All dates",
            Self::Today => "Today",
            Self::Week => "Last 7 days",
            Self::Month => "Last 30 days",
        })
    }
}

impl DateRange {
    fn fields(self, today: jiff::civil::Date) -> range::Fields {
        let days = match self {
            Self::Any => return range::Fields::default(),
            Self::Today => 0,
            Self::Week => 6,
            Self::Month => 29,
        };
        let earliest = today
            .checked_sub(jiff::Span::new().days(days))
            .unwrap_or(today);
        range::Fields::dates(earliest, today)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CatalogSortColumn {
    File,
    Connection,
    Started,
    Size,
    Format,
    Compression,
    Deletable,
    Folder,
}

impl CatalogSortColumn {
    fn compare(self, left: &Entry, right: &Entry) -> std::cmp::Ordering {
        let format_rank = |format| match format {
            Format::Text => 0,
            Format::Xml => 1,
            Format::Json => 2,
        };
        let compression_rank = |compression| match compression {
            Compression::None => 0,
            Compression::Gzip => 1,
            Compression::Zstd => 2,
            Compression::Bzip2 => 3,
        };
        let deletion_rank = |entry: &Entry| {
            if entry.live {
                2
            } else {
                match entry.hold() {
                    Some(false) => 0,
                    Some(true) => 1,
                    None => 3,
                }
            }
        };
        match self {
            Self::File => left
                .filename()
                .to_lowercase()
                .cmp(&right.filename().to_lowercase()),
            Self::Connection => left.connection().cmp(right.connection()),
            Self::Started => left.started_at().cmp(&right.started_at()),
            Self::Size => left.size().cmp(&right.size()),
            Self::Format => format_rank(left.format()).cmp(&format_rank(right.format())),
            Self::Compression => {
                compression_rank(left.compression()).cmp(&compression_rank(right.compression()))
            }
            Self::Deletable => deletion_rank(left).cmp(&deletion_rank(right)),
            Self::Folder => left.folder().cmp(&right.folder()),
        }
    }
}

#[derive(Clone, Debug)]
pub enum Message {
    Close,
    View,
    Refresh,
    Scanned(Result<Report, String>),
    Select(PathBuf),
    NavigateSelection(PathBuf, Modifiers, bool),
    SelectAll,
    ToggleSelection(PathBuf, bool),
    ClearSelection,
    Filter(String),
    FileType(FileType),
    Packing(Packing),
    Date(DateRange),
    DateField(range::Field, String),
    ClearFilters,
    SortCatalog(CatalogSortColumn),
    CatalogPage(bool),
    AddFolder,
    OpenFolder,
    FolderPrepared(Result<PathBuf, String>),
    FolderOpened(Result<(), String>),
    ForgetFolder,
    EditBadges,
    Badge(badge_editor::Message),
    BadgeClose(u64, bool),
    BadgesReady(Result<Arc<badges::Prepared>, String>),
    BadgesApplied {
        report: Option<Report>,
        notice: String,
        keep_draft: bool,
    },
    ToggleHold,
    Delete,
    DeleteFinished(String),
    DeleteScanned {
        report: Result<Report, String>,
        notice: String,
    },
    Export,
    SelectViewerRow(u64, usize),
    ViewerContext(u64, usize, Point),
    DismissViewerContext,
    ExportSelection,
    PromptPath(String),
    ExportFormat(ExportFormat),
    ExportPacking(Packing),
    ExportDateField(range::Field, String),
    ExportUseRange(bool),
    ExportDestinationPicked(u64, Option<PathBuf>),
    Confirm,
    Dismiss,
    CancelWork,
    WorkFailed(String),
    Changed(Result<&'static str, String>),
    Opened(Result<Box<Opened>, String>),
    Page(Result<Page, String>, bool),
    FocusSearch,
    FindText(String),
    Find(bool),
    Found(Result<Option<(usize, Page)>, String>),
    GoLine(String),
    Jump,
    PageTurn(bool),
    Bottom,
    HighlightLinks(bool),
    HighlightKeywords(bool),
    KeywordSet(style::Choice),
    CopyLink(style::Link),
}

#[derive(Clone, Debug)]
pub struct Opened {
    entry: Entry,
    document: Arc<Document>,
    page: Page,
}

struct Manager {
    entries: Vec<Entry>,
    selected: BTreeSet<PathBuf>,
    selection_anchor: Option<PathBuf>,
    lead: Option<PathBuf>,
    modifiers: Modifiers,
    filter: String,
    file_type: FileType,
    packing: Packing,
    date: Option<DateRange>,
    range: range::Fields,
    sort: SortColumns<CatalogSortColumn>,
    page: usize,
}

impl Default for Manager {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            selected: BTreeSet::new(),
            selection_anchor: None,
            lead: None,
            modifiers: Modifiers::empty(),
            filter: String::new(),
            file_type: FileType::Any,
            packing: Packing::Any,
            date: None,
            range: range::Fields::default(),
            sort: SortColumns::descending(CatalogSortColumn::Started),
            page: 0,
        }
    }
}

impl Manager {
    fn order_entries(&mut self) {
        let sort = &self.sort;
        self.entries.sort_by(|left, right| {
            sort.compare(|column| column.compare(left, right))
                .then_with(|| right.started_at().cmp(&left.started_at()))
                .then_with(|| right.path.cmp(&left.path))
        });
    }

    fn sort_by_column(&mut self, column: CatalogSortColumn) {
        self.sort.select(column, self.modifiers.shift());
        self.order_entries();
        self.page = self
            .lead
            .as_ref()
            .and_then(|path| self.filtered().position(|entry| &entry.path == path))
            .unwrap_or_default()
            / CATALOG_PAGE;
    }

    fn filtered(&self) -> impl Iterator<Item = &Entry> {
        let query = self.filter.trim().to_lowercase();
        let range = self.range.evaluate().catalog();
        let now = (!range.is_open()).then(jiff::Zoned::now);
        self.entries
            .iter()
            .filter(move |entry| {
                self.file_type == FileType::Any
                    || self.file_type == FileType::Format(entry.format())
            })
            .filter(move |entry| {
                self.packing == Packing::Any
                    || self.packing == Packing::Compression(entry.compression())
            })
            .filter(move |entry| {
                now.as_ref()
                    .is_none_or(|now| range.overlaps(entry.started_at(), entry.ended_at(now)))
            })
            .filter(move |entry| query.is_empty() || entry.matches(&query))
    }

    fn selected(&self) -> Option<&Entry> {
        if self.selected.len() != 1 {
            return None;
        }
        self.page_entries()
            .find(|entry| self.selected.contains(&entry.path))
    }

    fn first_selected(&self) -> Option<&Entry> {
        self.selected_entries().next()
    }

    fn selected_entries(&self) -> impl Iterator<Item = &Entry> {
        self.filtered()
            .filter(|entry| self.selected.contains(&entry.path))
    }

    fn page_entries(&self) -> impl Iterator<Item = &Entry> {
        self.filtered()
            .skip(self.page * CATALOG_PAGE)
            .take(CATALOG_PAGE)
    }

    fn select(&mut self, path: PathBuf, toggle: Option<bool>) {
        if !self.page_entries().any(|entry| entry.path == path) {
            return;
        }
        self.lead = Some(path.clone());
        let extend = self.modifiers.command();
        if toggle.is_none()
            && self.modifiers.shift()
            && let Some(anchor) = &self.selection_anchor
        {
            let paths: Vec<_> = self.filtered().map(|entry| &entry.path).collect();
            if let (Some(first), Some(last)) = (
                paths.iter().position(|&candidate| candidate == anchor),
                paths.iter().position(|&candidate| candidate == &path),
            ) {
                let range = paths[first.min(last)..=first.max(last)]
                    .iter()
                    .map(|path| (*path).clone())
                    .collect::<Vec<_>>();
                if !extend {
                    self.selected.clear();
                }
                self.selected.extend(range);
                return;
            }
        }
        if toggle.is_none() && !extend {
            self.selected.clear();
        }
        if toggle.unwrap_or_else(|| !self.selected.contains(&path)) {
            self.selected.insert(path.clone());
        } else {
            self.selected.remove(&path);
        }
        self.selection_anchor = Some(path);
    }

    fn reset_filter_page(&mut self) {
        self.page = 0;
        let selected = self
            .filtered()
            .filter(|entry| self.selected.contains(&entry.path))
            .map(|entry| entry.path.clone())
            .collect();
        self.selected = selected;
        if self
            .selection_anchor
            .as_ref()
            .is_some_and(|path| !self.selected.contains(path))
        {
            self.selection_anchor = None;
        }
        if self
            .lead
            .as_ref()
            .is_some_and(|path| !self.selected.contains(path))
        {
            self.lead = None;
        }
    }

    fn receive_entries(&mut self, entries: Vec<Entry>) {
        let previous = std::mem::replace(&mut self.entries, entries);
        self.order_entries();
        let prior: BTreeMap<_, _> = previous.iter().map(|entry| (&entry.path, entry)).collect();
        let keep = self
            .filtered()
            .filter(|entry| {
                self.selected.contains(&entry.path)
                    && prior
                        .get(&entry.path)
                        .is_some_and(|previous| previous.same_log(entry))
            })
            .map(|entry| entry.path.clone())
            .collect::<BTreeSet<_>>();
        self.selected = keep;
        if self
            .selection_anchor
            .as_ref()
            .is_some_and(|path| !self.selected.contains(path))
        {
            self.selection_anchor = None;
        }
        if self
            .lead
            .as_ref()
            .is_some_and(|path| !self.selected.contains(path))
        {
            self.lead = None;
        }
        self.page = self
            .page
            .min(self.filtered().count().saturating_sub(1) / CATALOG_PAGE);
    }
}

struct Viewer {
    entry: Entry,
    document: Option<Arc<Document>>,
    page: Option<Page>,
    query: String,
    hit: Option<usize>,
    go_line: String,
    scroll: iced::widget::Id,
    page_revision: u64,
    styling: RefCell<style::Cache>,
    selected_rows: BTreeSet<usize>,
    selection_anchor: Option<usize>,
    modifiers: Modifiers,
    context: Option<(usize, Point)>,
}

impl Viewer {
    fn set_page(&mut self, page: Page) {
        self.page_revision = self.page_revision.wrapping_add(1);
        self.page = Some(page);
        self.selection_anchor = None;
        self.context = None;
    }

    fn contains_row(&self, revision: u64, index: usize) -> bool {
        self.page_revision == revision
            && self
                .page
                .as_ref()
                .is_some_and(|page| (page.first..page.first + page.lines.len()).contains(&index))
    }

    fn select_row(&mut self, index: usize) {
        self.context = None;
        let add = self.modifiers.command();
        if self.modifiers.shift()
            && let Some(anchor) = self.selection_anchor
        {
            if !add {
                self.selected_rows.clear();
            }
            self.selected_rows
                .extend(anchor.min(index)..=anchor.max(index));
            return;
        }
        if !add {
            self.selected_rows.clear();
        }
        if !self.selected_rows.insert(index) {
            self.selected_rows.remove(&index);
        }
        self.selection_anchor = Some(index);
    }
}

enum Mode {
    Manager(Box<Manager>),
    Viewer(Box<Viewer>),
}

enum Prompt {
    AddFolder(String),
    Badges(Box<badge_editor::Editor>),
    Delete(deletion::Batch),
    Export(Box<ExportDraft>),
}

struct ExportDraft {
    entry: Entry,
    selected_rows: Option<BTreeSet<usize>>,
    path: String,
    format: ExportFormat,
    packing: Compression,
    range: range::Fields,
    use_range: bool,
    destination_request: Option<u64>,
}

impl ExportDraft {
    fn active_range(&self) -> Option<range::Range> {
        if self.use_range {
            self.range.evaluate().export()
        } else {
            Some(range::Range::default())
        }
    }

    fn suggested_path(&self) -> String {
        self.entry.export_path_with_selection(
            self.format,
            self.packing,
            self.active_range().unwrap_or_default(),
            self.selected_rows.is_some(),
        )
    }

    fn edit(&mut self, change: impl FnOnce(&mut Self)) {
        let generated = self.path == self.suggested_path();
        change(self);
        if generated {
            self.path = self.suggested_path();
        }
    }
}

pub struct Window {
    mode: Mode,
    prompt: Option<Prompt>,
    badge_close: Option<u64>,
    pending: Option<Arc<AtomicBool>>,
    notice: String,
    navigation: navigation::Navigation,
}

impl Window {
    pub fn manager() -> Self {
        Self {
            mode: Mode::Manager(Box::default()),
            prompt: None,
            badge_close: None,
            pending: None,
            notice: String::new(),
            navigation: navigation::Navigation::default(),
        }
    }

    pub fn viewer_for_selection(&self) -> Option<Self> {
        if self.pending.is_some() || self.prompt.is_some() {
            return None;
        }
        let Mode::Manager(manager) = &self.mode else {
            return None;
        };
        let entry = manager.selected()?.clone();
        Some(Self {
            mode: Mode::Viewer(Box::new(Viewer {
                entry,
                document: None,
                page: None,
                query: String::new(),
                hit: None,
                go_line: String::new(),
                scroll: iced::widget::Id::unique(),
                page_revision: 0,
                styling: RefCell::default(),
                selected_rows: BTreeSet::new(),
                selection_anchor: None,
                modifiers: Modifiers::empty(),
                context: None,
            })),
            prompt: None,
            badge_close: None,
            pending: None,
            notice: String::new(),
            navigation: navigation::Navigation::default(),
        })
    }

    pub fn is_manager(&self) -> bool {
        matches!(self.mode, Mode::Manager(_))
    }

    pub(crate) fn viewer_path(&self) -> Option<&Path> {
        match &self.mode {
            Mode::Viewer(viewer) => Some(&viewer.entry.path),
            Mode::Manager(_) => None,
        }
    }

    pub(crate) fn busy(&self) -> bool {
        self.pending.is_some()
    }

    pub(crate) fn begin_export_destination(&mut self, request: u64) -> Option<PathBuf> {
        let Some(Prompt::Export(draft)) = &mut self.prompt else {
            return None;
        };
        if self.pending.is_some() || draft.destination_request.is_some() {
            return None;
        }
        draft.active_range()?;
        draft.destination_request = Some(request);
        Some(PathBuf::from(draft.path.trim()))
    }

    pub(crate) fn operation_active(&self) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|flag| !flag.load(Ordering::Relaxed))
    }

    pub(crate) fn badge_dirty(&self) -> bool {
        matches!(&self.prompt, Some(Prompt::Badges(editor)) if editor.dirty())
    }

    pub(crate) fn badge_editor_open(&self) -> bool {
        matches!(self.prompt, Some(Prompt::Badges(_)))
    }

    pub(crate) fn badge_needs_close_decision(&self) -> bool {
        self.badge_editor_open() && (self.busy() || self.badge_dirty())
    }

    pub(crate) fn badge_close_token(&self) -> Option<u64> {
        self.badge_close
    }

    pub(crate) fn prompt_badge_close(&mut self, token: u64) {
        if self.badge_dirty() && !self.busy() {
            self.badge_close = Some(token);
        }
    }

    pub(crate) fn cancel_badge_close(&mut self) {
        self.badge_close = None;
    }

    #[cfg(test)]
    pub(crate) fn open_badge_editor_for_test(
        &mut self,
        root: &Path,
        entry: &Entry,
    ) -> io::Result<()> {
        let prepared = badges::prepare(root, vec![badges::Target::from_entry(entry)], &|| false)?;
        let _ = self.update(Message::BadgesReady(Ok(Arc::new(prepared))));
        Ok(())
    }

    pub(crate) fn modifiers(&mut self, modifiers: Modifiers) {
        match &mut self.mode {
            Mode::Manager(manager) => manager.modifiers = modifiers,
            Mode::Viewer(viewer) => viewer.modifiers = modifiers,
        }
    }

    pub(crate) fn escape_action(&self) -> Message {
        if let Some(token) = self.badge_close {
            Message::BadgeClose(token, false)
        } else if self.busy() {
            Message::CancelWork
        } else if self.prompt.is_some() {
            Message::Dismiss
        } else if matches!(&self.mode, Mode::Viewer(viewer) if viewer.context.is_some()) {
            Message::DismissViewerContext
        } else {
            Message::Close
        }
    }

    pub fn title(&self) -> String {
        match &self.mode {
            Mode::Manager(_) => MANAGER_TITLE.into(),
            Mode::Viewer(viewer) => format!("Logfile Viewer — {}", viewer.entry.filename()),
        }
    }

    pub fn initialize(&mut self) -> Task<Message> {
        self.refresh()
    }

    fn refresh(&mut self) -> Task<Message> {
        match &self.mode {
            Mode::Manager(_) => self.work("Loading logfiles…", |cancelled| {
                Message::Scanned(result(
                    profile::root().and_then(|root| catalog::scan(&root, cancelled)),
                ))
            }),
            Mode::Viewer(viewer) => {
                let entry = viewer.entry.clone();
                let first = viewer.page.as_ref().map_or(0, |page| page.first);
                let already_open = viewer.document.is_some();
                self.work("Reading logfile…", move |cancelled| {
                    let open = || -> io::Result<_> {
                        let entry = if already_open {
                            entry.refresh()?
                        } else {
                            entry
                        };
                        let document = Arc::new(Document::open(&entry, cancelled)?);
                        let page = document.page(first, cancelled)?;
                        Ok(Box::new(Opened {
                            entry,
                            document,
                            page,
                        }))
                    };
                    Message::Opened(result(open()))
                })
            }
        }
    }

    fn work(
        &mut self,
        status: &'static str,
        run: impl FnOnce(&dyn Fn() -> bool) -> Message + Send + 'static,
    ) -> Task<Message> {
        let flag = Arc::new(AtomicBool::new(false));
        self.pending = Some(Arc::clone(&flag));
        self.notice = status.into();
        let (send, receive) = async_channel::bounded(1);
        if let Err(error) = std::thread::Builder::new()
            .name("kortty-logfile".into())
            .spawn(move || {
                let message = run(&|| flag.load(Ordering::Relaxed));
                let _ = send.try_send(message);
            })
        {
            self.pending = None;
            self.notice = error.to_string();
            return Task::none();
        }
        Task::future(async move {
            receive.recv().await.unwrap_or_else(|_| {
                Message::WorkFailed("The logfile operation stopped unexpectedly.".into())
            })
        })
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ExportDestinationPicked(request, path) => {
                return self.finish_export_destination(request, path);
            }
            Message::FocusSearch => {
                if self.search_available() {
                    return self.focus_search();
                }
            }
            Message::WorkFailed(error) => {
                self.pending = None;
                if let Some(Prompt::Badges(editor)) = &mut self.prompt {
                    editor.report_apply_failure(error.clone());
                }
                self.notice = error;
            }
            Message::Scanned(scanned) => {
                self.pending = None;
                match scanned {
                    Ok(report) => {
                        if let Mode::Manager(manager) = &mut self.mode {
                            manager.receive_entries(report.entries);
                            self.notice = if report.skipped != 0 || report.bounded {
                                format!(
                                    "{} logfiles · {} unavailable entries{}",
                                    manager.entries.len(),
                                    report.skipped,
                                    if report.bounded {
                                        " · catalog limit reached"
                                    } else {
                                        ""
                                    }
                                )
                            } else {
                                format!("{} logfiles", manager.entries.len())
                            };
                        }
                    }
                    Err(error) => self.notice = error,
                }
            }
            Message::Opened(opened) => {
                self.pending = None;
                match opened {
                    Ok(opened) => {
                        if let Mode::Viewer(viewer) = &mut self.mode {
                            viewer.entry = opened.entry;
                            viewer.document = Some(opened.document);
                            viewer.set_page(opened.page);
                            viewer.selected_rows.clear();
                            viewer.hit = None;
                            self.notice.clear();
                        }
                    }
                    Err(error) => self.notice = error,
                }
            }
            Message::Page(page, bottom) => {
                self.pending = None;
                match page {
                    Ok(page) => {
                        if let Mode::Viewer(viewer) = &mut self.mode {
                            viewer.set_page(page);
                            self.notice.clear();
                            return scroll_page(viewer, bottom);
                        }
                    }
                    Err(error) => self.notice = error,
                }
            }
            Message::Found(found) => {
                self.pending = None;
                match found {
                    Ok(Some((line, page))) => {
                        if let Mode::Viewer(viewer) = &mut self.mode {
                            viewer.set_page(page);
                            viewer.hit = Some(line);
                            self.notice = format!("Found at line {}", line + 1);
                            return scroll_page(viewer, false);
                        }
                    }
                    Ok(None) => self.notice = "No matching displayed text.".into(),
                    Err(error) => self.notice = error,
                }
            }
            Message::Changed(changed) => {
                self.pending = None;
                match changed {
                    Ok("Exported logfile.") => self.notice = "Exported logfile.".into(),
                    Ok(_) => return self.refresh(),
                    Err(error) => self.notice = error,
                }
            }
            Message::DeleteFinished(notice) => {
                return self.work("Refreshing logfiles…", move |cancelled| {
                    let report = profile::root().and_then(|root| catalog::scan(&root, cancelled));
                    Message::DeleteScanned {
                        report: result(report),
                        notice,
                    }
                });
            }
            Message::DeleteScanned { report, mut notice } => {
                self.pending = None;
                match report {
                    Ok(report) => {
                        if let Mode::Manager(manager) = &mut self.mode {
                            manager.receive_entries(report.entries);
                        }
                    }
                    Err(error) => {
                        notice.push_str(&format!(" Could not refresh the logfile list: {error}"));
                    }
                }
                self.notice = notice;
            }
            Message::FolderOpened(opened) => {
                self.pending = None;
                self.notice = opened
                    .err()
                    .unwrap_or_else(|| "Opened the logfile folder.".into());
            }
            Message::BadgesReady(result) => {
                let cancelled = self
                    .pending
                    .take()
                    .is_some_and(|flag| flag.load(Ordering::Relaxed));
                match result {
                    _ if cancelled => self.notice = "Loading logfile badges was cancelled.".into(),
                    Ok(prepared) => {
                        self.notice.clear();
                        self.prompt = Some(Prompt::Badges(Box::new(badge_editor::Editor::new(
                            prepared,
                        ))));
                    }
                    Err(error) => self.notice = error,
                }
            }
            Message::BadgesApplied {
                report,
                notice,
                keep_draft,
            } => {
                self.pending = None;
                if let (Some(report), Mode::Manager(manager)) = (report, &mut self.mode) {
                    manager.receive_entries(report.entries);
                }
                if keep_draft {
                    if let Some(Prompt::Badges(editor)) = &mut self.prompt {
                        editor.report_apply_failure(notice.clone());
                    }
                } else if self.badge_editor_open() {
                    self.prompt = None;
                }
                self.notice = notice;
            }
            Message::CancelWork => {
                if let Some(flag) = &self.pending {
                    flag.store(true, Ordering::Relaxed);
                    self.notice = "Cancelling…".into();
                }
            }
            _ if self.pending.is_some() => {}
            _ if self.badge_close.is_some() => {}
            _ if matches!(&self.prompt, Some(Prompt::Export(draft)) if draft.destination_request.is_some()) =>
                {}
            Message::Dismiss => {
                let origin = match self.prompt.take() {
                    Some(Prompt::AddFolder(_)) => Some("Add Folder…"),
                    Some(Prompt::Delete(_)) => Some("Delete…"),
                    Some(Prompt::Export(_)) => Some("Export…"),
                    Some(Prompt::Badges(_)) => Some("Badges…"),
                    _ => None,
                };
                if let Some(label) = origin {
                    return crate::settings_search::focus_if_present(
                        self.navigation.action_id(label),
                    );
                }
            }
            Message::NavigateSelection(path, modifiers, toggle) => {
                return self.navigate_selection(path, modifiers, toggle);
            }
            Message::SelectAll if self.pending.is_none() && self.prompt.is_none() => {
                if let Mode::Manager(manager) = &mut self.mode {
                    let paths: Vec<_> =
                        manager.filtered().map(|entry| entry.path.clone()).collect();
                    if manager.lead.is_none() {
                        manager.lead = paths.first().cloned();
                    }
                    manager.selected.extend(paths);
                    return self.navigation.reveal_lead();
                }
            }
            Message::Confirm => return self.confirm(),
            Message::Badge(message) => {
                if let Some(Prompt::Badges(editor)) = &mut self.prompt {
                    editor.update(message);
                }
            }
            Message::PromptPath(value) if value.len() <= 4096 => match &mut self.prompt {
                Some(Prompt::AddFolder(path)) => *path = value,
                Some(Prompt::Export(draft)) => draft.path = value,
                _ => {}
            },
            Message::ExportFormat(value) => {
                if let Some(Prompt::Export(draft)) = &mut self.prompt {
                    draft.edit(|draft| draft.format = value);
                }
            }
            Message::ExportPacking(Packing::Compression(value)) => {
                if let Some(Prompt::Export(draft)) = &mut self.prompt {
                    draft.edit(|draft| draft.packing = value);
                }
            }
            Message::ExportDateField(field, value) => {
                if let Some(Prompt::Export(draft)) = &mut self.prompt {
                    draft.edit(|draft| draft.range.set(field, value));
                }
            }
            Message::ExportUseRange(enabled) => {
                if let Some(Prompt::Export(draft)) = &mut self.prompt {
                    draft.edit(|draft| draft.use_range = enabled);
                }
            }
            _ if self.prompt.is_some() => {}
            Message::Refresh => return self.refresh(),
            message => match &mut self.mode {
                Mode::Manager(manager) => match message {
                    Message::Select(path) => manager.select(path, None),
                    Message::ToggleSelection(path, selected) => {
                        manager.select(path, Some(selected))
                    }
                    Message::ClearSelection => {
                        manager.selected.clear();
                        manager.selection_anchor = None;
                    }
                    Message::Filter(value) if value.len() <= 512 => {
                        manager.filter = value;
                        manager.reset_filter_page();
                    }
                    Message::FileType(value) => {
                        manager.file_type = value;
                        manager.reset_filter_page();
                    }
                    Message::Packing(value) => {
                        manager.packing = value;
                        manager.reset_filter_page();
                    }
                    Message::Date(value) => {
                        manager.date = Some(value);
                        manager.range = value.fields(jiff::Zoned::now().date());
                        manager.reset_filter_page();
                    }
                    Message::DateField(field, value) => {
                        manager.date = None;
                        manager.range.set(field, value);
                        manager.reset_filter_page();
                    }
                    Message::ClearFilters => {
                        manager.filter.clear();
                        manager.file_type = FileType::Any;
                        manager.packing = Packing::Any;
                        manager.date = None;
                        manager.range = range::Fields::default();
                        manager.reset_filter_page();
                    }
                    Message::SortCatalog(column) => {
                        manager.sort_by_column(column);
                        return self.navigation.reveal_lead();
                    }
                    Message::CatalogPage(true)
                        if (manager.page + 1) * CATALOG_PAGE < manager.filtered().count() =>
                    {
                        manager.page += 1;
                    }
                    Message::CatalogPage(false) => manager.page = manager.page.saturating_sub(1),
                    Message::AddFolder => self.prompt = Some(Prompt::AddFolder(String::new())),
                    Message::OpenFolder => {
                        if let Some(entry) = manager.first_selected().cloned() {
                            return self.work("Opening logfile folder…", move |cancelled| {
                                Message::FolderPrepared(result(
                                    catalog::check_cancel(&cancelled)
                                        .and_then(|()| entry.checked_folder()),
                                ))
                            });
                        }
                    }
                    Message::ForgetFolder => {
                        if let Some(folder) = manager
                            .first_selected()
                            .and_then(Entry::forgettable_folder)
                            .map(Path::to_path_buf)
                        {
                            return self.work("Forgetting logfile folder…", move |cancelled| {
                                let forget = || {
                                    catalog::check_cancel(&cancelled)?;
                                    catalog::forget_folder(&profile::root()?, &folder)?;
                                    Ok("Forgot logfile folder.")
                                };
                                Message::Changed(result(forget()))
                            });
                        }
                    }
                    Message::EditBadges => {
                        let targets = manager
                            .filtered()
                            .filter(|entry| manager.selected.contains(&entry.path))
                            .map(badges::Target::from_entry)
                            .collect::<Vec<_>>();
                        if !targets.is_empty() {
                            return self.work("Loading logfile badges…", move |cancelled| {
                                Message::BadgesReady(result(profile::root().and_then(|root| {
                                    badges::prepare(&root, targets, cancelled).map(Arc::new)
                                })))
                            });
                        }
                    }
                    Message::ToggleHold => {
                        if let Some((entry, held)) = manager
                            .selected()
                            .filter(|entry| !entry.live)
                            .and_then(|entry| entry.hold().map(|held| (entry.clone(), held)))
                        {
                            return self.work("Updating hold…", move |cancelled| {
                                let change = || {
                                    catalog::check_cancel(&cancelled)?;
                                    entry.set_hold(!held)?;
                                    Ok("Updated logfile hold.")
                                };
                                Message::Changed(result(change()))
                            });
                        }
                    }
                    Message::Delete => {
                        let batch = deletion::Batch::plan(manager.selected_entries());
                        if batch.is_empty() {
                            self.notice = batch.skipped();
                        } else {
                            self.prompt = Some(Prompt::Delete(batch));
                        }
                    }
                    Message::Export => {
                        let preset = manager.range.evaluate().catalog();
                        self.prompt = manager
                            .selected()
                            .filter(|entry| !entry.live)
                            .cloned()
                            .map(|entry| export_prompt(entry, preset));
                        if self.prompt.is_some() {
                            return crate::settings_search::focus_if_present(
                                self.navigation.export_format.clone(),
                            );
                        }
                    }
                    _ => {}
                },
                Mode::Viewer(viewer) => match message {
                    Message::SelectViewerRow(revision, index)
                        if viewer.contains_row(revision, index) =>
                    {
                        viewer.select_row(index);
                    }
                    Message::ViewerContext(revision, index, point)
                        if viewer.contains_row(revision, index) =>
                    {
                        if !viewer.selected_rows.contains(&index) {
                            viewer.selected_rows.clear();
                            viewer.selected_rows.insert(index);
                            viewer.selection_anchor = Some(index);
                        }
                        viewer.context = Some((index, point));
                    }
                    Message::DismissViewerContext => viewer.context = None,
                    Message::FindText(value) if value.len() <= 512 => {
                        viewer.query = value;
                        viewer.hit = None;
                    }
                    Message::GoLine(value) if value.len() <= 16 => viewer.go_line = value,
                    Message::Find(backwards) => {
                        if let Some(document) = viewer.document.clone() {
                            let query = viewer.query.clone();
                            let after = viewer.hit.or_else(|| {
                                viewer
                                    .page
                                    .as_ref()
                                    .and_then(|page| page.first.checked_sub(1))
                            });
                            return self.work("Searching logfile…", move |cancelled| {
                                let search = || -> io::Result<_> {
                                    document
                                        .search(&query, after, backwards, cancelled)?
                                        .map(|line| {
                                            document.page(line, cancelled).map(|page| (line, page))
                                        })
                                        .transpose()
                                };
                                Message::Found(result(search()))
                            });
                        }
                    }
                    Message::Jump => {
                        if let (Ok(line), Some(document)) =
                            (viewer.go_line.parse::<usize>(), viewer.document.clone())
                            && (1..=document.lines()).contains(&line)
                        {
                            return self.page(document, line - 1, false);
                        }
                        self.notice = "Enter a line number within this logfile.".into();
                    }
                    Message::PageTurn(forward) => {
                        if let (Some(document), Some(page)) =
                            (viewer.document.clone(), &viewer.page)
                        {
                            let first = if forward {
                                page.first + PAGE_LINES
                            } else {
                                page.first.saturating_sub(PAGE_LINES)
                            };
                            return self.page(document, first, false);
                        }
                    }
                    Message::Bottom => {
                        if let Some(document) = viewer.document.clone() {
                            let first = document.lines().saturating_sub(PAGE_LINES);
                            return self.page(document, first, true);
                        }
                    }
                    Message::Export | Message::ExportSelection
                        if !viewer.entry.live && viewer.document.is_some() =>
                    {
                        let selecting = matches!(message, Message::ExportSelection);
                        if selecting && viewer.selected_rows.is_empty() {
                            return Task::none();
                        }
                        viewer.context = None;
                        let mut draft = export_draft(viewer.entry.clone(), range::Range::default());
                        if selecting {
                            draft.selected_rows = Some(viewer.selected_rows.clone());
                            draft.path = draft.suggested_path();
                        }
                        self.prompt = Some(Prompt::Export(Box::new(draft)));
                        return crate::settings_search::focus_if_present(
                            self.navigation.export_format.clone(),
                        );
                    }
                    _ => {}
                },
            },
        }
        Task::none()
    }

    fn page(&mut self, document: Arc<Document>, line: usize, bottom: bool) -> Task<Message> {
        self.work("Loading page…", move |cancelled| {
            Message::Page(result(document.page(line, cancelled)), bottom)
        })
    }

    fn confirm(&mut self) -> Task<Message> {
        if matches!(&self.prompt, Some(Prompt::Export(_))) {
            return Task::none();
        }
        if let Some(Prompt::Badges(editor)) = &self.prompt {
            if !editor.can_apply() {
                return Task::none();
            }
            let (source, library, selected) = editor.choice();
            return self.work("Applying logfile badges…", move |cancelled| {
                let root = match profile::root() {
                    Ok(root) => root,
                    Err(error) => {
                        return Message::BadgesApplied {
                            report: None,
                            notice: error.to_string(),
                            keep_draft: true,
                        };
                    }
                };
                let (mut notice, keep_draft) =
                    match source.apply(&root, &library, &selected, cancelled) {
                        Ok(outcome) => (outcome.notice(), false),
                        Err(error) => (format!("Could not apply logfile badges: {error}"), true),
                    };
                let report = match catalog::scan(&root, cancelled) {
                    Ok(report) => Some(report),
                    Err(_) if cancelled() => {
                        notice.push_str(" Refresh to show the current logfile badges.");
                        None
                    }
                    Err(error) => {
                        notice.push_str(&format!(" Could not refresh the logfile list: {error}"));
                        None
                    }
                };
                Message::BadgesApplied {
                    report,
                    notice,
                    keep_draft,
                }
            });
        }
        match self.prompt.take() {
            Some(Prompt::AddFolder(path)) => self.work("Adding folder…", move |cancelled| {
                let change = || {
                    catalog::check_cancel(&cancelled)?;
                    catalog::add_folder(&profile::root()?, &PathBuf::from(path))?;
                    Ok("Added logfile folder.")
                };
                Message::Changed(result(change()))
            }),
            Some(Prompt::Delete(batch)) => self.work("Deleting logfiles…", move |cancelled| {
                Message::DeleteFinished(batch.run(cancelled))
            }),
            Some(Prompt::Export(_) | Prompt::Badges(_)) | None => Task::none(),
        }
    }

    fn finish_export_destination(&mut self, request: u64, path: Option<PathBuf>) -> Task<Message> {
        let Some(Prompt::Export(draft)) = &mut self.prompt else {
            return Task::none();
        };
        if draft.destination_request != Some(request) {
            return Task::none();
        }
        draft.destination_request = None;
        let Some(path) = path else {
            return crate::settings_search::focus_if_present(self.navigation.export_format.clone());
        };
        #[cfg(target_os = "macos")]
        let path = macos_export_path(path);
        let Some(range) = draft.active_range() else {
            return Task::none();
        };
        let Some(Prompt::Export(draft)) = self.prompt.take() else {
            return Task::none();
        };
        self.work("Exporting logfile…", move |cancelled| {
            Message::Changed(result(
                document::export_filtered(
                    &draft.entry,
                    &path,
                    draft.format,
                    draft.packing,
                    document::ExportFilter {
                        range,
                        rows: draft.selected_rows.as_ref(),
                    },
                    cancelled,
                )
                .map(|()| "Exported logfile."),
            ))
        })
    }

    pub(crate) fn copy_link(&self, link: &style::Link) -> Option<String> {
        let Mode::Viewer(viewer) = &self.mode else {
            return None;
        };
        if self.pending.is_some()
            || self.prompt.is_some()
            || viewer.page_revision != link.revision
            || !viewer.styling.borrow().permits_link(link)
        {
            return None;
        }
        viewer
            .page
            .as_ref()?
            .lines
            .get(link.line)?
            .get(link.range.clone())
            .map(str::to_owned)
    }

    pub(crate) fn view<'a>(
        &'a self,
        foreground: Rgb,
        styling: style::Context<'a>,
    ) -> Element<'a, Message> {
        crate::workspace::dialog_design::on_key_press(
            self.view_content(foreground, styling),
            |key, modifiers| {
                crate::settings_search::find_shortcut(key, modifiers)
                    .then_some(Message::FocusSearch)
            },
        )
    }

    fn view_content<'a>(
        &'a self,
        foreground: Rgb,
        styling: style::Context<'a>,
    ) -> Element<'a, Message> {
        if let Some(token) = self.badge_close {
            let prompt = column![
                text("Discard unsaved logfile badge changes?").size(18),
                row![
                    self.navigation
                        .action("Keep Editing", Message::BadgeClose(token, false), true),
                    self.navigation.action(
                        "Discard and Close",
                        Message::BadgeClose(token, true),
                        true
                    ),
                ]
                .spacing(8),
            ]
            .spacing(12);
            return container(
                self.navigation.prompt(
                    container(prompt)
                        .padding(16)
                        .style(container::bordered_box)
                        .into(),
                ),
            )
            .center(Length::Fill)
            .into();
        }
        let idle = self.pending.is_none();
        if idle && let Some(Prompt::Badges(editor)) = &self.prompt {
            return container(editor.view(foreground))
                .padding(12)
                .center(Length::Fill)
                .into();
        }
        if idle && let Some(prompt @ Prompt::Export(_)) = &self.prompt {
            return container(
                self.navigation.prompt(
                    container(scrollable(prompt_view(
                        prompt,
                        foreground,
                        &self.navigation,
                    )))
                    .max_width(640)
                    .into(),
                ),
            )
            .padding(12)
            .center(Length::Fill)
            .into();
        }
        let usable = idle && self.prompt.is_none();
        let body = match &self.mode {
            Mode::Manager(manager) => manager_view(manager, usable, foreground, &self.navigation),
            Mode::Viewer(viewer) => viewer_view(viewer, usable, styling, &self.navigation),
        };
        let mut footer = row![
            text(&self.notice).width(Length::Fill),
            self.navigation.action("Close", Message::Close, true)
        ]
        .align_y(iced::Alignment::Center)
        .spacing(10);
        if !idle {
            footer = footer.push(self.navigation.action("Cancel", Message::CancelWork, true));
        }
        let body = column![body, footer].spacing(8).padding(12);
        let content = if self.is_manager() {
            column![
                container(text("Log files written by korTTY's terminal logging").size(14))
                    .width(Length::Fill)
                    .padding([10, 12])
                    .style(dialog_design::header),
                body,
            ]
            .height(Length::Fill)
        } else {
            body
        };
        let view = container(if idle && let Some(prompt) = &self.prompt {
            content.push(
                self.navigation
                    .prompt(prompt_view(prompt, foreground, &self.navigation)),
            )
        } else {
            content
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into();
        self.navigation.root(view)
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        if let Some(flag) = &self.pending {
            flag.store(true, Ordering::Relaxed);
        }
    }
}

fn result<T>(result: io::Result<T>) -> Result<T, String> {
    result.map_err(|error| {
        if error.kind() == io::ErrorKind::Interrupted {
            "Cancelled.".into()
        } else {
            error.to_string()
        }
    })
}

fn export_prompt(entry: Entry, preset: range::Range) -> Prompt {
    Prompt::Export(Box::new(export_draft(entry, preset)))
}

fn export_draft(entry: Entry, preset: range::Range) -> ExportDraft {
    let format = ExportFormat::Unchanged;
    let packing = Compression::None;
    let range =
        range::Fields::for_export(preset, entry.started_at(), jiff::Zoned::now().datetime());
    let mut draft = ExportDraft {
        entry,
        selected_rows: None,
        path: String::new(),
        format,
        packing,
        range,
        use_range: !preset.is_open(),
        destination_request: None,
    };
    draft.path = draft.suggested_path();
    draft
}

#[cfg(target_os = "macos")]
fn macos_export_path(path: PathBuf) -> PathBuf {
    // The native panel can return system aliases for directories under /private.
    // Keep the staging writer's symlink checks for the rest of the destination.
    for (alias, directory) in [
        ("/tmp", "/private/tmp"),
        ("/var", "/private/var"),
        ("/etc", "/private/etc"),
    ] {
        if let Ok(relative) = path.strip_prefix(alias)
            && std::fs::read_link(alias).is_ok_and(|link| {
                link == Path::new(directory) || Path::new("/").join(link) == Path::new(directory)
            })
        {
            return Path::new(directory).join(relative);
        }
    }
    path
}

fn date_bound<'a>(
    fields: &'a range::Fields,
    evaluation: &range::Evaluation,
    from: bool,
    enabled: bool,
    edit: fn(range::Field, String) -> Message,
) -> iced::widget::Row<'a, Message> {
    let (title, date, time) = if from {
        ("From", range::Field::FromDate, range::Field::FromTime)
    } else {
        ("To", range::Field::ToDate, range::Field::ToTime)
    };
    let field = |kind, prompt: &'static str, width| {
        let invalid = enabled && evaluation.invalid(kind);
        text_input(prompt, fields.text(kind))
            .on_input_maybe(enabled.then_some(move |value| edit(kind, value)))
            .size(13)
            .padding([5, 6])
            .width(width)
            .style(move |theme, status| {
                let mut style = dialog_design::form_input(theme, status);
                if invalid {
                    style.border.color = Color::from_rgb8(239, 68, 68);
                }
                style
            })
    };
    row![
        text(title).size(13),
        field(date, "YYYY-MM-DD", 108.0),
        field(time, "HH:MM", 62.0),
    ]
    .spacing(5)
    .align_y(iced::Alignment::Center)
}

fn manager_view<'a>(
    manager: &'a Manager,
    usable: bool,
    foreground: Rgb,
    navigation: &navigation::Navigation,
) -> Element<'a, Message> {
    let action = |label: &'static str, message, enabled| navigation.action(label, message, enabled);
    let selected = manager.selected();
    let first = manager.first_selected();
    let selected_count = manager.selected.len();
    let closed = selected.is_some_and(|entry| !entry.live);
    let hold = selected.and_then(Entry::hold);
    let commands = row![
        action("Refresh", Message::Refresh, usable),
        action("View", Message::View, usable && selected.is_some()),
        action("Export…", Message::Export, usable && closed),
        action(
            "Badges…",
            Message::EditBadges,
            usable && selected_count != 0
        ),
        action(
            if hold == Some(true) {
                "Remove Hold"
            } else {
                "Hold"
            },
            Message::ToggleHold,
            usable && closed && hold.is_some()
        ),
        action(
            "Delete…",
            Message::Delete,
            usable && selected_count != 0 && manager.selected_entries().any(deletion::eligible)
        ),
        action(
            "Open Folder",
            Message::OpenFolder,
            usable && first.and_then(Entry::folder).is_some(),
        ),
        action("Add Folder…", Message::AddFolder, usable),
        action(
            "Forget Folder",
            Message::ForgetFolder,
            usable && first.and_then(Entry::forgettable_folder).is_some(),
        ),
    ]
    .spacing(7)
    .wrap();

    let dates = manager.range.evaluate();
    let file_type = pick_list(
        [
            FileType::Any,
            FileType::Format(Format::Text),
            FileType::Format(Format::Xml),
            FileType::Format(Format::Json),
        ],
        Some(manager.file_type),
        Message::FileType,
    )
    .text_size(13)
    .padding([5, 8])
    .style(dialog_design::form_select);
    let file_type = if usable {
        file_type.keyboard_navigation(navigation.selectors[0].clone())
    } else {
        file_type.option_enabled(|_| false)
    };
    let packing = pick_list(
        [
            Packing::Any,
            Packing::Compression(Compression::None),
            Packing::Compression(Compression::Gzip),
            Packing::Compression(Compression::Bzip2),
            Packing::Compression(Compression::Zstd),
        ],
        Some(manager.packing),
        Message::Packing,
    )
    .text_size(13)
    .padding([5, 8])
    .style(dialog_design::form_select);
    let packing = if usable {
        packing.keyboard_navigation(navigation.selectors[1].clone())
    } else {
        packing.option_enabled(|_| false)
    };
    let date = pick_list(
        [
            DateRange::Any,
            DateRange::Today,
            DateRange::Week,
            DateRange::Month,
        ],
        manager.date,
        Message::Date,
    )
    .placeholder("Quick range")
    .text_size(13)
    .padding([5, 8])
    .style(dialog_design::form_select);
    let date = if usable {
        date.keyboard_navigation(navigation.selectors[2].clone())
    } else {
        date.option_enabled(|_| false)
    };
    let filters = row![
        row![
            text("Search").size(13),
            text_input("File, connection, badge, or folder", &manager.filter)
                .id(navigation.filter.clone())
                .on_input_maybe(usable.then_some(Message::Filter))
                .size(13)
                .padding([5, 6])
                .style(dialog_design::form_input)
                .width(210)
        ]
        .spacing(5)
        .align_y(iced::Alignment::Center),
        date_bound(&manager.range, &dates, true, usable, Message::DateField),
        date_bound(&manager.range, &dates, false, usable, Message::DateField),
        file_type,
        packing,
        date,
        action("Clear Filters", Message::ClearFilters, usable),
    ]
    .align_y(iced::Alignment::Center)
    .spacing(8)
    .wrap();

    let header = row![
        space::horizontal().width(22),
        catalog_header(manager, usable, navigation)
    ]
    .spacing(6)
    .align_y(iced::Alignment::Center);
    let mut rows = column![
        container(header)
            .style(dialog_design::header)
            .padding([4, 6])
    ]
    .spacing(2)
    .padding(iced::Padding {
        // The horizontal scrollbar overlays the last row unless the content can scroll past it.
        bottom: 12.0,
        ..iced::Padding::default()
    });
    let total = manager.filtered().count();
    for entry in manager.page_entries() {
        let selected = manager.selected.contains(&entry.path);
        let item = button(table_row(
            [
                entry.filename().into(),
                entry.connection().into(),
                String::new(),
                entry.started(),
                size_label(entry.size()),
                entry.format().label().into(),
                entry.compression().label().into(),
                entry.deletable(),
                entry
                    .path
                    .parent()
                    .map_or_else(String::new, |path| path.display().to_string()),
            ],
            Some(badge_cell(entry, foreground)),
        ))
        .on_press_maybe(usable.then(|| Message::Select(entry.path.clone())))
        .padding([4, 6])
        .style(move |theme, status| dialog_design::table_button(theme, status, selected));
        let path = entry.path.clone();
        let check = checkbox(selected)
            .size(14)
            .style(dialog_design::form_checkbox)
            .on_toggle_maybe(
                usable.then_some(move |selected| Message::ToggleSelection(path.clone(), selected)),
            );
        let row = container(
            row![container(check).width(22), item]
                .spacing(6)
                .align_y(iced::Alignment::Center),
        );
        rows = rows.push(if manager.lead.as_ref() == Some(&entry.path) {
            row.id(navigation.lead.clone())
                .style(container::bordered_box)
        } else {
            row
        });
    }
    if total == 0 {
        rows = rows.push(
            container(
                text(if manager.entries.is_empty() {
                    "No terminal log files found. Turn on logging for a connection to create them."
                } else {
                    "No matching terminal logfiles."
                })
                .size(13),
            )
            .padding([10, 6]),
        );
    }
    let table = scrollable(rows)
        .id(navigation.table.clone())
        .direction(scrollable::Direction::Both {
            vertical: scrollable::Scrollbar::default(),
            horizontal: scrollable::Scrollbar::default(),
        })
        .height(Length::Fill)
        .width(Length::Fill);
    let first = manager.page * CATALOG_PAGE;
    let label = if total == 0 {
        "0 logs".into()
    } else {
        format!(
            "{}–{} of {total}",
            first + 1,
            (first + CATALOG_PAGE).min(total)
        )
    };
    let paging = row![
        text(label).width(Length::Fill),
        text(format!("{selected_count} selected")).size(13),
        action(
            "Clear Selection",
            Message::ClearSelection,
            usable && selected_count != 0
        ),
        action(
            "Previous",
            Message::CatalogPage(false),
            usable && manager.page > 0
        ),
        action(
            "Next",
            Message::CatalogPage(true),
            usable && first + CATALOG_PAGE < total
        ),
    ]
    .align_y(iced::Alignment::Center)
    .spacing(8);
    let mut body = column![commands, filters].spacing(8).height(Length::Fill);
    if let Some(problem) = dates.problem() {
        body = body.push(text(problem).size(13));
    }
    body.push(
        container(navigation.table(table.into(), manager, usable)).style(container::bordered_box),
    )
    .push(paging)
    .into()
}

const CATALOG_COLUMN_WIDTHS: [f32; 9] =
    [224.0, 142.0, 140.0, 136.0, 82.0, 70.0, 100.0, 132.0, 220.0];

fn catalog_header<'a>(
    manager: &Manager,
    usable: bool,
    navigation: &navigation::Navigation,
) -> iced::widget::Row<'a, Message> {
    use CatalogSortColumn::*;

    let columns = [
        ("File name", Some(File)),
        ("Connection name", Some(Connection)),
        ("Badges", None),
        ("Started", Some(Started)),
        ("Size", Some(Size)),
        ("Type", Some(Format)),
        ("Compression", Some(Compression)),
        ("Deletable from", Some(Deletable)),
        ("Folder", Some(Folder)),
    ];
    columns.into_iter().zip(CATALOG_COLUMN_WIDTHS).fold(
        row![].spacing(8).align_y(iced::Alignment::Center),
        |row, ((label, column), width)| {
            let title = text(label)
                .wrapping(text::Wrapping::None)
                .size(13)
                .font(dialog_design::ui_font(iced::font::Weight::Bold));
            let cell = if let Some(column) = column {
                let message = usable.then_some(Message::SortCatalog(column));
                let content = row![
                    title,
                    space::horizontal(),
                    manager
                        .sort
                        .indicator(column, None)
                        .map(|arrow| text(arrow).size(12)),
                ]
                .spacing(3)
                .align_y(iced::Alignment::Center);
                dialog_design::keyboard_table::action_with_id(
                    button(content)
                        .width(Length::Fill)
                        .padding(0)
                        .style(button::text)
                        .on_press_maybe(message.clone())
                        .into(),
                    message,
                    true,
                    Some(navigation.action_id(label)),
                )
            } else {
                title.into()
            };
            row.push(container(cell).width(width).clip(true))
        },
    )
}

fn table_row(
    fields: [String; 9],
    mut badges: Option<Element<'static, Message>>,
) -> iced::widget::Row<'static, Message> {
    fields
        .into_iter()
        .zip(CATALOG_COLUMN_WIDTHS)
        .enumerate()
        .fold(
            row![].spacing(8).align_y(iced::Alignment::Center),
            |row, (index, (field, width))| {
                let label = || text(field).wrapping(text::Wrapping::None).size(13).into();
                let field = if index == 2 {
                    badges.take().unwrap_or_else(label)
                } else {
                    label()
                };
                row.push(container(field).width(width).clip(true))
            },
        )
}

fn badge_cell(entry: &Entry, foreground: Rgb) -> Element<'static, Message> {
    let Some(badges) = entry.badge_labels() else {
        return text("Badges unreadable").size(13).into();
    };
    if badges.is_empty() {
        return space::horizontal().into();
    }
    let mut chips = row![].spacing(4).align_y(iced::Alignment::Center);
    for badge in badges.iter().take(2) {
        chips = chips.push(badge_editor::chip(badge, foreground));
    }
    if badges.len() > 2 {
        chips = chips.push(text(format!("+{}", badges.len() - 2)).size(13));
    }
    tooltip(
        chips,
        text(entry.badges().chars().take(320).collect::<String>()).size(13),
        tooltip::Position::Top,
    )
    .into()
}

fn size_label(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} MiB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.1} KiB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

fn scroll_page(viewer: &Viewer, bottom: bool) -> Task<Message> {
    iced::widget::operation::snap_to(
        viewer.scroll.clone(),
        scrollable::RelativeOffset {
            x: None,
            y: Some(if bottom { 1.0 } else { 0.0 }),
        },
    )
}

fn viewer_view<'a>(
    viewer: &'a Viewer,
    usable: bool,
    styling: style::Context<'a>,
    navigation: &navigation::Navigation,
) -> Element<'a, Message> {
    let action = |label: &'static str, message, enabled| navigation.action(label, message, enabled);
    let current = viewer.page.as_ref().map_or(0, |page| page.first);
    let total = viewer
        .document
        .as_ref()
        .map_or(0, |document| document.lines());
    let find = row![
        text_input("Find text", &viewer.query)
            .id(navigation.viewer_find.clone())
            .size(13)
            .style(dialog_design::form_input)
            .on_input_maybe(usable.then_some(Message::FindText))
            .on_submit_maybe((usable && total > 0).then_some(Message::Find(false)))
            .width(Length::Fill),
        action(
            "Previous Match",
            Message::Find(true),
            usable && total > 0 && !viewer.query.trim().is_empty()
        ),
        action(
            "Next Match",
            Message::Find(false),
            usable && total > 0 && !viewer.query.trim().is_empty()
        ),
        text_input("Line number", &viewer.go_line)
            .id(navigation.viewer_line.clone())
            .size(13)
            .style(dialog_design::form_input)
            .on_input_maybe(usable.then_some(Message::GoLine))
            .on_submit_maybe((usable && total > 0).then_some(Message::Jump))
            .width(100),
        action("Go", Message::Jump, usable && total > 0),
    ]
    .spacing(7)
    .align_y(iced::Alignment::Center);
    let mut lines = column![].spacing(2).padding(6);
    if let Some(page) = &viewer.page {
        let mut cache = viewer.styling.borrow_mut();
        cache.prepare(page, viewer.page_revision, &styling, viewer.query.trim());
        for (row, line) in page.lines.iter().enumerate() {
            let index = page.first + row;
            let decorated = cache.line(
                line,
                row,
                viewer.page_revision,
                styling.palette,
                viewer.hit == Some(index),
            );
            let rendered = rich_text(decorated)
                .font(Font::MONOSPACE)
                .wrapping(text::Wrapping::None)
                .size(13);
            let rendered = if usable && styling.preferences.links {
                rendered.on_link_click(Message::CopyLink)
            } else {
                rendered
            };
            let content = row![
                text(format!("{:>7}", index + 1))
                    .width(70)
                    .font(Font::MONOSPACE)
                    .size(13),
                rendered,
            ]
            .spacing(8);
            let selected = viewer.selected_rows.contains(&index);
            let hit = viewer.hit == Some(index);
            // The horizontal scroll region offers unbounded width. Keep each row
            // sized to its content so both drawing and pointer events stay finite.
            let content = container(content).style(move |theme: &iced::Theme| {
                if selected {
                    let color = theme.extended_palette().primary.weak;
                    container::Style::default()
                        .background(color.color)
                        .color(color.text)
                } else if hit {
                    container::bordered_box(theme)
                } else {
                    container::Style::default()
                }
            });
            let revision = viewer.page_revision;
            let mut line = mouse_area(content);
            if usable {
                line = line.on_press(Message::SelectViewerRow(revision, index));
            }
            let line: Element<'_, Message> = line.into();
            if usable && !viewer.entry.live {
                let context = viewer
                    .context
                    .filter(|(row, _)| *row == index)
                    .map(|(_, point)| {
                        let item = dialog_design::secondary_action("Export Selected Lines…")
                            .on_press(Message::ExportSelection);
                        let menu = container(item)
                            .padding(6)
                            .style(container::bordered_box)
                            .into();
                        (point, menu)
                    });
                lines = lines.push(
                    crate::workspace::native_popup::context_action_with_keyboard(
                        line,
                        move |point| Message::ViewerContext(revision, index, point),
                        context,
                        Message::DismissViewerContext,
                        |key, modifiers| match (key.as_ref(), modifiers.is_empty()) {
                            (
                                iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                                true,
                            ) => Some(Message::DismissViewerContext),
                            (
                                iced::keyboard::Key::Named(iced::keyboard::key::Named::Enter),
                                true,
                            ) => Some(Message::ExportSelection),
                            _ => None,
                        },
                    ),
                );
            } else {
                lines = lines.push(line);
            }
        }
    }
    let lines = scrollable(lines)
        .id(viewer.scroll.clone())
        .direction(scrollable::Direction::Both {
            vertical: scrollable::Scrollbar::default(),
            horizontal: scrollable::Scrollbar::default(),
        })
        .width(Length::Fill)
        .height(Length::Fill);
    let info = if total == 0 {
        "0 lines".into()
    } else {
        format!(
            "Lines {}–{} of {total}",
            current + 1,
            (current + PAGE_LINES).min(total)
        )
    };
    let buttons = row![
        text(info).size(13).width(Length::Fill),
        action(
            "Previous Page",
            Message::PageTurn(false),
            usable && current > 0
        ),
        action(
            "Next Page",
            Message::PageTurn(true),
            usable && current + PAGE_LINES < total
        ),
        action("Bottom", Message::Bottom, usable && total > 0),
        action("Refresh", Message::Refresh, usable),
        action(
            "Export Selected Lines…",
            Message::ExportSelection,
            usable && !viewer.entry.live && !viewer.selected_rows.is_empty()
        ),
        action(
            "Export…",
            Message::Export,
            usable && viewer.document.is_some() && !viewer.entry.live
        ),
    ]
    .spacing(7)
    .align_y(iced::Alignment::Center)
    .wrap();
    let choices: Vec<_> = styling
        .options
        .iter()
        .map(|(id, name)| style::Choice {
            id: id.clone(),
            name: name.clone(),
        })
        .collect();
    let selected = choices
        .iter()
        .find(|choice| choice.id == styling.preferences.keyword_set)
        .or_else(|| {
            choices
                .iter()
                .find(|choice| choice.id == style::DEFAULT_SET)
        })
        .cloned();
    let keyword_set: Element<'_, Message> = if usable && styling.preferences.keywords {
        pick_list(choices, selected, Message::KeywordSet)
            .keyboard_navigation(navigation.viewer_style.clone())
            .text_size(13)
            .style(dialog_design::form_select)
            .into()
    } else {
        text(selected.map(|choice| choice.name).unwrap_or_default()).into()
    };
    let presentation = row![
        navigation.toggle(
            "Highlight links",
            checkbox(styling.preferences.links)
                .label("Highlight links")
                .size(14)
                .text_size(13)
                .style(dialog_design::form_checkbox)
                .on_toggle_maybe(usable.then_some(Message::HighlightLinks))
                .into(),
            usable.then_some(Message::HighlightLinks(!styling.preferences.links))
        ),
        navigation.toggle(
            "Highlight keywords",
            checkbox(styling.preferences.keywords)
                .label("Highlight keywords")
                .size(14)
                .text_size(13)
                .style(dialog_design::form_checkbox)
                .on_toggle_maybe(usable.then_some(Message::HighlightKeywords))
                .into(),
            usable.then_some(Message::HighlightKeywords(!styling.preferences.keywords))
        ),
        keyword_set,
    ]
    .spacing(12)
    .align_y(iced::Alignment::Center)
    .wrap();
    column![
        text(viewer.entry.path.display().to_string()).size(13),
        find,
        presentation,
        container(lines)
            .style(container::bordered_box)
            .width(Length::Fill)
            .height(Length::Fill),
        buttons,
    ]
    .spacing(10)
    .height(Length::Fill)
    .into()
}

fn prompt_view<'a>(
    prompt: &'a Prompt,
    foreground: Rgb,
    navigation: &navigation::Navigation,
) -> Element<'a, Message> {
    let mut fields = column![].spacing(8);
    let (label, can_confirm) = match prompt {
        Prompt::Badges(editor) => return editor.view(foreground),
        Prompt::AddFolder(path) => {
            let input = text_input("Absolute logfile folder", path).on_input(Message::PromptPath);
            fields = fields.push(
                input
                    .id(navigation.prompt_input.clone())
                    .on_submit_maybe((!path.trim().is_empty()).then_some(Message::Confirm)),
            );
            ("Add Folder", !path.trim().is_empty())
        }
        Prompt::Delete(batch) => {
            fields = fields
                .push(text(batch.title()))
                .push(text("This cannot be undone.").size(13));
            let uncompressed = batch.uncompressed();
            if uncompressed != 0 {
                fields = fields.push(
                    text(format!(
                        "{uncompressed} uncompressed logfiles may still be in use by another instance."
                    ))
                    .size(13),
                );
            }
            let skipped = batch.skipped();
            if !skipped.is_empty() {
                fields = fields.push(text(skipped).size(13));
            }
            ("Delete", true)
        }
        Prompt::Export(draft) => {
            let evaluation = draft.range.evaluate();
            fields = fields.push(
                text(if draft.selected_rows.is_some() {
                    "Export Selected Lines"
                } else {
                    "Export Logfile"
                })
                .size(20),
            );
            fields = fields.push(
                text_input("Suggested destination", &draft.path)
                    .id(navigation.prompt_input.clone())
                    .on_input(Message::PromptPath),
            );
            fields = fields.push(
                row![
                    pick_list(ExportFormat::ALL, Some(draft.format), Message::ExportFormat)
                        .keyboard_navigation(navigation.export_format.clone()),
                    pick_list(
                        [
                            Packing::Compression(Compression::None),
                            Packing::Compression(Compression::Gzip),
                            Packing::Compression(Compression::Bzip2),
                            Packing::Compression(Compression::Zstd),
                        ],
                        Some(Packing::Compression(draft.packing)),
                        Message::ExportPacking
                    )
                    .keyboard_navigation(navigation.export_packing.clone()),
                ]
                .spacing(8),
            );
            fields = fields
                .push(
                    navigation.toggle(
                        "Limit to a time range",
                        checkbox(draft.use_range)
                            .label("Limit to a time range")
                            .on_toggle(Message::ExportUseRange)
                            .into(),
                        Some(Message::ExportUseRange(!draft.use_range)),
                    ),
                )
                .push(
                    row![
                        date_bound(
                            &draft.range,
                            &evaluation,
                            true,
                            draft.use_range,
                            Message::ExportDateField
                        ),
                        date_bound(
                            &draft.range,
                            &evaluation,
                            false,
                            draft.use_range,
                            Message::ExportDateField
                        ),
                    ]
                    .spacing(12)
                    .wrap(),
                );
            if draft.use_range
                && let Some(problem) = evaluation.problem()
            {
                fields = fields.push(text(problem).size(13));
            }
            (
                "Export Logfile",
                draft.destination_request.is_none() && draft.active_range().is_some(),
            )
        }
    };
    let prompt_action =
        |label: &'static str, message, enabled| navigation.action(label, message, enabled);
    let choices = row![
        prompt_action("Cancel", Message::Dismiss, true),
        prompt_action(label, Message::Confirm, can_confirm),
    ]
    .spacing(8);
    container(fields.push(choices))
        .style(container::bordered_box)
        .padding(12)
        .width(Length::Fill)
        .into()
}

#[cfg(test)]
mod tests;
