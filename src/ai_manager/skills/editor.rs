//! Native split-view skill editor with explicit file operations and library drafts.

use std::collections::BTreeSet;
use std::fmt;
use std::path::PathBuf;

use iced::widget::{
    button, checkbox, column, container, pick_list, responsive, row, scrollable, text, text_editor,
    text_input,
};
use iced::{Alignment, Element, Font, Length, Task};

use crate::ai_manager::document_find;
use crate::ai_manager::file_chooser::{self as chooser, MAX_MARKDOWN_FILES as MAX_IMPORT_FILES};
use crate::ai_manager::profiles::picker::DismissOnEscape as _;
use crate::local_ai;
use crate::workspace::dialog_design;

use super::{MAX_SKILL_BYTES, Skill, Store, Target, markdown, shorten};
use crate::ai_manager::search::{Control, Reveal, Setting};

mod external;
mod statistics_view;

const MAX_PATH_BYTES: usize = 4096;

#[derive(Clone)]
pub(crate) enum Message {
    Library(LibraryView),
    Search(String),
    ShowHidden(bool),
    Sort(Sort),
    EnableLibrary(bool),
    AutoDetect(bool),
    LearnedRulesEnabled(bool),
    UsageStatistics(bool),
    UseImported(super::Preference),
    Select(u64),
    Add,
    Delete,
    Hide(bool),
    Reset,
    Confirm,
    Cancel,
    EditName(String),
    EditDescription(String),
    EditTags(String),
    EditContent(text_editor::Action),
    Find(document_find::Message),
    EditRules(text_editor::Action),
    EditTarget(Target),
    EnableSkill(bool),
    Commit,
    Revert,
    Import,
    Export,
    BrowseImport,
    BrowseExport,
    UseTypedPath,
    ExportSkill(u64, bool),
    ExportAll(bool),
    Chooser(chooser::Message),
    ImportPaths(text_editor::Action),
    Path(String),
    RunFile,
    Imported(Result<Vec<Skill>, String>),
    Exported(Result<String, String>),
    Shorten,
    Shortened(u64, Result<Box<shorten::Proposal>, String>),
    AcceptShortening,
    External(external::Message),
    Statistics(statistics_view::Message),
}

impl fmt::Debug for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AiSkillMessage([redacted])")
    }
}

impl Message {
    pub(in crate::ai_manager) fn completes_work(&self) -> bool {
        matches!(
            self,
            Self::Imported(_)
                | Self::Exported(_)
                | Self::Shortened(..)
                | Self::Chooser(chooser::Message::Listed(..))
                | Self::External(external::Message::Completed(..))
                | Self::Statistics(statistics_view::Message::Loaded(..))
        )
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum Sort {
    #[default]
    Name,
    Status,
}

impl fmt::Display for Sort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Name => "Name",
            Self::Status => "Status",
        })
    }
}

#[derive(Clone, Copy, PartialEq)]
enum FileAction {
    Import,
    Export,
}

#[derive(Clone, Copy)]
enum Confirmation {
    Delete(u64),
    Reset(u64),
    DisableAutoDetection,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum LibraryView {
    #[default]
    Local,
    External,
}

impl LibraryView {
    fn for_skill(skill: &Skill) -> Self {
        if skill.external.is_some() {
            Self::External
        } else {
            Self::Local
        }
    }
}

#[derive(Default)]
pub(in crate::ai_manager) struct Editor {
    search: String,
    show_hidden: bool,
    sort: Sort,
    library: LibraryView,
    initial_selection_done: bool,
    skill_creation_override: Option<bool>,
    form: Option<Form>,
    confirmation: Option<Confirmation>,
    file: Option<FileAction>,
    chooser: Option<chooser::Chooser>,
    import_paths: text_editor::Content,
    export_skills: BTreeSet<u64>,
    path: String,
    in_flight: bool,
    ticket: u64,
    shortening: Option<(u64, local_ai::Cancel)>,
    proposal: Option<shorten::Proposal>,
    external: Option<external::Panel>,
    statistics_root: Option<PathBuf>,
    statistics_policy: Option<bool>,
    imported_preferences: super::JavaPreferences,
    java_providers: super::java_providers::Hints,
    statistics: Option<statistics_view::Panel>,
    notice: Option<String>,
}

struct Form {
    id: u64,
    skill: Skill,
    tags: String,
    markdown: text_editor::Content,
    find: document_find::Find,
    rules: text_editor::Content,
    dirty: bool,
}

impl Form {
    fn new(id: u64, skill: &Skill) -> Self {
        Self {
            id,
            skill: skill.clone(),
            tags: skill.tags.join(", "),
            markdown: text_editor::Content::with_text(&skill.content),
            find: document_find::Find::default(),
            rules: text_editor::Content::with_text(&skill.rules.join("\n")),
            dirty: false,
        }
    }

    fn snapshot(&self) -> Skill {
        let mut skill = self.skill.clone();
        skill.tags = markdown::parse_tags(self.tags.trim());
        skill.content = self.markdown.text();
        skill.rules = self
            .rules
            .text()
            .lines()
            .map(str::trim)
            .filter(|rule| !rule.is_empty())
            .map(ToOwned::to_owned)
            .collect();
        skill
    }
}

impl Editor {
    pub(in crate::ai_manager) fn with_imported_preferences(
        mut self,
        preferences: super::JavaPreferences,
    ) -> Self {
        self.imported_preferences = preferences;
        self
    }

    pub(in crate::ai_manager) fn with_java_providers(
        mut self,
        hints: super::java_providers::Hints,
    ) -> Self {
        self.java_providers = hints;
        self
    }

    pub(in crate::ai_manager) fn with_statistics_root(mut self, root: PathBuf) -> Self {
        self.statistics_root = Some(root);
        self
    }

    pub(in crate::ai_manager) fn set_statistics_policy(&mut self, policy: Option<bool>) {
        self.statistics_policy = policy;
    }

    pub(in crate::ai_manager) fn set_skill_creation_override(
        &mut self,
        override_value: Option<bool>,
    ) {
        self.skill_creation_override = override_value;
    }

    pub(in crate::ai_manager) fn busy(&self) -> bool {
        self.in_flight
            || self.shortening.is_some()
            || self.external.as_ref().is_some_and(external::Panel::busy)
            || self
                .statistics
                .as_ref()
                .is_some_and(statistics_view::Panel::busy)
    }

    pub(in crate::ai_manager) fn pending_edit(&self) -> bool {
        self.form.as_ref().is_some_and(|form| form.dirty)
            || self
                .external
                .as_ref()
                .is_some_and(external::Panel::pending_edit)
    }

    pub(in crate::ai_manager) fn file_prompt_open(&self) -> bool {
        self.file.is_some() || self.external.is_some() || self.statistics.is_some()
    }

    pub(in crate::ai_manager) fn has_search_control(&self, control: Control) -> bool {
        use Control::*;

        self.external.is_none()
            && self.statistics.is_none()
            && self.chooser.is_none()
            && self.file != Some(FileAction::Export)
            && (!control.skill_form()
                || (self.form.is_some()
                    && self.file.is_none()
                    && self.shortening.is_none()
                    && self.proposal.is_none()
                    && self.confirmation.is_none()))
            && match control {
                DeleteSkill => self
                    .form
                    .as_ref()
                    .is_some_and(|form| form.skill.builtin.is_none()),
                RestoreBundledSkill | ToggleBundledSkill => self
                    .form
                    .as_ref()
                    .is_some_and(|form| form.skill.builtin.is_some()),
                SkillImported(preference) => {
                    self.imported_preferences.get(preference).is_some()
                        && self.can_adopt_preference(preference)
                }
                SkillProviders => !self.busy(),
                _ => true,
            }
    }

    pub(in crate::ai_manager) fn has_provider_search_setting(
        &self,
        setting: crate::ai_manager::search::SkillProviderSetting,
        store: &Store,
    ) -> bool {
        self.external
            .as_ref()
            .is_some_and(|panel| panel.has_provider_search_setting(setting, store))
    }

    pub(in crate::ai_manager) fn reveal_library_action(&mut self, control: Control) {
        use Control::*;
        self.library = match control {
            ImportExternal | ExternalUpdates | SkillProviders => LibraryView::External,
            AddSkill | ImportSkill => LibraryView::Local,
            control if control.skill_form() || control == DeleteSkill => self
                .form
                .as_ref()
                .map_or(self.library, |form| LibraryView::for_skill(&form.skill)),
            _ => self.library,
        };
    }

    fn visible_form(&self) -> Option<&Form> {
        self.form
            .as_ref()
            .filter(|form| LibraryView::for_skill(&form.skill) == self.library)
    }

    fn can_adopt_preference(&self, preference: super::Preference) -> bool {
        !self.busy()
            && match preference {
                super::Preference::LearnedRules => self.skill_creation_override.is_none(),
                super::Preference::Statistics => self.statistics_policy.is_none(),
                _ => true,
            }
    }

