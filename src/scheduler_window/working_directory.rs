use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;

use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::{
    Id, button, column, container, mouse_area, row, rule, scrollable, space, text, text_input,
};
use iced::{Alignment, Element, Length, Task};

use crate::job_executor::{self, Credentials};
use crate::sftp_window::worker::{Operation, Reply, Worker};
use crate::sftp_window::{Directory, EntryKind, EntryName, Location};
use crate::workspace::dialog_design::{
    self,
    keyboard_table::{self, TableKey},
};

use super::{
    DirectoryField, MAX_WORKING_DIRECTORY_BYTES, Message as Scheduler, remote::windows_drive_root,
};

const PAGE_SIZE: usize = 160;

#[derive(Clone)]
pub enum Message {
    Opened(u64, OpenResult),
    Listed(u64, ListResult),
    Path(String),
    List(String),
    Select(usize),
    OpenChild(usize),
    Open,
    Refresh,
    MoveSelection(isize),
    Page(bool),
    Traverse(bool),
    Choose,
    Cancel,
}

#[derive(Clone)]
pub struct OpenResult(Result<Arc<Worker>, String>);

#[derive(Clone)]
pub struct ListResult(Result<Arc<Directory>, String>);

pub(super) struct Browser {
    pub(super) field: DirectoryField,
    generation: u64,
    cancelled: Arc<AtomicBool>,
    worker: Option<Arc<Worker>>,
    directory: Option<Arc<Directory>>,
    target: String,
    path: String,
    busy: bool,
    offset: usize,
    selected: Option<usize>,
    error: Option<String>,
    scope: Id,
    path_input: Id,
    scroll: Id,
}

impl Browser {
    pub(super) fn open(
        field: DirectoryField,
        target: String,
        path: String,
        credentials: Credentials,
    ) -> (Self, Task<Scheduler>) {
        let generation = generation();
        let cancelled = Arc::new(AtomicBool::new(false));
        let cancel = Arc::clone(&cancelled);
        let (report, result) = async_channel::bounded(1);
        let started = thread::Builder::new()
            .name("kortty-job-directory".into())
            .spawn(move || {
                let worker = job_executor::open_directory_browser(
                    credentials,
                    || cancel.load(Ordering::Acquire),
                    crate::ssh_connection::trust_store,
                )
                .map(Arc::new)
                .map_err(str::to_owned);
                let _ = report.try_send(worker);
            });
        let browser = Self {
            field,
            generation,
            cancelled,
            worker: None,
            directory: None,
            target,
            path,
            busy: true,
            offset: 0,
            selected: None,
            error: None,
            scope: Id::unique(),
            path_input: Id::unique(),
            scroll: Id::unique(),
        };
        let task = Task::future(async move {
            let worker = match started {
                Ok(_) => result.recv().await.unwrap_or_else(|_| {
                    Err("The remote directory worker ended without a result.".into())
                }),
                Err(_) => Err("Could not start the remote directory worker.".into()),
            };
            Scheduler::DirectoryBrowser(Message::Opened(generation, OpenResult(worker)))
        });
        (browser, task)
    }

    pub(super) fn update(&mut self, message: Message) -> Task<Scheduler> {
        match message {
            Message::Opened(generation, OpenResult(worker)) if generation == self.generation => {
                self.busy = false;
                match worker {
                    Ok(worker) => {
                        self.worker = Some(worker);
                        return self.list(self.path.clone());
                    }
                    Err(error) => self.error = Some(error),
                }
            }
            Message::Listed(generation, ListResult(listing)) if generation == self.generation => {
                self.busy = false;
                match listing {
                    Ok(directory) => match usable_path(&directory.path) {
                        Some(path) => {
                            self.path = path.to_owned();
                            self.directory = Some(directory);
                            self.offset = 0;
                            self.selected = None;
                            self.error = None;
                            return self.focus_path();
                        }
                        None => self.error = Some("The server returned an unusable path.".into()),
                    },
                    Err(error) => self.error = Some(error),
                }
            }
            Message::Path(path) if !self.busy && path.len() <= MAX_WORKING_DIRECTORY_BYTES => {
                self.path = path;
            }
            Message::List(path) if !self.busy => return self.list(path),
            Message::Select(index) if !self.busy && self.visible_child(index).is_some() => {
                self.selected = Some(index);
                return self.focus_row(index);
            }
            Message::MoveSelection(index) if !self.busy => {
                return self.select_visible_row(index);
            }
            Message::OpenChild(index) if !self.busy => {
                if let Some(path) = self.visible_child(index) {
                    return self.list(path);
                }
            }
            Message::Open if !self.busy => {
                if self.canonical_path() != Some(self.path.as_str()) {
                    return self.list(self.path.clone());
                }
                if let Some(path) = self.selected.and_then(|index| self.visible_child(index)) {
                    return self.list(path);
                }
            }
            Message::Refresh if !self.busy => {
                return self.list(self.canonical_path().unwrap_or(&self.path).to_owned());
            }
            Message::Page(next) if !self.busy => {
                if next {
                    if self.children().count() > self.offset + PAGE_SIZE {
                        self.offset += PAGE_SIZE;
                    }
                } else {
                    self.offset = self.offset.saturating_sub(PAGE_SIZE);
                }
                self.selected = None;
            }
            Message::Traverse(backwards) => return self.traverse(backwards),
            _ => {}
        }
        Task::none()
    }

