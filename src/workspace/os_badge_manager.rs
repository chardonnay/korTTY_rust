//! Native editor for custom OS symbols assigned to saved connections.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::{Element, Size, Task, window};

use crate::connection_store::custom_os_badges::{
    Catalog, CustomBadge, JavaBadgeHint, java_catalog,
};
use crate::profile;
use crate::sftp_window::{Directory, EntryKind, Location, list_local};
use crate::ssh_dialog::unsafe_text;

use super::{Message, Workspace, chrome::focus_dialog_field, dialog_placement::Kind};

mod view;

const TITLE: &str = "OS symbols";
const FAMILY: &str = "Custom";
const NAME_INPUT: &str = "os-badge-manager-name";
const PAGE_SIZE: usize = 48;
const MAX_PATH_BYTES: usize = 8192;
const MAX_NAME_BYTES: usize = 512;

#[derive(Clone, Debug)]
pub enum Event {
    Focus,
    Close,
    Dismiss,
    Loaded(Result<Arc<Catalog>, String>),
    JavaHintsLoaded(Result<BTreeSet<JavaBadgeHint>, String>),
    Select(String),
    Add,
    RestoreImage,
    AdoptJava(JavaBadgeHint),
    JavaPage(bool),
    Rename,
    Delete,
    BrowsePath(String),
    OpenPath,
    Parent,
    Page(bool),
    Pick(u64, usize),
    Listed(u64, Result<Arc<Directory>, String>),
    Name(String),
    SaveName,
    ConfirmDelete,
    Saved(u64, Result<Saved, String>),
}

#[derive(Clone, Debug)]
pub struct Saved {
    catalog: Arc<Catalog>,
    selected: Option<String>,
}

#[derive(Default)]
pub(super) struct State {
    dialogs: BTreeMap<window::Id, Dialog>,
}

struct Dialog {
    id: window::Id,
    owner: window::Id,
    focus_scope: iced::widget::Id,
    catalog: Arc<Catalog>,
    catalog_state: CatalogState,
    java_hints: BTreeSet<JavaBadgeHint>,
    java_page: usize,
    java_problem: Option<String>,
    selected: Option<String>,
    mode: Mode,
    generation: u64,
    writing: bool,
    problem: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CatalogState {
    Loading,
    Ready,
    Unavailable,
}

enum Mode {
    List,
    Browse(Browser),
    Name { target: Target, value: String },
    ConfirmDelete { reference: String, name: String },
}

#[derive(Clone)]
enum Target {
    Add {
        source: PathBuf,
        java_origin: Option<JavaBadgeHint>,
    },
    Rename {
        reference: String,
        family: String,
    },
}

enum Change {
    Name(Target, String),
    RestoreImage { reference: String, source: PathBuf },
    Delete(String),
}

#[derive(Clone)]
enum ImageTarget {
    Add(Option<JavaBadgeHint>),
    Restore(String),
}

struct Browser {
    folder: PathBuf,
    directory: Option<Arc<Directory>>,
    page: usize,
    path: String,
    loading: bool,
    target: ImageTarget,
}

impl Dialog {
    fn new(id: window::Id, owner: window::Id, catalog: Arc<Catalog>) -> Self {
        Self {
            id,
            owner,
            focus_scope: iced::widget::Id::unique(),
            catalog,
            catalog_state: CatalogState::Loading,
            java_hints: BTreeSet::new(),
            java_page: 0,
            java_problem: None,
            selected: None,
            mode: Mode::List,
            generation: 0,
            writing: false,
            problem: None,
        }
    }

    fn selected(&self) -> Option<&CustomBadge> {
        let reference = self.selected.as_deref()?;
        self.catalog
            .entries()
            .iter()
            .find(|badge| badge.reference() == reference)
    }

    fn advance(&mut self) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        self.problem = None;
        self.generation
    }

    fn pending_java(&self) -> impl Iterator<Item = &JavaBadgeHint> {
        self.java_hints.iter().filter(|hint| {
            !self
                .catalog
                .entries()
                .iter()
                .any(|badge| badge.java_origin() == Some(hint))
        })
    }

    fn java_max_page(&self) -> usize {
        self.pending_java().count().saturating_sub(1) / PAGE_SIZE
    }

    fn start_browse(&mut self, target: ImageTarget) -> Task<Message> {
        if let Some(folder) = std::env::home_dir().or_else(|| std::env::current_dir().ok()) {
            return self.browse(folder, String::new(), target);
        }
        self.problem = Some("Could not find a starting folder.".into());
        Task::none()
    }