    pub(in crate::ai_manager) fn find_open(&self) -> bool {
        self.shortening.is_none()
            && self.proposal.is_none()
            && self.confirmation.is_none()
            && self.external.is_none()
            && self.statistics.is_none()
            && self.visible_form().is_some_and(|form| form.find.is_open())
    }

    pub(in crate::ai_manager) fn can_reload_after_rule(&self) -> bool {
        !self.busy()
            && !self.pending_edit()
            && !self.file_prompt_open()
            && self.proposal.is_none()
            && self.confirmation.is_none()
    }

    pub(in crate::ai_manager) fn reload_after_rule(&mut self, store: &Store) {
        debug_assert!(self.can_reload_after_rule());
        if let Some(id) = self.form.as_ref().map(|form| form.id) {
            let library = self.library;
            self.select(store, id);
            self.library = library;
        }
    }

    fn importing(&self) -> bool {
        self.file == Some(FileAction::Import)
    }

    pub(in crate::ai_manager) fn commit(&mut self, store: &mut Store) -> Result<(), String> {
        if let Some(form) = self.form.as_mut().filter(|form| form.dirty) {
            store.replace(form.id, form.snapshot())?;
            form.dirty = false;
        }
        if let Some(panel) = &mut self.external {
            panel.commit(store)?;
        }
        Ok(())
    }

    #[cfg(test)]
    pub(in crate::ai_manager) fn update(
        &mut self,
        store: &mut Store,
        message: Message,
        profile: Option<local_ai::Profile>,
    ) -> Task<Message> {
        self.update_with_vault(store, message, profile, None)
    }

    pub(in crate::ai_manager) fn update_with_vault(
        &mut self,
        store: &mut Store,
        message: Message,
        profile: Option<local_ai::Profile>,
        vault: Option<&crate::vault_window::VaultWindow>,
    ) -> Task<Message> {
        if self.statistics.is_some() {
            return match message {
                Message::Cancel | Message::Statistics(statistics_view::Message::Close) => {
                    self.statistics = None;
                    Task::none()
                }
                Message::Statistics(event) => self
                    .statistics
                    .as_mut()
                    .expect("statistics report is open")
                    .update(event, &mut self.ticket)
                    .map(Message::Statistics),
                _ => Task::none(),
            };
        }
        if self.external.is_some() {
            return match message {
                Message::External(message) => self.update_external(store, message, vault),
                Message::Cancel => {
                    self.external = None;
                    Task::none()
                }
                _ => Task::none(),
            };
        }
        if let Some((ticket, _)) = self.shortening.as_ref() {
            match message {
                Message::Shortened(completed, result) if *ticket == completed => {
                    self.shortening = None;
                    match result {
                        Ok(proposal) => {
                            self.proposal = Some(*proposal);
                            self.notice = None;
                        }
                        Err(error) => self.notice = Some(error),
                    }
                }
                Message::Cancel => {
                    self.shortening = None;
                    self.notice = Some("Shortening cancelled.".into());
                }
                _ => {}
            }
            return Task::none();
        }
        if self.proposal.is_some() {
            match message {
                Message::AcceptShortening => self.apply_shortening(store),
                Message::Cancel => self.proposal = None,
                _ => {}
            }
            return Task::none();
        }
        if self.in_flight {
            match message {
                Message::Imported(result) if self.file == Some(FileAction::Import) => {
                    self.in_flight = false;
                    self.finish_import(store, result);
                }
                Message::Exported(result) if self.file == Some(FileAction::Export) => {
                    self.in_flight = false;
                    self.finish_file(result);
                }
                _ => {}
            }
            return Task::none();
        }
        if self.confirmation.is_some() {
            match message {
                Message::Confirm => self.confirm(store),
                Message::Cancel => self.confirmation = None,
                _ => {}
            }
            return Task::none();
        }
        if self.file.is_some() {
            match message {
                Message::BrowseImport if self.importing() && self.chooser.is_none() => {
                    return self.open_chooser(chooser::Mode::Markdown);
                }
                Message::BrowseExport
                    if self.file == Some(FileAction::Export)
                        && self.chooser.is_none()
                        && self.export_skills.len() > 1 =>
                {
                    return self.open_chooser(chooser::Mode::ExportFolder);
                }
                Message::UseTypedPath => {
                    self.chooser = None;
                    self.notice = None;
                }
                Message::Chooser(message) => {
                    if let Some(chooser) = &mut self.chooser {
                        return chooser
                            .update(message, &mut self.ticket)
                            .map(Message::Chooser);
                    }
                }
                Message::ImportPaths(action) if self.importing() && self.chooser.is_none() => {
                    edit_document(&mut self.import_paths, action);
                }
                Message::Path(path)
                    if self.file == Some(FileAction::Export) && self.chooser.is_none() =>
                {
                    self.path = bounded(path, MAX_PATH_BYTES);
                }
                Message::ExportSkill(id, selected)
                    if self.file == Some(FileAction::Export)
                        && self.chooser.is_none()
                        && store.skills.contains_key(&id) =>
                {
                    let previous = self.export_skills.len();
                    if selected {
                        self.export_skills.insert(id);
                    } else {
                        self.export_skills.remove(&id);
                    }
                    self.export_selection_changed(previous);
                }
                Message::ExportAll(selected)
                    if self.file == Some(FileAction::Export) && self.chooser.is_none() =>
                {
                    let previous = self.export_skills.len();
                    self.export_skills.clear();
                    if selected {
                        self.export_skills.extend(store.skills.keys().copied());
                    }
                    self.export_selection_changed(previous);
                }
                Message::RunFile => return self.run_file(store),
                Message::Cancel => {
                    self.file = None;
                    self.chooser = None;
                    self.export_skills.clear();
                    self.notice = None;
                }
                _ => {}
            }
            return Task::none();
        }
        match message {
            Message::Library(library) if self.file.is_none() && self.confirmation.is_none() => {
                self.library = library;
            }
            Message::Search(value) => self.search = bounded(value, 256),
            Message::Find(message) => {
                if let Some(form) = &mut self.form {
                    return form.find.update(&mut form.markdown, message);
                }
            }
            Message::ShowHidden(value) => self.show_hidden = value,
            Message::Sort(sort) => self.sort = sort,
            Message::UseImported(preference) => {
                if let Some(value) = self.imported_preferences.get(preference) {
                    let message = match preference {
                        super::Preference::Enabled => Message::EnableLibrary(value),
                        super::Preference::AutoDetect => Message::AutoDetect(value),
                        super::Preference::LearnedRules => Message::LearnedRulesEnabled(value),
                        super::Preference::Statistics => Message::UsageStatistics(value),
                    };
                    return self.update_with_vault(store, message, profile, vault);
                }
            }
            Message::EnableLibrary(value) => store.enabled = value,
            Message::AutoDetect(true) => store.auto_detect = true,
            Message::AutoDetect(false) if store.auto_detect => {
                self.confirmation = Some(Confirmation::DisableAutoDetection);
            }
            Message::LearnedRulesEnabled(value) if self.skill_creation_override.is_none() => {
                store.learned_rules_enabled = value;
            }
            Message::UsageStatistics(value) if self.statistics_policy.is_none() => {
                store.usage_statistics = value;
            }
            Message::Select(id) if self.commit_or_notice(store) => self.select(store, id),
            Message::Add if self.commit_or_notice(store) => self.add(store),
            Message::Delete => {
                if let Some(form) = self
                    .form
                    .as_ref()
                    .filter(|form| form.skill.builtin.is_none())
                {
                    self.confirmation = Some(Confirmation::Delete(form.id));
                }
            }
            Message::Reset => {
                if let Some(form) = self
                    .form
                    .as_ref()
                    .filter(|form| form.skill.baseline().is_some())
                {
                    self.confirmation = Some(Confirmation::Reset(form.id));
                }
            }
            Message::Hide(hidden) if self.commit_or_notice(store) => {
                if let Some(form) = &mut self.form
                    && let Some(skill) = store
                        .skills
                        .get_mut(&form.id)
                        .filter(|skill| skill.builtin.is_some())
                {
                    skill.hidden = hidden;
                    form.skill.hidden = hidden;
                }
            }
            Message::Commit => {
                if self.commit_or_notice(store) {
                    self.notice = Some("Skill updated in the library draft.".into());
                }
            }
            Message::Revert => {
                if let Some(form) = &self.form {
                    self.select(store, form.id);
                }
            }
            Message::Shorten if self.commit_or_notice(store) => {
                return self.start_shortening(store, profile);
            }
            Message::External(message) => return self.update_external(store, message, vault),
            Message::Statistics(statistics_view::Message::Open)
                if !self.pending_edit() && self.statistics_root.is_some() =>
            {
                let (panel, task) = statistics_view::Panel::open(
                    self.statistics_root
                        .clone()
                        .expect("statistics root is configured"),
                    &mut self.ticket,
                );
                self.statistics = Some(panel);
                return task.map(Message::Statistics);
            }
            Message::Import | Message::Export if self.commit_or_notice(store) => {
                self.file = if matches!(message, Message::Import) {
                    Some(FileAction::Import)
                } else if !store.skills.is_empty() {
                    Some(FileAction::Export)
                } else {
                    None
                };
                self.import_paths = text_editor::Content::new();
                self.path.clear();
                self.notice = None;
                if self.importing() {
                    return self.open_chooser(chooser::Mode::Markdown);
                }
                self.export_skills.clear();
                if let Some(form) = &self.form {
                    self.export_skills.insert(form.id);
                } else {
                    self.export_skills.extend(store.skills.keys().copied());
                }
            }
            _ => self.edit(message),
        }
        Task::none()
    }