    fn list(&mut self, path: String) -> Task<Scheduler> {
        if path.trim().is_empty()
            || path.len() > MAX_WORKING_DIRECTORY_BYTES
            || path.chars().any(char::is_control)
        {
            self.error = Some(
                "Enter a remote directory of at most 4 KiB without control characters.".into(),
            );
            return Task::none();
        }
        let Some(worker) = &self.worker else {
            return Task::none();
        };
        let result = worker.submit(Operation::Browse(Location::Remote(path.into_bytes())));
        let Ok(result) = result else {
            self.error = Some("The SFTP directory browser is no longer available.".into());
            return Task::none();
        };
        self.busy = true;
        self.error = None;
        let generation = generation();
        self.generation = generation;
        Task::future(async move {
            let listed = match result.recv().await {
                Ok(Ok(reply)) => match reply.as_ref() {
                    Reply::Listed(directory) => Ok(Arc::clone(directory)),
                    _ => Err("Unexpected response from the SFTP directory browser.".into()),
                },
                Ok(Err(error)) => Err(error.message),
                Err(_) => Err("The SFTP directory browser closed.".into()),
            };
            Scheduler::DirectoryBrowser(Message::Listed(generation, ListResult(listed)))
        })
    }

    pub(super) fn selected_path(&self) -> Option<&str> {
        let canonical = self.canonical_path()?;
        (!self.busy && self.error.is_none() && self.path == canonical).then_some(canonical)
    }

    fn canonical_path(&self) -> Option<&str> {
        usable_path(&self.directory.as_ref()?.path)
    }

    fn visible_child(&self, index: usize) -> Option<String> {
        if !(self.offset..self.offset + PAGE_SIZE).contains(&index) {
            return None;
        }
        let (_, parent, name) = self.children().nth(index)?;
        Some(format!("{parent}/{name}"))
    }

    fn row_id(&self, index: usize) -> Id {
        Id::from(format!("{:?}/directory/{index}", self.scope))
    }

    fn focus_path(&self) -> Task<Scheduler> {
        self.focus(self.path_input.clone())
    }

    fn focus_row(&self, index: usize) -> Task<Scheduler> {
        let id = self.row_id(index);
        self.focus(id.clone())
            .chain(dialog_design::scroll::reveal_row(self.scroll.clone(), id))
    }

    fn focus(&self, id: Id) -> Task<Scheduler> {
        use iced::advanced::widget::operation::{focusable, scope};
        iced_runtime::task::effect(iced_runtime::Action::widget(scope(
            self.scope.clone(),
            focusable::focus(id),
        )))
    }

    fn select_visible_row(&mut self, index: isize) -> Task<Scheduler> {
        let end = self.children().count().min(self.offset + PAGE_SIZE);
        if self.offset >= end {
            return Task::none();
        }
        let index = index.clamp(self.offset as isize, end as isize - 1) as usize;
        self.selected = Some(index);
        self.focus_row(index)
    }

    fn traverse(&self, backwards: bool) -> Task<Scheduler> {
        use iced::advanced::widget::operation::{focusable, scope};
        let step = if backwards {
            iced_runtime::Action::widget(scope(self.scope.clone(), focusable::focus_previous()))
        } else {
            iced_runtime::Action::widget(scope(self.scope.clone(), focusable::focus_next()))
        };
        iced_runtime::task::effect(step).chain(dialog_design::scroll::reveal_focused(
            self.scope.clone(),
            self.scroll.clone(),
        ))
    }