    fn browse(&mut self, folder: PathBuf, path: String, target: ImageTarget) -> Task<Message> {
        let generation = self.advance();
        self.mode = Mode::Browse(Browser {
            folder: folder.clone(),
            directory: None,
            page: 0,
            path,
            loading: true,
            target,
        });
        let id = self.id;
        Task::perform(
            async move { list_images(&folder).map_err(|error| error.to_string()) },
            move |result| message(id, Event::Listed(generation, result)),
        )
    }

    fn browse_path(&mut self, path: PathBuf) -> Task<Message> {
        let Mode::Browse(browser) = &self.mode else {
            return Task::none();
        };
        self.browse(path, browser.path.clone(), browser.target.clone())
    }

    fn choose_image(&mut self, path: PathBuf) -> Task<Message> {
        if !supported_image(&path) {
            self.problem = Some("Choose a PNG, JPG, GIF or SVG image.".into());
            return Task::none();
        }
        let Mode::Browse(browser) = &self.mode else {
            return Task::none();
        };
        let java_origin = match &browser.target {
            ImageTarget::Add(origin) => origin.clone(),
            ImageTarget::Restore(reference) => {
                return self.save(Change::RestoreImage {
                    reference: reference.clone(),
                    source: path,
                });
            }
        };
        let fallback = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .filter(|name| name.len() <= MAX_NAME_BYTES && !unsafe_text(name))
            .unwrap_or_default();
        let value = java_origin
            .as_ref()
            .and_then(|hint| hint.name.as_deref())
            .unwrap_or(fallback)
            .to_owned();
        self.advance();
        self.mode = Mode::Name {
            target: Target::Add {
                source: path,
                java_origin,
            },
            value,
        };
        focus_dialog_field(self.focus_scope.clone(), NAME_INPUT)
    }

    fn save(&mut self, change: Change) -> Task<Message> {
        let generation = self.advance();
        let id = self.id;
        let mut catalog = Arc::clone(&self.catalog);
        self.writing = true;
        Task::perform(
            async move {
                let edit = Arc::make_mut(&mut catalog);
                let selected = match change {
                    Change::Name(
                        Target::Add {
                            source,
                            java_origin,
                        },
                        name,
                    ) => Some(
                        match java_origin {
                            Some(hint) => edit.adopt_java(&name, FAMILY, &source, hint),
                            None => edit.add(&name, FAMILY, &source),
                        }
                        .map_err(problem)?,
                    ),
                    Change::Name(Target::Rename { reference, family }, name) => {
                        edit.rename(&reference, &name, &family).map_err(problem)?;
                        Some(reference)
                    }
                    Change::RestoreImage { reference, source } => {
                        edit.restore_image(&reference, &source).map_err(problem)?;
                        Some(reference)
                    }
                    Change::Delete(reference) => {
                        edit.remove(&reference).map_err(problem)?;
                        None
                    }
                };
                Ok(Saved { catalog, selected })
            },
            move |result| message(id, Event::Saved(generation, result)),
        )
    }

    fn finish_save(&mut self, result: Result<Saved, String>) -> Option<Arc<Catalog>> {
        self.writing = false;
        match result {
            Ok(Saved { catalog, selected }) => {
                self.catalog = Arc::clone(&catalog);
                self.selected = selected;
                self.mode = Mode::List;
                Some(catalog)
            }
            Err(error) => {
                self.problem = Some(error);
                None
            }
        }
    }

    fn finish_load(&mut self, result: Result<Arc<Catalog>, String>) -> Option<Arc<Catalog>> {
        match result {
            Ok(catalog) => {
                self.catalog_state = CatalogState::Ready;
                if Arc::ptr_eq(&self.catalog, &catalog) {
                    return None;
                }
                self.catalog = Arc::clone(&catalog);
                Some(catalog)
            }
            Err(error) => {
                self.catalog_state = CatalogState::Unavailable;
                self.problem = Some(format!("Could not load the OS symbols ({error})."));
                None
            }
        }
    }