    pub(in crate::ai_manager) fn select_initial(&mut self, store: &Store) {
        if std::mem::replace(&mut self.initial_selection_done, true) || self.form.is_some() {
            return;
        }
        let first = store
            .skills
            .iter()
            .filter(|(_, skill)| !skill.hidden && LibraryView::for_skill(skill) == self.library)
            .min_by_key(|(_, skill)| skill.name.to_lowercase())
            .map(|(&id, _)| id);
        if let Some(id) = first {
            self.select(store, id);
        }
    }

    fn select(&mut self, store: &Store, id: u64) {
        self.form = store.skills.get(&id).map(|skill| Form::new(id, skill));
        if let Some(form) = &self.form {
            self.library = LibraryView::for_skill(&form.skill);
        }
        self.notice = None;
    }

    fn add(&mut self, store: &mut Store) {
        let name = (1..=MAX_NEW_NAME_ATTEMPTS)
            .map(|index| {
                if index == 1 {
                    "New AI Skill".to_owned()
                } else {
                    format!("New AI Skill {index}")
                }
            })
            .find(|name| {
                !store
                    .skills
                    .values()
                    .any(|skill| skill.name.eq_ignore_ascii_case(name))
            });
        let Some(name) = name else {
            self.notice = Some("Could not find a unique skill name.".into());
            return;
        };
        let skill = Skill {
            name,
            enabled: true,
            ..Skill::default()
        };
        match store.insert(skill) {
            Ok(id) => {
                self.search.clear();
                self.select(store, id);
            }
            Err(error) => self.notice = Some(error),
        }
    }

    fn confirm(&mut self, store: &mut Store) {
        match self.confirmation.take() {
            Some(Confirmation::Delete(id)) => {
                if store
                    .skills
                    .get(&id)
                    .is_some_and(|skill| skill.builtin.is_none())
                {
                    store.skills.remove(&id);
                    self.form = None;
                    self.notice = Some("Skill removed from the library draft.".into());
                }
            }
            Some(Confirmation::Reset(id)) => {
                if let Some(base) = store.skills.get(&id).and_then(Skill::baseline) {
                    match store.replace(id, base.clone()) {
                        Ok(()) => {
                            self.select(store, id);
                            self.notice = Some("Bundled skill restored.".into());
                        }
                        Err(error) => self.notice = Some(error),
                    }
                }
            }
            Some(Confirmation::DisableAutoDetection) if self.commit_or_notice(store) => {
                store.auto_detect = false;
                for skill in store
                    .skills
                    .values_mut()
                    .filter(|skill| skill.builtin.is_some())
                {
                    skill.enabled = false;
                }
                if let Some(form) = &self.form {
                    self.select(store, form.id);
                }
                self.notice = Some("Bundled skills were disabled.".into());
            }
            Some(Confirmation::DisableAutoDetection) | None => {}
        }
    }

    fn edit(&mut self, message: Message) {
        let Some(form) = &mut self.form else { return };
        match message {
            Message::EditName(value) => form.skill.name = bounded(value, 256),
            Message::EditDescription(value) => form.skill.description = bounded(value, 4096),
            Message::EditTags(value) => form.tags = bounded(value, 8192),
            Message::EditContent(action) => {
                form.dirty |= edit_document(&mut form.markdown, action);
                return;
            }
            Message::EditRules(action) => {
                form.dirty |= edit_document(&mut form.rules, action);
                return;
            }
            Message::EditTarget(target) => form.skill.target = target,
            Message::EnableSkill(enabled) => form.skill.enabled = enabled,
            _ => return,
        }
        form.dirty = true;
    }

    fn commit_or_notice(&mut self, store: &mut Store) -> bool {
        match self.commit(store) {
            Ok(()) => true,
            Err(error) => {
                self.notice = Some(error);
                false
            }
        }
    }

    fn export_selection_changed(&mut self, previous: usize) {
        if (previous == 1) != (self.export_skills.len() == 1) {
            self.path.clear();
        }
        self.notice = None;
    }

    fn open_chooser(&mut self, mode: chooser::Mode) -> Task<Message> {
        self.notice = None;
        let start = PathBuf::from(self.path.trim());
        let (chooser, task) =
            chooser::Chooser::open(mode, start.is_absolute().then_some(start), &mut self.ticket);
        self.chooser = Some(chooser);
        task.map(Message::Chooser)
    }

    fn run_file(&mut self, store: &Store) -> Task<Message> {
        self.notice = None;
        match self.file {
            Some(FileAction::Import) => {
                let paths = if let Some(chooser) = &self.chooser {
                    let paths = chooser.selection();
                    if paths.is_empty() {
                        Err("Choose at least one Markdown file.".into())
                    } else {
                        Ok(paths.to_vec())
                    }
                } else {
                    import_paths(&self.import_paths.text())
                };
                let paths = match paths {
                    Ok(paths) => paths,
                    Err(error) => {
                        self.notice = Some(error);
                        return Task::none();
                    }
                };
                self.in_flight = true;
                Task::future(async move {
                    Message::Imported(
                        paths
                            .iter()
                            .enumerate()
                            .map(|(index, path)| {
                                markdown::read(path).map_err(|error| {
                                    format!("Could not import Markdown file {}. {error}", index + 1)
                                })
                            })
                            .collect(),
                    )
                })
            }
            Some(FileAction::Export) => {
                let skills: Vec<_> = self
                    .export_skills
                    .iter()
                    .filter_map(|id| store.skills.get(id).cloned())
                    .collect();
                if skills.is_empty() || skills.len() != self.export_skills.len() {
                    self.notice = Some("Choose skills to export.".into());
                    return Task::none();
                }
                let mut path = match &self.chooser {
                    Some(chooser) => {
                        let Some(path) = chooser.chosen_folder() else {
                            return Task::none();
                        };
                        path.to_path_buf()
                    }
                    None => PathBuf::from(self.path.trim()),
                };
                if !path.is_absolute() {
                    self.notice = Some(if skills.len() == 1 {
                        "Enter an absolute Markdown file path.".into()
                    } else {
                        "Enter an existing absolute folder path.".into()
                    });
                    return Task::none();
                }
                if skills.len() == 1 && path.extension().is_none() {
                    path.set_extension("md");
                }
                self.in_flight = true;
                Task::future(async move {
                    let result = if let [skill] = skills.as_slice() {
                        markdown::write(&path, skill).map(|()| "Skill exported.".into())
                    } else {
                        markdown::write_batch(&path, &skills)
                    };
                    Message::Exported(result)
                })
            }
            None => Task::none(),
        }
    }

    fn finish_import(&mut self, store: &mut Store, result: Result<Vec<Skill>, String>) {
        let inserted = result.and_then(|skills| {
            let count = skills.len();
            let mut candidate = store.clone();
            let mut last = None;
            for skill in skills {
                last = Some(candidate.insert(skill)?);
            }
            let id = last.ok_or("Choose at least one Markdown file.")?;
            *store = candidate;
            Ok((id, count))
        });
        match inserted {
            Ok((id, count)) => {
                self.search.clear();
                self.select(store, id);
                let notice = if count == 1 {
                    "Skill imported into the library draft.".into()
                } else {
                    format!("{count} skills imported into the library draft.")
                };
                self.finish_file(Ok(notice));
            }
            Err(error) => self.finish_file(Err(error)),
        }
    }

    fn finish_file(&mut self, result: Result<String, String>) {
        self.notice = Some(match result {
            Ok(success) => {
                self.file = None;
                self.chooser = None;
                self.export_skills.clear();
                success
            }
            Err(error) => error,
        });
    }