    fn children(&self) -> impl Iterator<Item = (&str, &str, &str)> {
        self.directory.iter().flat_map(|directory| {
            let parent = usable_path(&directory.path).map(|path| path.trim_end_matches('/'));
            directory.entries.iter().filter_map(move |entry| {
                if entry.kind != EntryKind::Directory {
                    return None;
                }
                let EntryName::Remote(name) = &entry.name else {
                    return None;
                };
                let parent = parent?;
                let name = std::str::from_utf8(name).ok()?;
                (parent.len() + 1 + name.len() <= MAX_WORKING_DIRECTORY_BYTES
                    && !matches!(name, "" | "." | "..")
                    && !name.contains('/')
                    && !name.chars().any(char::is_control))
                .then_some((entry.display.as_str(), parent, name))
            })
        })
    }

    pub(super) fn view(&self) -> Element<'_, Message> {
        let browse = !self.busy && self.worker.is_some();
        let path = self.path.clone();
        let mut field = text_input("Remote directory", &self.path)
            .id(self.path_input.clone())
            .style(dialog_design::form_input);
        if browse {
            field = field.on_input(Message::Path).on_submit(Message::List(path));
        }
        let up = self.canonical_path().and_then(parent_path);
        let children = self.children().count();
        let open = self.canonical_path() != Some(self.path.as_str()) || self.selected.is_some();
        let mut entries = column![].spacing(1);
        for (index, (label, _, _)) in self
            .children()
            .enumerate()
            .skip(self.offset)
            .take(PAGE_SIZE)
        {
            let selected = self.selected == Some(index);
            let content = container(text(label).wrapping(text::Wrapping::Glyph))
                .width(Length::Fill)
                .padding([6, 8])
                .style(move |theme| dialog_design::table_row(theme, selected, false));
            let mut row = mouse_area(content);
            if browse {
                row = row
                    .on_press(Message::Select(index))
                    .on_double_click(Message::OpenChild(index));
            }
            let row = keyboard_table::control_with_id_enabled(
                row.into(),
                self.row_id(index),
                browse,
                move |key, modifiers, repeat| {
                    if !modifiers.is_empty() {
                        return TableKey::Ignored;
                    }
                    let index = index as isize;
                    let event = match key {
                        Key::Named(Named::ArrowUp) => Message::MoveSelection(index - 1),
                        Key::Named(Named::ArrowDown) => Message::MoveSelection(index + 1),
                        Key::Named(Named::Home) => Message::MoveSelection(0),
                        Key::Named(Named::End) => Message::MoveSelection(isize::MAX),
                        Key::Named(Named::Space) => Message::Select(index as usize),
                        Key::Named(Named::Enter) => Message::OpenChild(index as usize),
                        _ => return TableKey::Ignored,
                    };
                    TableKey::Handled(
                        (!repeat || matches!(event, Message::MoveSelection(_))).then_some(event),
                    )
                },
            );
            entries = entries.push(row);
        }
        let action = |label, message: Option<Message>, primary| {
            let button = button(label).on_press_maybe(message.clone());
            let button = if primary {
                button
            } else {
                button.style(dialog_design::secondary_button)
            };
            keyboard_table::action(button.into(), message, true)
        };
        let status = if self.busy {
            "Loading remote directories…"
        } else if let Some(error) = &self.error {
            error
        } else if children == 0 {
            "No subdirectories"
        } else {
            ""
        };
        let view = column![
            text("Browse directories on the selected server.").size(14),
            text(&self.target).size(13).style(text::secondary),
            rule::horizontal(1),
            row![text("Path"), field]
                .spacing(8)
                .align_y(Alignment::Center),
            scrollable(entries)
                .id(self.scroll.clone())
                .height(Length::Fill)
                .width(Length::Fill),
            row![
                action(
                    "Up",
                    up.filter(|_| browse).map(|path| Message::List(path.into())),
                    false
                ),
                action("Open", (browse && open).then_some(Message::Open), false),
                action("Refresh", browse.then_some(Message::Refresh), false),
                space::horizontal(),
                (children > PAGE_SIZE).then(|| row![
                    action(
                        "Previous",
                        (browse && self.offset > 0).then_some(Message::Page(false)),
                        false
                    ),
                    action(
                        "Next",
                        (browse && children > self.offset + PAGE_SIZE)
                            .then_some(Message::Page(true)),
                        false
                    ),
                ]
                .spacing(8)),
            ]
            .spacing(8),
            text(status).wrapping(text::Wrapping::Glyph).size(13),
            rule::horizontal(1),
            row![
                space::horizontal(),
                action("Cancel", Some(Message::Cancel), false),
                action(
                    "Select",
                    self.selected_path().map(|_| Message::Choose),
                    true
                ),
            ]
            .spacing(8),
        ]
        .padding(12)
        .spacing(8)
        .height(Length::Fill);
        dialog_design::on_key_press(
            container(view).id(self.scope.clone()).into(),
            |key, modifiers| match key {
                Key::Named(Named::Escape) => Some(Message::Cancel),
                Key::Named(Named::Tab) if (modifiers - Modifiers::SHIFT).is_empty() => {
                    Some(Message::Traverse(modifiers.shift()))
                }
                _ => None,
            },
        )
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}