    fn handle(&mut self, action: Event) -> Task<Message> {
        if self.writing || self.catalog_state != CatalogState::Ready {
            return Task::none();
        }
        match action {
            Event::Dismiss => {
                self.advance();
                self.mode = Mode::List;
            }
            Event::Select(reference) if matches!(self.mode, Mode::List) => {
                if self
                    .catalog
                    .entries()
                    .iter()
                    .any(|entry| entry.reference() == reference)
                {
                    self.selected = Some(reference);
                }
            }
            Event::Add if matches!(self.mode, Mode::List) => {
                return self.start_browse(ImageTarget::Add(None));
            }
            Event::RestoreImage if matches!(self.mode, Mode::List) => {
                if let Some(badge) = self.selected().filter(|badge| badge.png().is_empty()) {
                    return self.start_browse(ImageTarget::Restore(badge.reference().into()));
                }
            }
            Event::AdoptJava(hint) if matches!(self.mode, Mode::List) => {
                let pending = self.pending_java().any(|entry| entry == &hint);
                if pending {
                    return self.start_browse(ImageTarget::Add(Some(hint)));
                }
            }
            Event::JavaPage(forward) if matches!(self.mode, Mode::List) => {
                let current = self.java_page.min(self.java_max_page());
                self.java_page = if forward {
                    (current + 1).min(self.java_max_page())
                } else {
                    current.saturating_sub(1)
                };
            }
            Event::Rename if matches!(self.mode, Mode::List) => {
                if let Some(badge) = self.selected() {
                    self.mode = Mode::Name {
                        target: Target::Rename {
                            reference: badge.reference().into(),
                            family: badge.family().into(),
                        },
                        value: badge.name().into(),
                    };
                    self.problem = None;
                    return focus_dialog_field(self.focus_scope.clone(), NAME_INPUT);
                }
            }
            Event::Delete if matches!(self.mode, Mode::List) => {
                if let Some(badge) = self.selected() {
                    self.mode = Mode::ConfirmDelete {
                        reference: badge.reference().into(),
                        name: badge.name().into(),
                    };
                    self.problem = None;
                }
            }
            Event::Listed(generation, result) if generation == self.generation => {
                if let Mode::Browse(browser) = &mut self.mode {
                    browser.loading = false;
                    match result {
                        Ok(directory) => {
                            if let Location::Local(folder) = &directory.path {
                                browser.folder.clone_from(folder);
                            }
                            browser.directory = Some(directory);
                        }
                        Err(error) => {
                            self.problem = Some(format!("Could not open the folder ({error})."));
                        }
                    }
                }
            }
            Event::BrowsePath(path) if path.len() <= MAX_PATH_BYTES && !unsafe_text(&path) => {
                if let Mode::Browse(browser) = &mut self.mode {
                    browser.path = path;
                    self.problem = None;
                }
            }
            Event::OpenPath => {
                if let Mode::Browse(browser) = &self.mode
                    && let Some(path) = browser.absolute_path()
                {
                    return self.choose_image(path);
                }
            }
            Event::Parent => {
                if let Mode::Browse(browser) = &self.mode
                    && !browser.loading
                    && let Some(parent) = browser.folder.parent()
                {
                    return self.browse_path(parent.to_owned());
                }
            }
            Event::Page(forward) => {
                if let Mode::Browse(browser) = &mut self.mode {
                    browser.page = if forward {
                        (browser.page + 1).min(browser.max_page())
                    } else {
                        browser.page.saturating_sub(1)
                    };
                }
            }
            Event::Pick(generation, index) if generation == self.generation => {
                if let Mode::Browse(browser) = &self.mode
                    && let Some((path, kind)) = browser.pick(index)
                {
                    return if kind == EntryKind::Directory {
                        self.browse_path(path)
                    } else {
                        self.choose_image(path)
                    };
                }
            }
            Event::Name(name) if name.len() <= MAX_NAME_BYTES && !unsafe_text(&name) => {
                if let Mode::Name { value, .. } = &mut self.mode {
                    *value = name;
                    self.problem = None;
                }
            }
            Event::SaveName => {
                if let Mode::Name { target, value } = &self.mode
                    && !value.trim().is_empty()
                {
                    return self.save(Change::Name(target.clone(), value.trim().to_owned()));
                }
            }
            Event::ConfirmDelete => {
                if let Mode::ConfirmDelete { reference, .. } = &self.mode {
                    return self.save(Change::Delete(reference.clone()));
                }
            }
            _ => {}
        }
        Task::none()
    }
}

impl Browser {
    fn absolute_path(&self) -> Option<PathBuf> {
        let path = Path::new(&self.path);
        path.is_absolute().then(|| path.to_owned())
    }