    fn start_shortening(
        &mut self,
        store: &Store,
        profile: Option<local_ai::Profile>,
    ) -> Task<Message> {
        let Some(profile) = profile else {
            self.notice = Some("Enable a local text profile to shorten a skill.".into());
            return Task::none();
        };
        let Some(skill) = self
            .form
            .as_ref()
            .and_then(|form| store.skills.get(&form.id))
        else {
            return Task::none();
        };
        let pending = match shorten::request(profile, skill.clone()) {
            Ok(pending) => pending,
            Err(error) => {
                self.notice = Some(error);
                return Task::none();
            }
        };
        self.ticket = self.ticket.wrapping_add(1);
        let ticket = self.ticket;
        let local_ai::Pending { reply, cancel } = pending;
        self.shortening = Some((ticket, cancel));
        self.notice = None;
        Task::future(async move {
            let result = reply
                .recv()
                .await
                .unwrap_or_else(|_| Err("The AI worker stopped.".into()));
            Message::Shortened(ticket, result.map(Box::new))
        })
    }

    fn apply_shortening(&mut self, store: &mut Store) {
        let (Some(proposal), Some(form)) = (self.proposal.take(), &self.form) else {
            return;
        };
        let id = form.id;
        if store.skills.get(&id) != Some(&proposal.original) {
            self.notice = Some("The skill has changed. Request a fresh proposal.".into());
            return;
        }
        match store.replace(id, proposal.suggested) {
            Ok(()) => {
                self.select(store, id);
                self.notice = Some("Shortening applied to the library draft.".into());
            }
            Err(error) => self.notice = Some(error),
        }
    }

    pub(in crate::ai_manager) fn view<'a>(
        &'a self,
        store: &'a Store,
        shorten_available: bool,
        reveal: &'a Reveal,
        vault_credentials: &[crate::connection_window::CredentialChoice],
    ) -> Element<'a, Message> {
        if let Some(panel) = &self.statistics {
            return panel
                .view(store, self.statistics_policy)
                .map(Message::Statistics);
        }
        if let Some(panel) = &self.external {
            return panel
                .view(store, reveal, vault_credentials, &self.java_providers)
                .map(Message::External);
        }
        if let Some(chooser) = &self.chooser {
            let (count, label, can_run, typed_path) = if self.importing() {
                let count = chooser.selection().len();
                (count, "Import selected", count > 0, "Enter paths…")
            } else {
                (
                    self.export_skills.len(),
                    "Export to this folder",
                    chooser.chosen_folder().is_some(),
                    "Enter folder path…",
                )
            };
            return column![
                chooser.view(self.in_flight).map(Message::Chooser),
                self.notice.as_deref().map(|notice| text(notice).size(13)),
                row![
                    text(format!("{count} selected")).size(13),
                    button(label)
                        .on_press_maybe((!self.in_flight && can_run).then_some(Message::RunFile),),
                    button(typed_path)
                        .on_press_maybe((!self.in_flight).then_some(Message::UseTypedPath),),
                    button("Cancel").on_press_maybe((!self.in_flight).then_some(Message::Cancel)),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .wrap(),
            ]
            .spacing(8)
            .height(Length::Fill)
            .into();
        }
        if self.file == Some(FileAction::Export) {
            return self.export_view(store);
        }
        responsive(move |size| self.editor_view(store, shorten_available, reveal, size.height))
            .into()
    }