fn generation() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

fn usable_path(location: &Location) -> Option<&str> {
    let Location::Remote(path) = location else {
        return None;
    };
    let path = std::str::from_utf8(path).ok()?;
    (path.starts_with('/')
        && path.len() <= MAX_WORKING_DIRECTORY_BYTES
        && !path.chars().any(char::is_control))
    .then_some(path)
}

pub(super) fn parent_path(path: &str) -> Option<&str> {
    let trimmed = path.trim_end_matches('/');
    let index = trimmed.rfind('/')?;
    if let Some(drive) = windows_drive_root(path)
        && trimmed.len() >= drive.len()
    {
        return Some(&path[..index.max(drive.len())]);
    }
    Some(&path[..index.max(1)])
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::{
        ConnectionChoice, ConnectionRef, Field, Page, RemoteAction, SchedulerView, Source,
    };
    use super::*;
    use crate::ssh_dialog::LoginTarget;
    use kortty_jobs::JobId;

    fn pending_browser(field: DirectoryField, worker: Option<Arc<Worker>>) -> Browser {
        Browser {
            field,
            generation: 9,
            cancelled: Arc::new(AtomicBool::new(false)),
            worker,
            directory: None,
            target: "fixture".into(),
            path: ".".into(),
            busy: true,
            offset: 0,
            selected: None,
            error: None,
            scope: Id::unique(),
            path_input: Id::unique(),
            scroll: Id::unique(),
        }
    }

    pub(crate) fn stage_directory_listing(
        view: &mut SchedulerView,
        field: DirectoryField,
        path: &str,
    ) {
        let mut browser = pending_browser(field, None);
        let listing = Directory::sorted(Location::Remote(path.as_bytes().to_vec()), Vec::new());
        let _ = browser.update(Message::Listed(
            browser.generation,
            ListResult(Ok(Arc::new(listing))),
        ));
        view.directory_browser = Some(browser);
    }

    #[test]
    fn directory_browser_only_selects_the_current_listed_path() {
        let mut browser = pending_browser(DirectoryField::WorkingDirectory, None);
        let response = |path: Vec<u8>| {
            ListResult(Ok(Arc::new(Directory::sorted(
                Location::Remote(path),
                Vec::new(),
            ))))
        };
        let _ = browser.update(Message::Listed(8, response(b"/stale".to_vec())));
        assert_eq!(browser.selected_path(), None);
        let _ = browser.update(Message::Listed(9, response(b"/invalid\x1b".to_vec())));
        assert_eq!(browser.selected_path(), None);
        let _ = browser.update(Message::Listed(9, response(b"/verified dir".to_vec())));
        assert_eq!(browser.selected_path(), Some("/verified dir"));
        let _ = browser.update(Message::Listed(9, ListResult(Err("Listing failed".into()))));
        assert_eq!(browser.selected_path(), None);
        let _ = browser.update(Message::Path("/unverified".into()));
        assert_eq!(browser.selected_path(), None);
        let cancel = Arc::clone(&browser.cancelled);
        drop(browser);
        assert!(cancel.load(Ordering::Acquire));
    }

    #[test]
    fn directory_browser_navigates_from_windows_drive_roots() {
        assert_eq!(parent_path("/C:/child"), Some("/C:/"));
        assert_eq!(parent_path("/d:/child/grandchild"), Some("/d:/child"));
        assert_eq!(parent_path("/D:/"), Some("/"));
        assert_eq!(parent_path("/"), None);
    }

    fn accept_listing(
        view: &mut SchedulerView,
        field: DirectoryField,
        directory: Arc<Directory>,
        worker: Option<Arc<Worker>>,
    ) {
        let mut browser = pending_browser(field, worker);
        let _ = browser.update(Message::Listed(
            browser.generation,
            ListResult(Ok(directory)),
        ));
        view.directory_browser = Some(browser);
        let _ = view.update_directory_browser(Message::Choose);
        assert!(!view.browsing_directory());
    }

    #[test]
    fn scheduler_directory_browser_routes_action_paths_and_rechecks_delete_confirmation() {
        let mut view = SchedulerView {
            page: Page::Action,
            ..SchedulerView::default()
        };
        view.draft.select_connection(ConnectionChoice::Saved {
            reference: ConnectionRef {
                teamwork: None,
                temporary_keys: None,
                id: 1,
                target: LoginTarget {
                    host: "test.example".into(),
                    port: 22,
                    username: "operator".into(),
                },
                jump: None,
            },
            name: "Test connection".into(),
        });
        view.draft.select_source(Source::RemoteRename);
        view.draft.set(Field::Name, "Scheduled rename".into());
        view.draft.set(Field::RemotePath, "/previous/source".into());
        view.draft
            .set(Field::RemoteDestination, "/previous/new".into());
        assert!(
            view.directory_browser_target(DirectoryField::WorkingDirectory)
                .is_none()
        );
        assert_eq!(
            view.directory_browser_target(DirectoryField::RemotePath)
                .unwrap()
                .1,
            "/previous"
        );
        assert_eq!(
            view.directory_browser_target(DirectoryField::RemoteDestination)
                .unwrap()
                .1,
            "/previous"
        );

        let directory = |path: &str| {
            Arc::new(Directory::sorted(
                Location::Remote(path.as_bytes().to_vec()),
                Vec::new(),
            ))
        };
        accept_listing(
            &mut view,
            DirectoryField::RemotePath,
            directory("/chosen/source folder"),
            None,
        );
        accept_listing(
            &mut view,
            DirectoryField::RemoteDestination,
            directory("/different/destination folder"),
            None,
        );
        assert!(view.dirty());
        let id = JobId::new("browser-fixture").unwrap();
        let job = view.draft.build(id.clone()).unwrap();
        let RemoteAction::Rename { from, to } = job.action().remote_action().unwrap() else {
            panic!("expected the configured SFTP rename");
        };
        assert_eq!(from.as_str(), "/chosen/source folder");
        assert_eq!(to.as_str(), "/different/destination folder");

        view.draft.select_source(Source::RemoteDelete);
        assert!(
            view.directory_browser_target(DirectoryField::RemoteDestination)
                .is_none()
        );
        view.draft.set(
            Field::RemoteDeleteConfirmation,
            "/chosen/source folder".into(),
        );
        assert!(view.draft.build(id.clone()).is_ok());
        accept_listing(
            &mut view,
            DirectoryField::RemotePath,
            directory("/chosen/other folder"),
            None,
        );
        assert!(
            matches!(view.draft.build(id), Err(error) if error.contains("Repeat the exact remote path"))
        );
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "requires the disposable Win32 OpenSSH SFTP fixture"]
    fn windows_openssh_scheduler_browser_selects_a_pinned_remote_directory() {
        use std::fs;
        use std::net::SocketAddr;
        use std::path::PathBuf;
        use std::time::{Duration, Instant};

        use iced::widget::text_editor;
        use kortty_ssh::{Endpoint, HostKey, TrustStore};

        use crate::connection_store::{Auth, Connection, SavedLogin};

        let required =
            |key| std::env::var(key).unwrap_or_else(|_| panic!("set {key} for the fixture"));
        let fixture = PathBuf::from(required("KORTTY_WINDOWS_RELAY_FIXTURE"));
        let address: SocketAddr = required("KORTTY_WINDOWS_RELAY_ADDRESS").parse().unwrap();
        assert!(address.ip().is_loopback());
        let profile = Connection {
            id: 1,
            name: "Scheduler browse fixture".into(),
            tag: String::new(),
            login: SavedLogin {
                preferences: Default::default(),
                endpoint: LoginTarget {
                    host: address.ip().to_string(),
                    port: address.port(),
                    username: required("KORTTY_WINDOWS_RELAY_USER"),
                },
                auth: Auth::KeyFile {
                    path: fixture.join("client"),
                    passphrase: None,
                },
                keyboard_interactive: false,
            },
            jump: None,
            emulation: "xterm".into(),
            tunnels: Vec::new(),
            incognito: false,
            isolation: Default::default(),
            inherit_isolation: false,
            startup: Default::default(),
            logging: Default::default(),
            terminal_effect: None,
            command_timestamps: None,
            tab_color: None,
            paste_warning: None,
            window_geometry: None,
            terminal: Default::default(),
        };
        let reference = ConnectionRef::from(&profile);
        let credentials = || {
            Credentials::resolve_directory_browser(
                &reference,
                &profile,
                &crate::clipboard_policy::ServerAccess::default(),
                |_, _, _| panic!("fixture key has no passphrase"),
            )
            .unwrap()
        };
        let trust = |name| {
            let endpoint = Endpoint::new(&address.ip().to_string(), address.port()).unwrap();
            let key = fs::read_to_string(fixture.join(name)).unwrap();
            Ok(
                TrustStore::from_pins(vec![(endpoint, HostKey::from_openssh(key.trim()).unwrap())])
                    .unwrap(),
            )
        };
        assert!(matches!(
            job_executor::open_directory_browser(credentials(), || false, || trust("rotated.pub")),
            Err("SSH host key has changed")
        ));

        let directory = fixture.join("scheduler's browser fixture");
        fs::create_dir_all(directory.join("nested")).unwrap();
        let input = directory.to_str().unwrap().replace('\\', "/");
        let worker = Arc::new(
            job_executor::open_directory_browser(credentials(), || false, || trust("host.pub"))
                .unwrap(),
        );
        let browse = |input: &str| {
            let result = worker
                .submit(Operation::Browse(Location::Remote(
                    input.as_bytes().to_vec(),
                )))
                .unwrap();
            let deadline = Instant::now() + Duration::from_secs(8);
            let listing = loop {
                match result.try_recv() {
                    Ok(result) => break result.unwrap(),
                    Err(async_channel::TryRecvError::Empty) if Instant::now() < deadline => {
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(error) => {
                        panic!("could not receive the scheduler browser listing: {error}")
                    }
                }
            };
            let Reply::Listed(directory) = listing.as_ref() else {
                panic!("unexpected scheduler directory result");
            };
            Arc::clone(directory)
        };
        let directory = browse(&input);
        let expected = usable_path(&directory.path).unwrap();
        assert!(expected.ends_with("/scheduler's browser fixture"));
        assert!(directory.entries.iter().any(|entry| {
            entry.kind == EntryKind::Directory
                && matches!(&entry.name, EntryName::Remote(name) if name == b"nested")
        }));

        let mut view = SchedulerView::default();
        view.draft.select_connection(ConnectionChoice::Saved {
            reference,
            name: profile.name,
        });
        view.draft.set(Field::Name, "Browser fixture".into());
        view.draft
            .edit_command(text_editor::Action::Edit(text_editor::Edit::Paste(
                Arc::new("true".into()),
            )));
        accept_listing(
            &mut view,
            DirectoryField::WorkingDirectory,
            Arc::clone(&directory),
            Some(Arc::clone(&worker)),
        );
        let job = view
            .draft
            .build(JobId::new("browser-fixture").unwrap())
            .unwrap();
        assert_eq!(job.action().working_directory.as_deref(), Some(expected));

        view.page = Page::Action;
        view.draft.select_source(Source::RemoteRename);
        let nested = format!("{expected}/nested");
        view.draft
            .set(Field::RemotePath, format!("{nested}/old file"));
        view.draft
            .set(Field::RemoteDestination, format!("{expected}/new file"));
        let source = browse(
            view.directory_browser_target(DirectoryField::RemotePath)
                .unwrap()
                .1,
        );
        assert_eq!(usable_path(&source.path), Some(nested.as_str()));
        accept_listing(
            &mut view,
            DirectoryField::RemotePath,
            source,
            Some(Arc::clone(&worker)),
        );
        assert_eq!(
            view.directory_browser_target(DirectoryField::RemotePath)
                .unwrap()
                .1,
            expected
        );
        assert_eq!(
            view.directory_browser_target(DirectoryField::RemoteDestination)
                .unwrap()
                .1,
            expected
        );

        let destination = browse(
            view.directory_browser_target(DirectoryField::RemoteDestination)
                .unwrap()
                .1,
        );
        assert_eq!(usable_path(&destination.path), Some(expected));
        let parent = parent_path(expected).unwrap();
        accept_listing(
            &mut view,
            DirectoryField::RemoteDestination,
            destination,
            Some(Arc::clone(&worker)),
        );
        assert_eq!(
            view.directory_browser_target(DirectoryField::RemotePath)
                .unwrap()
                .1,
            expected
        );
        assert_eq!(
            view.directory_browser_target(DirectoryField::RemoteDestination)
                .unwrap()
                .1,
            parent
        );
    }
}