    fn max_page(&self) -> usize {
        self.directory.as_ref().map_or(0, |directory| {
            directory.entries.len().saturating_sub(1) / PAGE_SIZE
        })
    }

    fn pick(&self, index: usize) -> Option<(PathBuf, EntryKind)> {
        if self.loading || index / PAGE_SIZE != self.page {
            return None;
        }
        let directory = self.directory.as_ref()?;
        let entry = directory.entries.get(index)?;
        let Location::Local(path) = directory.path.with(&entry.name)? else {
            return None;
        };
        Some((path, entry.kind))
    }
}

fn supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            ["png", "jpg", "jpeg", "gif", "svg"]
                .iter()
                .any(|candidate| extension.eq_ignore_ascii_case(candidate))
        })
}

fn list_images(path: &Path) -> std::io::Result<Arc<Directory>> {
    let mut directory = list_local(path)?;
    directory.entries.retain(|entry| {
        entry.kind == EntryKind::Directory
            || (entry.kind == EntryKind::File
                && directory.path.with(&entry.name).is_some_and(
                    |location| matches!(location, Location::Local(path) if supported_image(&path)),
                ))
    });
    Ok(Arc::new(directory))
}

fn problem(error: std::io::Error) -> String {
    format!("The symbol could not be added or changed ({error}).")
}

fn read_catalog(cached: Arc<Catalog>) -> Result<Arc<Catalog>, String> {
    let root = profile::root().map_err(|error| error.to_string())?;
    let loaded = Catalog::load(&root).map_err(|error| error.to_string())?;
    let same = loaded
        .entries()
        .iter()
        .map(badge_data)
        .eq(cached.entries().iter().map(badge_data));
    Ok(if same { cached } else { Arc::new(loaded) })
}

fn badge_data(badge: &CustomBadge) -> (&str, &str, &str, &[u8], Option<&JavaBadgeHint>) {
    (
        badge.reference(),
        badge.name(),
        badge.family(),
        badge.png(),
        badge.java_origin(),
    )
}

pub(super) fn message(id: window::Id, event: Event) -> Message {
    Message::OsBadgeManager(id, event)
}

impl Workspace {
    pub(super) fn show_os_badge_manager(&mut self, owner: window::Id) -> Task<Message> {
        if let Some((id, focus)) = self.owner_dialog(owner) {
            return window::gain_focus(id).chain(Task::done(focus));
        }
        let Some(manager) = self.connection_managers.get(&owner) else {
            return Task::none();
        };
        let catalog = manager.window.custom_badges();
        let (id, opened) = self.open_owned_placed_dialog(
            owner,
            Kind::OsBadgeManager,
            window::Settings {
                size: Size::new(574.0, 458.0),
                min_size: Some(Size::new(360.0, 300.0)),
                position: window::Position::Centered,
                exit_on_close_request: false,
                ..window::Settings::default()
            },
            Some(|id| message(id, Event::Focus)),
        );
        self.os_badge_manager
            .dialogs
            .insert(id, Dialog::new(id, owner, Arc::clone(&catalog)));
        Task::batch([
            opened,
            Task::perform(async move { read_catalog(catalog) }, move |result| {
                message(id, Event::Loaded(result))
            }),
            Task::perform(
                async {
                    profile::root()
                        .and_then(|root| java_catalog::load(&root))
                        .map_err(|error| error.to_string())
                },
                move |result| message(id, Event::JavaHintsLoaded(result)),
            ),
        ])
    }