    fn editor_view<'a>(
        &'a self,
        store: &'a Store,
        shorten_available: bool,
        reveal: &'a Reveal,
        height: f32,
    ) -> Element<'a, Message> {
        let action = |control, button| reveal.action(Setting::Control(control), button);
        let option = |control, checkbox| reveal.action(Setting::Control(control), checkbox);
        let preferences = [
            option(
                Control::SkillsEnabled,
                checkbox(store.enabled)
                    .label("Enable AI skills")
                    .size(18)
                    .text_size(13)
                    .style(dialog_design::form_checkbox)
                    .on_toggle(Message::EnableLibrary),
            ),
            option(
                Control::SkillAutoSelect,
                checkbox(store.auto_detect)
                    .label("Automatically select relevant skills")
                    .size(18)
                    .text_size(13)
                    .style(dialog_design::form_checkbox)
                    .on_toggle(Message::AutoDetect),
            ),
            option(
                Control::LearnInSkills,
                checkbox(
                    self.skill_creation_override
                        .unwrap_or(store.learned_rules_enabled),
                )
                .label("Allow saving learned rules in skills")
                .size(18)
                .text_size(13)
                .style(dialog_design::form_checkbox)
                .on_toggle_maybe(
                    self.skill_creation_override
                        .is_none()
                        .then_some(Message::LearnedRulesEnabled),
                ),
            ),
            option(
                Control::SkillUsage,
                checkbox(store.statistics_enabled(self.statistics_policy))
                    .label("Record local skill statistics")
                    .size(18)
                    .text_size(13)
                    .style(dialog_design::form_checkbox)
                    .on_toggle_maybe(
                        self.statistics_policy
                            .is_none()
                            .then_some(Message::UsageStatistics),
                    ),
            ),
        ];
        // A short editor has enough horizontal room for the library settings,
        // but stacking them above the list can leave no height for any rows.
        let (top_preferences, library_preferences): (
            Option<Element<'_, Message>>,
            Option<Element<'_, Message>>,
        ) = if height < 350.0 {
            (Some(row(preferences).spacing(8).wrap().into()), None)
        } else {
            (None, Some(column(preferences).spacing(6).into()))
        };
        let mut imported = column![].spacing(4);
        if !self.imported_preferences.is_empty() {
            imported = imported.push(
                text("Imported Java skill preferences remain inactive until adopted and saved.")
                    .size(13),
            );
            for preference in super::Preference::ALL {
                if let Some(value) = self.imported_preferences.get(preference) {
                    imported = imported.push(
                        row![
                            text(format!(
                                "{}: {}",
                                preference.label(),
                                if value { "enabled" } else { "disabled" }
                            ))
                            .size(13),
                            action(
                                Control::SkillImported(preference),
                                button("Use imported value").on_press_maybe(
                                    self.can_adopt_preference(preference)
                                        .then_some(Message::UseImported(preference))
                                )
                            ),
                        ]
                        .spacing(8)
                        .wrap(),
                    );
                }
            }
        }
        let query = self.search.trim().to_lowercase();
        let external_count = store
            .skills
            .values()
            .filter(|skill| skill.external.is_some())
            .count();
        let local_count = store.skills.len() - external_count;
        let mut visible: Vec<_> = store
            .skills
            .iter()
            .filter(|(_, skill)| {
                LibraryView::for_skill(skill) == self.library
                    && (self.show_hidden || !skill.hidden)
                    && skill.matches(&query)
            })
            .collect();
        visible.sort_by_cached_key(|(_, skill)| {
            (
                if self.sort == Sort::Status {
                    (!skill.enabled, skill.hidden)
                } else {
                    (false, false)
                },
                skill.name.to_lowercase(),
            )
        });
        let mut items = column![].spacing(2).width(Length::Fill);
        let selected = self.form.as_ref().map(|form| form.id);
        for &(id, skill) in &visible {
            let status = if skill.hidden {
                "Hidden"
            } else if !skill.enabled {
                "Disabled"
            } else {
                "Enabled"
            };
            let source = if skill.builtin.is_some() {
                "Built-in"
            } else if skill.external.is_some() {
                "External"
            } else {
                "Personal"
            };
            let details = format!("{} · {status} · {source}", skill.target);
            items = items.push(
                button(
                    container(
                        column![
                            text(&skill.name).size(13).wrapping(text::Wrapping::None),
                            text(details).size(12).wrapping(text::Wrapping::None),
                        ]
                        .spacing(3),
                    )
                    .width(Length::Fill)
                    .clip(true),
                )
                .padding([5, 8])
                .width(Length::Fill)
                .style(if selected == Some(*id) {
                    dialog_design::secondary_button
                } else {
                    button::text
                })
                .on_press(Message::Select(*id)),
            );
        }
        let library_search = Setting::Control(Control::SkillLibraryQuery);
        let switch = row([
            (LibraryView::Local, format!("Local ({local_count})")),
            (
                LibraryView::External,
                format!("External ({external_count})"),
            ),
        ]
        .into_iter()
        .map(|(library, label)| {
            let selected = self.library == library;
            button(container(text(label).size(13)).center_x(Length::Fill))
                .width(Length::FillPortion(1))
                .padding([6, 8])
                .style(move |theme, status| dialog_design::segment(theme, status, selected))
                .on_press_maybe(
                    (self.file.is_none()
                        && !self.busy()
                        && self.confirmation.is_none()
                        && self.proposal.is_none())
                    .then_some(Message::Library(library)),
                )
                .into()
        }))
        .spacing(1);
        let sort = reveal.action(
            Setting::Control(Control::SkillLibrarySort),
            pick_list([Sort::Name, Sort::Status], Some(self.sort), Message::Sort)
                .text_size(13)
                .style(dialog_design::form_select)
                .dismiss_on_escape(),
        );
        let delete = action(
            Control::DeleteSkill,
            dialog_design::secondary_action("Delete…").on_press_maybe(
                self.visible_form()
                    .filter(|form| form.skill.builtin.is_none())
                    .map(|_| Message::Delete),
            ),
        );
        let export = action(
            Control::ExportSkill,
            dialog_design::secondary_action("Export…")
                .on_press_maybe((!store.skills.is_empty()).then_some(Message::Export)),
        );
        let actions = if self.library == LibraryView::Local {
            row![
                action(
                    Control::AddSkill,
                    dialog_design::secondary_action("Add").on_press(Message::Add)
                ),
                delete,
                action(
                    Control::ImportSkill,
                    dialog_design::secondary_action("Import Markdown…").on_press(Message::Import)
                ),
                export,
            ]
        } else {
            row![
                action(
                    Control::ImportExternal,
                    dialog_design::secondary_action("Import external…")
                        .on_press(Message::External(external::Message::OpenImport))
                ),
                delete,
                action(
                    Control::ExternalUpdates,
                    dialog_design::secondary_action("Check updates…").on_press_maybe(
                        external::Panel::can_check(store)
                            .then_some(Message::External(external::Message::OpenUpdates))
                    )
                ),
                action(
                    Control::SkillProviders,
                    dialog_design::secondary_action("Providers…").on_press_maybe(
                        (!self.busy())
                            .then_some(Message::External(external::Message::OpenProviders))
                    )
                ),
                export,
            ]
        };
        let placeholder = if query.is_empty() && self.library == LibraryView::External {
            "No external skills. Import one from a provider."
        } else {
            "No matching skills"
        };
        let items: Element<'_, Message> = if visible.is_empty() {
            container(text(placeholder).size(13))
                .center(Length::Fill)
                .padding(8)
                .into()
        } else {
            scrollable(items)
                .id(skill_library_rows(reveal))
                .height(Length::Fill)
                .into()
        };
        let library = column![
            library_preferences,
            switch,
            row![
                sort,
                option(
                    Control::ShowHiddenSkills,
                    checkbox(self.show_hidden)
                        .label("Show hidden built-in skills")
                        .size(16)
                        .text_size(12)
                        .style(dialog_design::form_checkbox)
                        .on_toggle(Message::ShowHidden)
                ),
                action(
                    Control::SkillStatistics,
                    dialog_design::secondary_action("Statistics…").on_press_maybe(
                        (self.statistics_root.is_some() && !self.pending_edit() && !self.busy())
                            .then_some(Message::Statistics(statistics_view::Message::Open))
                    )
                ),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .wrap(),
            reveal.wrap(
                library_search,
                reveal.input(
                    library_search,
                    true,
                    text_input("Search skills…", &self.search)
                        .size(13)
                        .style(dialog_design::form_input)
                        .on_input(Message::Search)
                )
            ),
            container(items)
                .height(Length::Fill)
                .style(dialog_design::sidebar),
            text(format!("{} skills shown", visible.len())).size(12),
            actions.spacing(6).wrap(),
        ]
        .width(340)
        .spacing(6);
        let body: Element<'_, Message> = if self.shortening.is_some() {
            column![
                text("Shortening skill with the local model…"),
                button("Cancel").on_press(Message::Cancel)
            ]
            .spacing(8)
            .into()
        } else if let Some(proposal) = &self.proposal {
            preview(proposal)
        } else if let Some(confirmation) = self.confirmation {
            confirmation_view(confirmation)
        } else if self.importing() {
            self.import_paths_view()
        } else if let Some(form) = self.visible_form() {
            Self::form_view(form, shorten_available, reveal)
        } else {
            column![
                field(
                    "Skill name",
                    text_input("", "")
                        .size(13)
                        .width(Length::Fill)
                        .style(dialog_design::form_input)
                ),
                field(
                    "Description",
                    text_input("", "")
                        .size(13)
                        .width(Length::Fill)
                        .style(dialog_design::form_input)
                ),
                field(
                    "Tags",
                    text_input("Comma-separated tags", "")
                        .size(13)
                        .width(Length::Fill)
                        .style(dialog_design::form_input)
                ),
                field(
                    "Target",
                    row![
                        text("Both").size(13).style(text::secondary),
                        checkbox(false).label("Active").text_size(13)
                    ]
                    .spacing(12)
                ),
                text("Skill Markdown").size(13),
                container(
                    text("Select a skill to edit its Markdown.")
                        .size(13)
                        .style(text::secondary)
                )
                .center(Length::Fill)
                .style(dialog_design::sidebar),
            ]
            .spacing(8)
            .height(Length::Fill)
            .into()
        };
        let layout = row![
            library,
            container(body).width(Length::Fill).height(Length::Fill)
        ]
        .spacing(14)
        .height(Length::Fill);
        column![
            (!self.imported_preferences.is_empty()).then_some(imported),
            self.skill_creation_override.map(|_| text(
                "Learning rules into skills is managed by policy."
            )
            .size(13)
            .wrapping(text::Wrapping::WordOrGlyph)),
            top_preferences,
            layout,
            self.notice.as_deref().map(|notice| text(notice).size(13))
        ]
        .spacing(12)
        .height(Length::Fill)
        .into()
    }

    fn import_paths_view(&self) -> Element<'_, Message> {
        let paths = text_editor(&self.import_paths)
            .placeholder("Absolute Markdown file paths")
            .height(Length::Fill);
        let paths = if self.in_flight {
            paths
        } else {
            paths.on_action(Message::ImportPaths)
        };
        column![
            text("Import Markdown").size(19),
            text("Enter one absolute Markdown file path per line. All files must be valid to import them together.")
                .size(13),
            paths,
            row![
                button("Import").on_press_maybe((!self.in_flight).then_some(Message::RunFile)),
                button("Browse…").on_press_maybe((!self.in_flight).then_some(Message::BrowseImport)),
                button("Cancel").on_press_maybe((!self.in_flight).then_some(Message::Cancel))
            ]
            .spacing(6)
            .wrap(),
        ]
        .spacing(8)
        .height(Length::Fill)
        .into()
    }

    fn export_view<'a>(&'a self, store: &'a Store) -> Element<'a, Message> {
        let enabled = !self.in_flight;
        let count = self.export_skills.len();
        let batch = count > 1;
        let placeholder = if batch {
            "Existing absolute folder path"
        } else {
            "Absolute Markdown file path"
        };
        let mut entries = column![].spacing(5);
        for (&id, skill) in &store.skills {
            entries = entries.push(
                checkbox(self.export_skills.contains(&id))
                    .label(&skill.name)
                    .on_toggle_maybe(
                        enabled.then_some(move |selected| Message::ExportSkill(id, selected)),
                    ),
            );
        }
        column![
            text("Export Markdown").size(19),
            row![
                text(format!("{count} selected")).size(13),
                button("Select all").on_press_maybe(enabled.then_some(Message::ExportAll(true))),
                button("Clear selection")
                    .on_press_maybe(enabled.then_some(Message::ExportAll(false))),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .wrap(),
            scrollable(entries).height(Length::Fill),
            text(if batch {
                "Select one existing folder. New files receive unique names and existing files are preserved."
            } else {
                "Choose a new Markdown file. Existing files are preserved."
            })
            .size(13),
            row![
                text_input(placeholder, &self.path)
                    .on_input_maybe((enabled && count > 0).then_some(Message::Path)),
                batch.then(|| button("Browse…").on_press_maybe(enabled.then_some(Message::BrowseExport))),
            ]
            .spacing(8),
            self.notice.as_deref().map(|notice| text(notice).size(13)),
            row![
                button("Export selected")
                    .on_press_maybe((enabled && count > 0).then_some(Message::RunFile)),
                button("Cancel").on_press_maybe(enabled.then_some(Message::Cancel)),
            ]
            .spacing(8),
        ]
        .spacing(8)
        .height(Length::Fill)
        .into()
    }

    fn form_view<'a>(
        form: &'a Form,
        shorten_available: bool,
        reveal: &'a Reveal,
    ) -> Element<'a, Message> {
        let fields = responsive(move |size| {
            // Give the form a finite height inside the scrollable so its editor can fill
            // the remaining space. A minimum keeps the fields usable in compact tabs.
            let minimum = if form.find.is_open() { 560.0 } else { 480.0 };
            Self::form_fields(form, size.height.max(minimum), reveal)
        });
        let action = |control, button| reveal.action(Setting::Control(control), button);
        let actions = row![
            action(
                Control::ApplySkill,
                button("Apply skill edits").on_press_maybe(form.dirty.then_some(Message::Commit))
            ),
            action(
                Control::RevertSkill,
                button("Revert edits").on_press_maybe(form.dirty.then_some(Message::Revert))
            ),
            action(
                Control::ShortenSkill,
                button("Shorten with local AI…").on_press_maybe(
                    (shorten_available && (form.dirty || shorten::available(&form.skill)))
                        .then_some(Message::Shorten)
                )
            )
        ]
        .spacing(6)
        .wrap();

        column![fields, actions]
            .spacing(8)
            .height(Length::Fill)
            .into()
    }

    fn form_fields<'a>(form: &'a Form, height: f32, reveal: &Reveal) -> Element<'a, Message> {
        let input = |control, label, input: iced::widget::TextInput<'a, Message>| {
            let setting = Setting::Control(control);
            reveal.wrap(
                setting,
                field(
                    label,
                    reveal.input(
                        setting,
                        true,
                        input
                            .size(13)
                            .width(Length::Fill)
                            .style(dialog_design::form_input),
                    ),
                ),
            )
        };
        let action = |control, button| reveal.action(Setting::Control(control), button);
        let skill = &form.skill;
        let builtin = skill.builtin.as_ref().map(|_| {
            row![
                text("Built-in skill shipped with korTTY. Unmodified skills update with new releases.").size(12).width(Length::Fill),
                action(
                    Control::RestoreBundledSkill,
                    dialog_design::secondary_action("Restore bundled version…").on_press(Message::Reset)
                ),
                action(
                    Control::ToggleBundledSkill,
                    dialog_design::secondary_action(if skill.hidden { "Unhide" } else { "Hide" })
                        .on_press(Message::Hide(!skill.hidden))
                )
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .wrap()
        });
        let fields = column![
            builtin,
            external::source_view(skill),
            input(
                Control::SkillName,
                "Skill name",
                text_input("Skill name", &skill.name).on_input(Message::EditName)
            ),
            input(
                Control::SkillDescription,
                "Description",
                text_input("Description", &skill.description).on_input(Message::EditDescription)
            ),
            input(
                Control::SkillTags,
                "Tags",
                text_input("Comma-separated tags", &form.tags).on_input(Message::EditTags)
            ),
            row![
                reveal.action(
                    Setting::Control(Control::SkillTarget),
                    row![
                        text("Target").size(13).width(76),
                        pick_list(Target::ALL, Some(skill.target), Message::EditTarget)
                            .text_size(13)
                            .style(dialog_design::form_select)
                            .dismiss_on_escape()
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center)
                ),
                reveal.action(
                    Setting::Control(Control::SkillActive),
                    checkbox(skill.enabled)
                        .label("Active")
                        .size(18)
                        .text_size(13)
                        .style(dialog_design::form_checkbox)
                        .on_toggle(Message::EnableSkill)
                )
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .wrap(),
            column![
                row![
                    reveal.wrap(
                        Setting::Control(Control::SkillMarkdownContent),
                        text("Skill Markdown").size(13)
                    ),
                    reveal.action(
                        Setting::Control(Control::FindSkill),
                        dialog_design::secondary_action("Find…")
                            .on_press(Message::Find(document_find::Message::Open))
                    ),
                ]
                .align_y(Alignment::Center),
                form.find.view(Message::Find),
            ]
            .spacing(4),
            form.find.bind(
                text_editor(&form.markdown)
                    .height(Length::Fill)
                    .size(13)
                    .font(Font::MONOSPACE)
                    .on_action(Message::EditContent),
                Message::Find,
            ),
            reveal.wrap(
                Setting::Control(Control::SkillLearnedRules),
                text("Learned rules · one per line").size(13)
            ),
            text_editor(&form.rules)
                .height(85)
                .size(13)
                .on_action(Message::EditRules),
        ]
        .spacing(8)
        .width(Length::Fill)
        .height(height);
        scrollable(container(fields).padding(iced::padding::right(14)))
            .id(reveal.viewport.clone())
            .height(Length::Fill)
            .into()
    }
}

fn skill_library_rows(reveal: &Reveal) -> iced::widget::Id {
    iced::widget::Id::from(format!("{:?}/skills/library", reveal.content_scope))
}

const MAX_NEW_NAME_ATTEMPTS: usize = super::MAX_SKILLS + 1;

fn preview(proposal: &shorten::Proposal) -> Element<'static, Message> {
    let before = shorten::display(&proposal.original);
    let after = shorten::display(&proposal.suggested);
    let summary = format!("{} → {} bytes", before.len(), after.len());
    let panel = |title, body| {
        column![
            text(title).size(14),
            scrollable(text(body).font(Font::MONOSPACE).size(13)).height(Length::Fill)
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .spacing(8)
    };
    column![
        text("Review shortened skill").size(19),
        text(summary).size(13),
        row![panel("Original", before), panel("Proposal", after)]
            .height(Length::Fill)
            .spacing(12),
        row![
            button("Apply proposal").on_press(Message::AcceptShortening),
            button("Cancel").on_press(Message::Cancel),
        ]
        .spacing(6)
    ]
    .height(Length::Fill)
    .spacing(8)
    .into()
}

fn confirmation_view(confirmation: Confirmation) -> Element<'static, Message> {
    let (heading, explanation) = match confirmation {
        Confirmation::Delete(_) => (
            "Remove skill?",
            "The skill will be removed when you save the library.",
        ),
        Confirmation::Reset(_) => (
            "Restore bundled skill?",
            "Customizations to the bundled skill will be discarded.",
        ),
        Confirmation::DisableAutoDetection => (
            "Disable automatic selection?",
            "All bundled skills will be disabled. Enabled personal skills will apply without relevance filtering.",
        ),
    };
    column![
        text(heading).size(19),
        text(explanation).size(13),
        row![
            button("Confirm").on_press(Message::Confirm),
            button("Cancel").on_press(Message::Cancel),
        ]
        .spacing(6)
    ]
    .spacing(8)
    .into()
}

fn field<'a>(label: &'static str, input: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    row![text(label).size(13).width(76), input.into()]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
}

fn bounded(mut value: String, limit: usize) -> String {
    value.truncate(value.floor_char_boundary(limit.min(value.len())));
    value
}

fn import_paths(text: &str) -> Result<Vec<PathBuf>, String> {
    let mut paths = Vec::new();
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        if paths.len() == MAX_IMPORT_FILES {
            return Err(format!(
                "Choose up to {MAX_IMPORT_FILES} Markdown files at a time."
            ));
        }
        let path = PathBuf::from(line);
        if line.len() > MAX_PATH_BYTES || line.chars().any(char::is_control) || !path.is_absolute()
        {
            return Err("Enter one absolute Markdown file path per line.".into());
        }
        paths.push(path);
    }
    if paths.is_empty() {
        return Err("Choose at least one Markdown file.".into());
    }
    Ok(paths)
}