    pub(super) fn os_badge_manager_title(&self, id: window::Id) -> Option<&'static str> {
        self.os_badge_manager
            .dialogs
            .contains_key(&id)
            .then_some(TITLE)
    }

    pub(super) fn os_badge_manager_view(&self, id: window::Id) -> Option<Element<'_, Message>> {
        let dialog = self.os_badge_manager.dialogs.get(&id)?;
        Some(dialog.view().map(move |event| message(id, event)))
    }

    pub(super) fn os_badge_manager_for_owner(&self, owner: window::Id) -> Option<window::Id> {
        self.os_badge_manager
            .dialogs
            .values()
            .find(|dialog| dialog.owner == owner)
            .map(|dialog| dialog.id)
    }

    pub(super) fn os_badge_manager_saving(&self) -> Option<window::Id> {
        self.os_badge_manager
            .dialogs
            .values()
            .find(|dialog| dialog.writing)
            .map(|dialog| dialog.id)
    }

    pub(super) fn close_os_badge_manager(&mut self, id: window::Id) -> Option<Task<Message>> {
        if self.os_badge_manager.dialogs.get(&id)?.writing {
            return Some(Task::none());
        }
        let dialog = self.os_badge_manager.dialogs.remove(&id)?;
        Some(self.close_placed_dialog_and_focus(id, dialog.owner))
    }

    pub(super) fn update_os_badge_manager(
        &mut self,
        id: window::Id,
        event: Event,
    ) -> Task<Message> {
        let another_save = matches!(event, Event::SaveName | Event::ConfirmDelete)
            && self
                .os_badge_manager_saving()
                .is_some_and(|saving| saving != id);
        let Some(dialog) = self.os_badge_manager.dialogs.get_mut(&id) else {
            return Task::none();
        };
        match event {
            Event::Focus => return window::gain_focus(id),
            Event::Close => return self.close_os_badge_manager(id).unwrap_or_else(Task::none),
            Event::Dismiss if matches!(dialog.mode, Mode::List) => {
                return self.close_os_badge_manager(id).unwrap_or_else(Task::none);
            }
            Event::Loaded(result) if dialog.catalog_state == CatalogState::Loading => {
                if let Some(manager) = self.connection_managers.get_mut(&dialog.owner) {
                    let latest = manager.window.custom_badges();
                    let result = if Arc::ptr_eq(&dialog.catalog, &latest) {
                        result
                    } else {
                        // A peer saved after this read started.
                        Ok(latest)
                    };
                    if let Some(catalog) = dialog.finish_load(result) {
                        manager.window.replace_custom_badges(catalog);
                    }
                } else {
                    dialog.finish_load(result);
                }
            }
            Event::JavaHintsLoaded(result) => match result {
                Ok(hints) => dialog.java_hints = hints,
                Err(error) => {
                    dialog.java_problem =
                        Some(format!("Could not load imported OS symbols ({error})."));
                }
            },
            Event::Saved(generation, result)
                if dialog.writing && generation == dialog.generation =>
            {
                if let Some(catalog) = dialog.finish_save(result) {
                    for manager in self.connection_managers.values_mut() {
                        manager.window.replace_custom_badges(Arc::clone(&catalog));
                    }
                    for (&peer, dialog) in &mut self.os_badge_manager.dialogs {
                        if peer != id
                            && dialog.catalog_state == CatalogState::Ready
                            && matches!(dialog.mode, Mode::List)
                        {
                            dialog.catalog = Arc::clone(&catalog);
                            if dialog.selected().is_none() {
                                dialog.selected = None;
                            }
                        }
                    }
                }
            }
            Event::SaveName | Event::ConfirmDelete if another_save => {
                dialog.problem =
                    Some("Another OS symbols window is saving. Try again shortly.".into());
            }
            event => return dialog.handle(event),
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manager_close_respects_its_symbols_dialog_and_the_native_menu_targets_the_dialog() {
        use crate::connection_window::ConnectionWindow;
        use crate::workspace::profile_tools::ConnectionManager;

        let mut workspace = Workspace::default();
        let (main, _) = workspace.open_window(false);
        let owner = window::Id::unique();
        let mut nonce = [0; 8];
        getrandom::fill(&mut nonce).unwrap();
        let path = std::env::temp_dir()
            .join(format!(
                "kortty-os-symbols-modal-{:016x}",
                u64::from_ne_bytes(nonce)
            ))
            .join("connections.json");
        workspace.connection_managers.insert(
            owner,
            ConnectionManager::new(main, ConnectionWindow::open(path).unwrap()),
        );
        let _ = workspace.show_os_badge_manager(owner);
        let id = workspace.os_badge_manager_for_owner(owner).unwrap();
        assert_eq!(workspace.owner_dialog(owner).map(|(id, _)| id), Some(id));
        assert_eq!(workspace.placed_dialog_owner(id), Some(owner));
        assert_eq!(workspace.owner_dialog(main).map(|(id, _)| id), Some(id));

        let _ = workspace.close_window(owner);
        assert!(workspace.connection_managers.contains_key(&owner));
        assert_eq!(workspace.os_badge_manager_for_owner(owner), Some(id));

        #[cfg(target_os = "macos")]
        {
            let _ = workspace.update(Message::Window(id, window::Event::Focused));
            let _ = workspace.native_menu(crate::workspace::chrome::Action::CloseWindow as u16);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = workspace.close_window(id);

        assert!(workspace.os_badge_manager_for_owner(owner).is_none());
        assert!(workspace.connection_managers.contains_key(&owner));
        assert!(workspace.windows.contains_key(&main));
    }

    #[test]
    fn empty_symbol_catalog_fills_the_normal_and_compact_list() {
        use iced::advanced::{Layout, layout, widget::Tree};
        use iced::{Font, Renderer};

        let catalog = Arc::new(Catalog::empty(Path::new("unused-in-memory-catalog")));
        let mut dialog = Dialog::new(window::Id::unique(), window::Id::unique(), catalog);
        dialog.catalog_state = CatalogState::Ready;
        let renderer = Renderer::new(Font::DEFAULT, 13.0.into());
        for size in [Size::new(574.0, 458.0), Size::new(360.0, 300.0)] {
            let mut view = dialog.view();
            let mut tree = Tree::new(view.as_widget());
            let node = view.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &layout::Limits::new(Size::ZERO, size),
            );
            let column = Layout::new(&node).children().next().unwrap();
            let body = column.children().nth(2).unwrap();
            let list = body.children().next().unwrap().children().next().unwrap();
            let footer = column.children().last().unwrap();
            assert!(
                list.bounds().width >= size.width - 30.0,
                "{:?}",
                list.bounds()
            );
            assert!(list.bounds().height >= 64.0, "{:?}", list.bounds());
            assert!(footer.bounds().y + footer.bounds().height <= size.height);
        }
    }

    #[test]
    fn cancelled_file_picker_ignores_its_late_listing() {
        let id = window::Id::unique();
        let catalog = Arc::new(Catalog::empty(Path::new("unused-in-memory-catalog")));
        let mut dialog = Dialog::new(id, window::Id::unique(), catalog);
        dialog.catalog_state = CatalogState::Ready;
        // Test double: the task is never run and its completion is injected below.
        let _ = dialog.browse(PathBuf::new(), String::new(), ImageTarget::Add(None));
        let old_generation = dialog.generation;
        let _ = dialog.handle(Event::Dismiss);
        assert!(matches!(dialog.mode, Mode::List));

        let _ = dialog.browse(PathBuf::new(), String::new(), ImageTarget::Add(None));
        let _ = dialog.handle(Event::Listed(old_generation, Err("old response".into())));
        assert!(dialog.problem.is_none());
        assert!(matches!(
            dialog.mode,
            Mode::Browse(Browser { loading: true, .. })
        ));
    }

    #[test]
    fn imported_symbol_opens_a_blank_picker_and_prefills_its_name_after_selection() {
        let id = window::Id::unique();
        let catalog = Arc::new(Catalog::empty(Path::new("unused-in-memory-catalog")));
        let mut dialog = Dialog::new(id, window::Id::unique(), catalog);
        dialog.catalog_state = CatalogState::Ready;
        let hint = JavaBadgeHint {
            reference: "custom:aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee".into(),
            name: Some("Imported router".into()),
            file: Some("previous-machine.png".into()),
        };
        let _ = dialog.handle(Event::AdoptJava(hint.clone()));
        assert!(matches!(dialog.mode, Mode::List));
        dialog.java_hints.insert(hint.clone());
        let _ = dialog.handle(Event::AdoptJava(hint.clone()));
        let Mode::Browse(browser) = &dialog.mode else {
            panic!("expected an image picker for the pending definition");
        };
        assert!(browser.path.is_empty());
        assert!(matches!(&browser.target, ImageTarget::Add(Some(origin)) if origin == &hint));
        let _ = dialog.browse_path(PathBuf::from("next-folder"));
        let chosen = PathBuf::from("user-selected.png");
        let _ = dialog.choose_image(chosen.clone());
        let Mode::Name {
            target: Target::Add {
                source,
                java_origin,
            },
            value,
        } = &dialog.mode
        else {
            panic!("expected to confirm the local image and name");
        };
        assert_eq!(source, &chosen);
        assert_eq!(java_origin.as_ref(), Some(&hint));
        assert_eq!(value, "Imported router");
        let _ = dialog.handle(Event::Dismiss);
        assert!(matches!(dialog.mode, Mode::List));
        assert_eq!(dialog.pending_java().next(), Some(&hint));
    }
}