fn edit_document(content: &mut text_editor::Content, action: text_editor::Action) -> bool {
    if !action.is_edit() {
        content.perform(action);
        return false;
    }
    let before = content.text();
    content.perform(action);
    if content.text().len() > MAX_SKILL_BYTES {
        *content = text_editor::Content::with_text(&before);
        false
    } else {
        true
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn first_skill_page_selection_is_read_only_and_preserves_a_later_selection() {
        use super::{Editor, Store};

        let store = Store::default();
        let initial = store.clone();
        let mut editor = Editor::default();
        editor.select_initial(&store);
        let form = editor.form.as_ref().unwrap();
        assert_eq!(form.skill.name, "Ansible");
        assert!(!form.dirty);
        let id = store
            .skills
            .iter()
            .find(|(_, skill)| skill.name == "Bash")
            .map(|(&id, _)| id)
            .unwrap();
        editor.select(&store, id);
        editor.select_initial(&store);
        assert_eq!(editor.form.as_ref().unwrap().id, id);
        assert!(!editor.pending_edit());
        assert!(store.same_definitions(&initial));
    }

    #[test]
    fn skill_library_search_focuses_the_filter_and_keeps_the_active_form() {
        use crate::ai_manager::search::Target as SearchTarget;
        use crate::ai_manager::{Configuration, Dialog, Message as ManagerMessage};
        use crate::settings_search::test_input;
        use iced::keyboard::Key;
        use iced_runtime::{UserInterface, user_interface::Cache};
        use std::sync::Arc;

        let profile = crate::snippets::tests::Profile::new();
        let mut manager = Dialog::new(
            Arc::new(Configuration::default()),
            profile.0.clone(),
            Vec::new(),
            true,
            None,
        );
        let skill_target = Setting::Control(Control::SkillTarget);
        let _ = manager.update(ManagerMessage::Search("skill target".into()));
        assert!(
            !manager
                .search_results()
                .any(|target| target == SearchTarget::Setting(skill_target))
        );
        let _ = manager.open_skill_find_for_test();
        assert!(manager.skills.find_open());
        let _ = manager.update(ManagerMessage::Skills(Message::EditName(
            "Unsaved fixture skill".into(),
        )));
        assert!(manager.skills.pending_edit());
        let id = manager.skills.form.as_ref().unwrap().id;
        let old_target = manager.skills.form.as_ref().unwrap().skill.target;
        let reveal = |manager: &mut Dialog, query: &str, control| {
            let _ = manager.update(ManagerMessage::Search(query.into()));
            let setting = Setting::Control(control);
            assert_eq!(
                manager.search_results().next(),
                Some(SearchTarget::Setting(setting))
            );
            let task = manager.update(ManagerMessage::SearchChoose);
            assert_eq!(manager.revealed.setting, Some(setting));
            task
        };
        let _ = reveal(&mut manager, "skill target", Control::SkillTarget);
        let _ = reveal(
            &mut manager,
            "external skill providers",
            Control::SkillProviders,
        );
        assert_eq!(manager.skills.library, LibraryView::External);
        assert!(!manager.skills.file_prompt_open());
        assert!(manager.skills.form.as_ref().unwrap().find.is_open());
        let _ = reveal(&mut manager, "skill target", Control::SkillTarget);
        assert_eq!(manager.skills.library, LibraryView::Local);
        let task = reveal(
            &mut manager,
            "search skills library",
            Control::SkillLibraryQuery,
        );
        let typed = {
            let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
            let mut interface = UserInterface::build(
                manager.view(Vec::new(), Vec::new()),
                Size::new(900.0, 480.0),
                Cache::default(),
                &mut renderer,
            );
            test_input::apply(&mut interface, &renderer, task);
            test_input::press(
                &mut interface,
                &mut renderer,
                Key::Character("q".into()),
                Some("q"),
            )
        };
        assert!(
            matches!(typed.as_slice(), [ManagerMessage::Skills(Message::Search(value))] if value == "q")
        );
        for event in typed {
            let _ = manager.update(event);
        }
        assert_eq!(manager.skills.search, "q");
        assert!(manager.skills.find_open());
        let form = manager.skills.form.as_ref().unwrap();
        assert_eq!(form.id, id);
        assert_eq!(form.skill.target, old_target);
        assert_eq!(form.skill.name, "Unsaved fixture skill");
        assert!(form.dirty);
        let _ = manager.update(ManagerMessage::Skills(Message::External(
            external::Message::OpenProviders,
        )));
        assert!(manager.skills.file_prompt_open());
        let stale = manager.update(ManagerMessage::Reveal(SearchTarget::Setting(skill_target)));
        assert!(iced_runtime::task::into_stream(stale).is_none());
    }

    #[test]
    fn imported_skill_switches_keep_confirmation_and_managed_overrides() {
        use super::*;
        let mut hints = super::super::JavaPreferences::default();
        for preference in super::super::Preference::ALL {
            hints.set(preference, false);
        }
        let mut editor = Editor::default().with_imported_preferences(hints);
        editor.set_statistics_policy(Some(true));
        editor.set_skill_creation_override(Some(false));
        let mut store = Store::default();
        let _ = editor.update(
            &mut store,
            Message::UseImported(super::super::Preference::LearnedRules),
            None,
        );
        let _ = editor.update(
            &mut store,
            Message::UseImported(super::super::Preference::Statistics),
            None,
        );
        assert!(store.learned_rules_enabled && store.usage_statistics);
        let _ = editor.update(
            &mut store,
            Message::UseImported(super::super::Preference::AutoDetect),
            None,
        );
        assert!(store.auto_detect);
        assert!(matches!(
            editor.confirmation,
            Some(Confirmation::DisableAutoDetection)
        ));
        let _ = editor.update(&mut store, Message::Confirm, None);
        assert!(!store.auto_detect);
        editor.set_statistics_policy(None);
        editor.set_skill_creation_override(None);
        for preference in super::super::Preference::ALL {
            let _ = editor.update(&mut store, Message::UseImported(preference), None);
        }
        assert!(!store.enabled && !store.learned_rules_enabled && !store.usage_statistics);
    }

    use iced::advanced::{Layout, layout, widget::Tree};
    use iced::futures::{StreamExt as _, executor::block_on};
    use iced::{Pixels, Renderer, Size};

    use super::*;

    fn output(task: Task<Message>) -> Message {
        let mut actions = iced_runtime::task::into_stream(task).unwrap();
        let Some(iced_runtime::Action::Output(result)) = block_on(actions.next()) else {
            panic!("Missing Markdown import task output");
        };
        result
    }

    #[test]
    fn skill_learning_policy_locks_the_effective_value_without_editing_the_saved_preference() {
        let mut editor = Editor::default();
        let mut store = Store::default();
        assert!(store.learned_rules_enabled);
        let auto_detect = store.auto_detect;
        let _ = editor.update(&mut store, Message::LearnedRulesEnabled(false), None);
        assert!(!store.learned_rules_enabled);
        editor.set_skill_creation_override(Some(true));
        let _ = editor.update(&mut store, Message::LearnedRulesEnabled(true), None);
        assert!(!store.learned_rules_enabled);
        editor.set_skill_creation_override(None);
        let _ = editor.update(&mut store, Message::LearnedRulesEnabled(true), None);
        editor.set_skill_creation_override(Some(false));
        let _ = editor.update(&mut store, Message::LearnedRulesEnabled(false), None);
        assert!(store.learned_rules_enabled);
        assert_eq!(store.auto_detect, auto_detect);
    }

    #[test]
    fn skill_rule_reload_keeps_selection_and_search() {
        let mut editor = Editor::default();
        let mut store = Store::default();
        let id = *store.skills.keys().next().unwrap();
        editor.select(&store, id);
        editor.search = "Search text".into();
        let skill = store.skills.get_mut(&id).unwrap();
        skill.rules.push("Check the target.".into());
        assert!(editor.can_reload_after_rule());
        editor.reload_after_rule(&store);
        let form = editor.form.as_ref().unwrap();
        assert_eq!(form.id, id);
        assert!(form.rules.text().contains("Check the target."));
        assert_eq!(editor.search, "Search text");
        assert!(!editor.pending_edit());
        store.skills.remove(&id);
        editor.reload_after_rule(&store);
        assert!(editor.form.is_none());
        assert_eq!(editor.search, "Search text");
    }

    #[test]
    fn skill_markdown_chooser_filters_imports_and_discards_cancelled_listings() {
        let profile = crate::snippets::tests::Profile::new();
        let folder = profile.0.canonicalize().unwrap();
        std::fs::create_dir(folder.join("Child")).unwrap();
        for name in ["first skill.MD", "last skill.Markdown", "ignored.txt"] {
            std::fs::write(folder.join(name), "Test instructions.\n").unwrap();
        }

        let mut editor = Editor::default();
        let mut store = Store::default();
        let original = store.clone();
        let folder_input = Message::Chooser(chooser::Message::Folder(
            folder.to_str().unwrap().to_owned(),
        ));
        let go = Message::Chooser(chooser::Message::Go);
        let open = |editor: &mut Editor, store: &mut Store| {
            let _ = editor.update(store, Message::Import, None);
            // This test double avoids enumerating the user's home directory.
            let _ = editor.update(
                store,
                Message::Chooser(chooser::Message::Listed(
                    editor.ticket,
                    Err("Fixture starting folder".into()),
                )),
                None,
            );
            let _ = editor.update(store, folder_input.clone(), None);
            output(editor.update(store, go.clone(), None))
        };
        let cancelled = open(&mut editor, &mut store);
        let _ = editor.update(&mut store, Message::Cancel, None);
        assert_eq!(store, original);
        assert!(!editor.importing());

        let listing = open(&mut editor, &mut store);
        let Message::Chooser(chooser::Message::Listed(ticket, Ok(directory))) = &listing else {
            panic!("Missing filtered Markdown listing");
        };
        assert_eq!(
            directory
                .entries
                .iter()
                .map(|entry| entry.display.as_str())
                .collect::<Vec<_>>(),
            ["Child", "first skill.MD", "last skill.Markdown"],
        );
        let Message::Chooser(chooser::Message::Listed(cancelled_ticket, _)) = &cancelled else {
            panic!("Missing cancelled listing");
        };
        let _ = editor.update(&mut store, cancelled.clone(), None);
        let _ = editor.update(
            &mut store,
            Message::Chooser(chooser::Message::Entry(*cancelled_ticket, 1)),
            None,
        );
        assert!(editor.chooser.as_ref().unwrap().selection().is_empty());
        let _ = editor.update(&mut store, listing.clone(), None);
        for index in [1, 2] {
            let _ = editor.update(
                &mut store,
                Message::Chooser(chooser::Message::Entry(*ticket, index)),
                None,
            );
        }
        assert_eq!(editor.chooser.as_ref().unwrap().selection().len(), 2);
        let result = output(editor.update(&mut store, Message::RunFile, None));
        let _ = editor.update(&mut store, result, None);
        assert_eq!(store.skills.len(), original.skills.len() + 2);
        assert_eq!(editor.form.as_ref().unwrap().skill.name, "last skill");
        assert!(!editor.importing());
        assert!(editor.chooser.is_none());
    }

    #[test]
    fn skill_markdown_batch_import_commits_only_after_every_file_is_read() {
        let profile = crate::snippets::tests::Profile::new();
        let folder = profile.0.canonicalize().unwrap();
        let first = folder.join("first skill.md");
        let invalid = folder.join("invalid.md");
        let last = folder.join("last skill.markdown");
        std::fs::write(&first, "First skill instructions.\n").unwrap();
        std::fs::write(&invalid, [0xff, 0xfe]).unwrap();
        std::fs::write(&last, "Last skill instructions.\n").unwrap();
        let mut editor = Editor::default();
        let mut store = Store::default();
        let original = store.clone();
        let _ = editor.update(
            &mut store,
            Message::Search("No matching skills".into()),
            None,
        );
        let _ = editor.update(&mut store, Message::Import, None);
        let _ = editor.update(&mut store, Message::UseTypedPath, None);
        let submit = |editor: &mut Editor, store: &mut Store, second: &std::path::Path| {
            editor.import_paths = text_editor::Content::new();
            let _ = editor.update(
                store,
                Message::ImportPaths(text_editor::Action::Edit(text_editor::Edit::Paste(
                    std::sync::Arc::new(format!("{}\n\n{}", first.display(), second.display())),
                ))),
                None,
            );
            let result = output(editor.update(store, Message::RunFile, None));
            let _ = editor.update(store, result, None);
        };

        submit(&mut editor, &mut store, &invalid);
        assert_eq!(store, original);
        assert!(editor.file == Some(FileAction::Import));
        assert!(
            editor
                .notice
                .as_deref()
                .unwrap()
                .contains("Markdown file 2")
        );

        submit(&mut editor, &mut store, &last);
        assert_eq!(store.skills.len(), original.skills.len() + 2);
        assert_eq!(editor.form.as_ref().unwrap().skill.name, "last skill");
        assert!(editor.search.is_empty());
        assert!(editor.file.is_none());
        assert!(
            editor
                .notice
                .as_deref()
                .unwrap()
                .contains("2 skills imported")
        );
    }

    #[test]
    fn skill_markdown_batch_import_leaves_the_library_unchanged_when_full() {
        let skill = |name: &str| Skill {
            name: name.into(),
            ..Skill::default()
        };
        let mut editor = Editor::default();
        let mut store = Store {
            skills: (1..super::super::MAX_SKILLS as u64)
                .map(|id| (id, skill("Existing skill")))
                .collect(),
            ..Store::default()
        };
        let original = store.clone();
        editor.finish_import(&mut store, Ok(vec![skill("First"), skill("Second")]));
        assert_eq!(store, original);
        assert!(
            editor
                .notice
                .as_deref()
                .unwrap()
                .contains("library exceeds its size limit")
        );
    }

    #[test]
    fn skill_markdown_batch_export_uses_selected_drafts_and_preserves_existing_files() {
        let profile = crate::snippets::tests::Profile::new();
        let folder = profile.0.canonicalize().unwrap();
        let existing = folder.join("DEMO-TOOL.MD");
        std::fs::write(&existing, "Existing file").unwrap();
        let mut store = Store {
            skills: ["Demo / Tool", "demo-tool", "Unselected"]
                .into_iter()
                .zip(1..)
                .map(|(name, id)| {
                    (
                        id,
                        Skill {
                            name: name.into(),
                            content: "Original instructions.".into(),
                            ..Skill::default()
                        },
                    )
                })
                .collect(),
            ..Store::default()
        };
        let mut editor = Editor::default();
        let _ = editor.update(&mut store, Message::Export, None);
        assert_eq!(editor.export_skills, BTreeSet::from([1, 2, 3]));
        let _ = editor.update(&mut store, Message::ExportAll(false), None);
        assert!(editor.export_skills.is_empty());
        let _ = editor.update(&mut store, Message::Cancel, None);
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);

        let _ = editor.update(&mut store, Message::Select(1), None);
        let _ = editor.update(
            &mut store,
            Message::EditContent(text_editor::Action::Edit(text_editor::Edit::Paste(
                std::sync::Arc::new("Updated draft. ".into()),
            ))),
            None,
        );
        let _ = editor.update(&mut store, Message::Export, None);
        assert_eq!(editor.export_skills, BTreeSet::from([1]));
        let _ = editor.update(&mut store, Message::ExportSkill(2, true), None);
        let _ = editor.update(
            &mut store,
            Message::Path(folder.to_str().unwrap().to_owned()),
            None,
        );
        let listing = output(editor.update(&mut store, Message::BrowseExport, None));
        let _ = editor.update(&mut store, listing, None);
        assert_eq!(
            editor.chooser.as_ref().unwrap().chosen_folder(),
            Some(folder.as_path())
        );
        let result = output(editor.update(&mut store, Message::RunFile, None));
        let _ = editor.update(&mut store, result, None);

        assert_eq!(std::fs::read_to_string(&existing).unwrap(), "Existing file");
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 3);
        let first = markdown::read(&folder.join("demo-tool-2.md")).unwrap();
        assert_eq!(first.name, "Demo / Tool");
        assert!(first.content.contains("Updated draft."));
        let second = markdown::read(&folder.join("demo-tool-3.md")).unwrap();
        assert_eq!(second.name, "demo-tool");
        assert_eq!(editor.notice.as_deref(), Some("2 skills exported."));
        assert!(!editor.file_prompt_open());
    }

    #[test]
    fn skill_library_has_selectable_rows_in_compact_manager() {
        use iced::advanced::widget::{Operation, operation};
        use iced::{Rectangle, Vector};
        use iced_runtime::{UserInterface, user_interface::Cache};

        struct Rows {
            id: iced::widget::Id,
            height: Option<f32>,
        }

        impl Operation for Rows {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                operate(self);
            }

            fn scrollable(
                &mut self,
                id: Option<&iced::widget::Id>,
                bounds: Rectangle,
                _: Rectangle,
                _: Vector,
                _: &mut dyn operation::Scrollable,
            ) {
                if id == Some(&self.id) {
                    self.height = Some(bounds.height);
                }
            }
        }

        let store = Store::default();
        let mut editor = Editor::default();
        editor.select_initial(&store);
        let reveal = Reveal::default();
        let mut renderer = Renderer::new(Font::DEFAULT, Pixels(13.0));
        for size in [Size::new(736.0, 250.0), Size::new(950.0, 440.0)] {
            let mut ui = UserInterface::build(
                editor.view(&store, false, &reveal, &[]),
                size,
                Cache::default(),
                &mut renderer,
            );
            let mut rows = Rows {
                id: skill_library_rows(&reveal),
                height: None,
            };
            ui.operate(&renderer, &mut rows);
            assert!(
                rows.height.is_some_and(|height| height >= 45.0),
                "{size:?}: {:?}",
                rows.height
            );
        }
    }

    #[test]
    fn skill_markdown_grows_and_actions_stay_visible_in_compact_forms() {
        let store = Store::default();
        let (&id, skill) = store.skills.first_key_value().unwrap();
        for show_find in [false, true] {
            let mut form = Form::new(id, skill);
            if show_find {
                let _ = form
                    .find
                    .update::<Message>(&mut form.markdown, document_find::Message::Open);
            }
            let reveal = Reveal::default();
            let mut view = Editor::form_view(&form, false, &reveal);
            let mut tree = Tree::new(view.as_widget());
            let renderer = Renderer::new(Font::DEFAULT, Pixels(14.0));

            let mut measure = |size| {
                let node = view.as_widget_mut().layout(
                    &mut tree,
                    &renderer,
                    &layout::Limits::new(Size::ZERO, size),
                );
                let layout = Layout::new(&node);
                let mut sections = layout.children();
                let fields = sections.next().unwrap();
                let actions = sections.next().unwrap();
                let viewport = fields.children().next().unwrap();
                let padded_form = viewport.children().next().unwrap();
                let form = padded_form.children().next().unwrap();
                let mut fields = form.children();
                let markdown = fields.nth(6).unwrap().bounds();
                let rules = fields.nth(1).unwrap().bounds();
                (
                    viewport.bounds().height,
                    form.bounds().height,
                    markdown,
                    rules,
                    actions.bounds(),
                )
            };

            let (
                regular_viewport,
                regular_height,
                regular_markdown,
                regular_rules,
                regular_actions,
            ) = measure(Size::new(640.0, 640.0));
            let (tall_viewport, tall_height, tall_markdown, tall_rules, _) =
                measure(Size::new(640.0, 1040.0));
            assert_eq!(regular_height, regular_viewport);
            assert_eq!(tall_height, tall_viewport);
            assert!((tall_markdown.height - regular_markdown.height - 400.0).abs() < 1.0);
            assert_eq!(tall_rules.height, regular_rules.height);
            assert!(tall_markdown.y + tall_markdown.height < tall_rules.y);

            let (viewport_height, form_height, markdown, rules, actions) =
                measure(Size::new(245.0, 180.0));
            assert!(viewport_height > 0.0);
            assert!(form_height > viewport_height);
            assert!(markdown.height >= 85.0);
            assert!(rules.y + rules.height <= form_height);
            assert!(actions.height > regular_actions.height);
            assert!(actions.y >= viewport_height);
            assert!(actions.y + actions.height <= 180.0);
        }
    }
}
