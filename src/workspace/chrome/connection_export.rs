//! Native Connections export, with a reviewed destination and optional protection.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use iced::widget::{
    button, checkbox, column, container, pick_list, radio, row, rule, scrollable, space, text,
    text_input,
};
use iced::{Element, Length, Size, Task, window};
use kortty_vault::Secret;

use crate::connection_export::{
    Entry, Format, LocalEntry, Options, SerialEntry, TelnetEntry, encode_profiles,
    java_local_profile,
    protection::{self, Protection},
};
use crate::connection_store::Store;
use crate::profile;
use crate::snippets::recipients::Choice;
use crate::terminal_theme::Themes;
use crate::workspace::dialog_design;
use crate::workspace::dialog_placement::Kind;
use crate::workspace::journal_access::export_dialog::browser::{
    Browser, Event as FileEvent, ReviewedSelection,
};

use super::{Message, Workspace, WorkspaceMessage as Desktop, wrap};

const TITLE: &str = "Export Connections";
const MAX_PASSWORD_BYTES: usize = 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Encryption {
    #[default]
    None,
    Password,
    OpenPgp,
}

#[derive(Clone)]
pub struct PasswordInput(Secret);

impl std::fmt::Debug for PasswordInput {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("PasswordInput([redacted])")
    }
}

#[derive(Clone, Debug)]
pub enum Event {
    Focus,
    Close,
    Format(Format),
    Select(u64, bool),
    Folder(String, bool),
    All(bool),
    ByTags(bool),
    Tag(String, bool),
    IncludeUsername(bool),
    IncludeTunnels(bool),
    IncludeJumpServer(bool),
    Encryption(Encryption),
    Password(PasswordInput),
    ConfirmPassword(PasswordInput),
    Recipient(Choice),
    Choose,
    File(u64, FileEvent),
    Reviewed(u64, Result<Arc<Review>, String>),
    Replace(u64, bool),
    Written(u64, Result<Arc<Receipt>, String>),
}

#[derive(Debug)]
pub struct Review(ReviewedSelection);

#[derive(Debug)]
pub struct Receipt {
    path: PathBuf,
    count: usize,
    warning: Option<String>,
}

pub(super) struct Dialog {
    id: window::Id,
    owner: window::Id,
    store: Arc<Store>,
    selected: BTreeSet<u64>,
    manager: Option<ManagerSelection>,
    options: Options,
    format: Format,
    encryption: Encryption,
    password: Secret,
    confirm: Secret,
    recipients: Vec<Choice>,
    recipient: Option<Choice>,
    destination: Option<Destination>,
    receipt: Option<Arc<Receipt>>,
    attempt: u64,
}

struct ManagerSelection {
    tags: Vec<String>,
    by_tags: bool,
    selected_tags: BTreeSet<String>,
}

impl ManagerSelection {
    fn new(store: &Store) -> Self {
        let mut tags = store
            .connections()
            .iter()
            .map(|entry| entry.tag.as_str())
            .chain(
                store
                    .serial_profiles()
                    .iter()
                    .map(|entry| entry.tag.as_str()),
            )
            .filter(|tag| !tag.is_empty())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        tags.sort_by_cached_key(|tag| tag.to_lowercase());
        Self {
            tags,
            by_tags: false,
            selected_tags: BTreeSet::new(),
        }
    }
}

struct Destination {
    browser: Browser,
    phase: Phase,
}

enum Phase {
    Choose,
    Review,
    Confirm(Arc<Review>),
    Write,
}

impl Dialog {
    fn local_selection(&self) -> (usize, usize) {
        let selection = self.selection();
        self.store
            .local_profiles()
            .iter()
            .filter(|entry| selection.contains(&entry.id))
            .fold((0, 0), |(count, rust_only), entry| {
                (
                    count + 1,
                    rust_only + usize::from(!java_local_profile(entry)),
                )
            })
    }

    fn selection(&self) -> Cow<'_, BTreeSet<u64>> {
        match &self.manager {
            Some(manager) if manager.by_tags => Cow::Owned(
                self.store
                    .connections()
                    .iter()
                    .filter(|entry| manager.selected_tags.contains(&entry.tag))
                    .map(|entry| entry.id)
                    .chain(
                        self.store
                            .serial_profiles()
                            .iter()
                            .filter(|entry| manager.selected_tags.contains(&entry.tag))
                            .map(|entry| entry.id),
                    )
                    .collect(),
            ),
            _ => Cow::Borrowed(&self.selected),
        }
    }

    fn can_choose(&self) -> bool {
        !self.selection().is_empty()
            && (self.format == Format::Kortty
                || (self.local_selection().0 == 0 && !self.serial_selected()))
            && (self.format != Format::Mtputty
                || !self
                    .selection()
                    .iter()
                    .any(|id| self.store.telnet(*id).is_some()))
            && match self.encryption {
                Encryption::None => true,
                Encryption::Password => !self.password.is_empty() && self.password == self.confirm,
                Encryption::OpenPgp => self.recipient.is_some(),
            }
    }

    fn serial_selected(&self) -> bool {
        self.selection()
            .iter()
            .any(|id| self.store.serial(*id).is_some())
    }

    fn busy(&self) -> bool {
        self.destination
            .as_ref()
            .is_some_and(|destination| matches!(destination.phase, Phase::Review | Phase::Write))
    }

    fn clear_password(&mut self) {
        self.password = Secret::default();
        self.confirm = Secret::default();
    }

    fn view(&self) -> Element<'_, Event> {
        if let Some(receipt) = &self.receipt {
            let noun = if receipt.count == 1 {
                "connection"
            } else {
                "connections"
            };
            return column![
                text(TITLE).size(20),
                text(format!(
                    "{} {noun} exported to {}",
                    receipt.count,
                    receipt.path.display()
                )),
                receipt
                    .warning
                    .as_deref()
                    .map(|warning| text(warning).size(13)),
                space::vertical(),
                row![space::horizontal(), button("Close").on_press(Event::Close)],
            ]
            .padding(16)
            .spacing(12)
            .height(Length::Fill)
            .into();
        }
        if let Some(destination) = &self.destination {
            let attempt = self.attempt;
            return match &destination.phase {
                Phase::Choose => destination
                    .browser
                    .view_with_title(TITLE)
                    .map(move |action| Event::File(attempt, action)),
                Phase::Review => container(text("Checking destination…")).padding(16).into(),
                Phase::Write => container(text("Writing connections…")).padding(16).into(),
                Phase::Confirm(review) => column![
                    text("Replace existing file?").size(20),
                    text(review.0.path().display().to_string()),
                    space::vertical(),
                    row![
                        space::horizontal(),
                        button("Cancel").on_press(Event::Replace(attempt, false)),
                        button("Replace")
                            .style(button::danger)
                            .on_press(Event::Replace(attempt, true)),
                    ]
                    .spacing(8),
                ]
                .padding(16)
                .spacing(12)
                .height(Length::Fill)
                .into(),
            };
        }
        self.options()
    }

    fn tree(&self) -> Element<'_, Event> {
        let mut groups = BTreeMap::<Option<&str>, Vec<_>>::new();
        let entries = self
            .store
            .connections()
            .iter()
            .map(|entry| {
                (
                    entry.id,
                    format!("{} ({})", entry.name, entry.login.endpoint.label()),
                )
            })
            .chain(self.store.serial_profiles().iter().map(|entry| {
                (
                    entry.id,
                    format!("{} (Serial · {})", entry.display_name(), entry.line()),
                )
            }));
        for (id, label) in entries {
            groups
                .entry(self.store.group_of(id))
                .or_default()
                .push((id, label));
        }
        for entry in self.store.telnet_profiles() {
            groups
                .entry(self.store.group_of(entry.id))
                .or_default()
                .push((entry.id, entry.terminal_label()));
        }
        let mut tree = column![].spacing(5);
        for (folder, connections) in groups {
            let label = folder.unwrap_or("No folder");
            if let Some(folder) = folder {
                let all = connections.iter().all(|(id, _)| self.selected.contains(id));
                tree = tree.push(
                    checkbox(all)
                        .label(label)
                        .size(16)
                        .text_size(13)
                        .style(dialog_design::form_checkbox)
                        .on_toggle(move |selected| Event::Folder(folder.to_owned(), selected)),
                );
            } else {
                tree = tree.push(text(label).size(14).style(text::secondary));
            }
            for (id, label) in connections {
                tree = tree.push(
                    container(
                        checkbox(self.selected.contains(&id))
                            .label(label)
                            .size(16)
                            .text_size(13)
                            .style(dialog_design::form_checkbox)
                            .on_toggle(move |selected| Event::Select(id, selected)),
                    )
                    .padding([0, 20]),
                );
            }
        }
        if !self.store.local_profiles().is_empty() {
            tree = tree.push(text("Local shell profiles").size(14).style(text::secondary));
            for entry in self.store.local_profiles() {
                let id = entry.id;
                let name = if java_local_profile(entry) {
                    entry.display_name()
                } else {
                    format!("{} · Rust only", entry.name)
                };
                tree = tree.push(
                    container(
                        checkbox(self.selected.contains(&id))
                            .label(name)
                            .size(16)
                            .text_size(13)
                            .style(dialog_design::form_checkbox)
                            .on_toggle(move |selected| Event::Select(id, selected)),
                    )
                    .padding([0, 20]),
                );
            }
        }
        column![
            text(format!(
                "{} of {} connections selected",
                self.selected.len(),
                self.store.connections().len()
                    + self.store.local_profiles().len()
                    + self.store.serial_profiles().len()
                    + self.store.telnet_profiles().len()
            )),
            container(scrollable(tree).height(180))
                .padding(8)
                .width(Length::Fill)
                .style(dialog_design::sidebar),
            row![
                dialog_design::secondary_action("Select all").on_press(Event::All(true)),
                dialog_design::secondary_action("Deselect all").on_press(Event::All(false))
            ]
            .spacing(8),
        ]
        .spacing(8)
        .into()
    }

    fn manager_options<'a>(&'a self, manager: &'a ManagerSelection) -> Element<'a, Event> {
        let heading = |label: &'static str| {
            text(label)
                .font(dialog_design::ui_font(iced::font::Weight::Bold))
                .size(13)
        };
        let mut view = column![].spacing(6);
        if !manager.tags.is_empty() {
            view = view.push(heading("Selection"));
            view = view.push(
                radio(
                    format!("Selected connections ({})", self.selected.len()),
                    false,
                    Some(manager.by_tags),
                    Event::ByTags,
                )
                .size(16)
                .text_size(13)
                .style(dialog_design::form_radio),
            );
            view = view.push(
                radio(
                    "Connections with selected tags",
                    true,
                    Some(manager.by_tags),
                    Event::ByTags,
                )
                .size(16)
                .text_size(13)
                .style(dialog_design::form_radio),
            );
            if manager.by_tags {
                let tags = column(manager.tags.iter().map(|tag| {
                    checkbox(manager.selected_tags.contains(tag))
                        .label(tag)
                        .size(16)
                        .text_size(13)
                        .style(dialog_design::form_checkbox)
                        .on_toggle(move |selected| Event::Tag(tag.to_owned(), selected))
                        .into()
                }))
                .spacing(5);
                view = view.push(
                    container(scrollable(tags).height(100))
                        .style(dialog_design::sidebar)
                        .width(Length::Fill),
                );
            }
        }
        view = view
            .push(rule::horizontal(1))
            .push(heading("Authentication data"))
            .push(
                checkbox(self.options.include_username)
                    .label("Include usernames")
                    .size(16)
                    .text_size(13)
                    .style(dialog_design::form_checkbox)
                    .on_toggle(Event::IncludeUsername),
            );
        if !self.options.include_username {
            view = view.push(text("A username must be added to each profile before it can be imported into kortty.").size(12).style(text::secondary));
        }
        view.push(heading("Additional information"))
            .push(
                checkbox(self.options.include_tunnels)
                    .label("Include SSH tunnels")
                    .size(16)
                    .text_size(13)
                    .style(dialog_design::form_checkbox)
                    .on_toggle(Event::IncludeTunnels),
            )
            .push(
                checkbox(self.options.include_jump_server)
                    .label("Include jump servers")
                    .size(16)
                    .text_size(13)
                    .style(dialog_design::form_checkbox)
                    .on_toggle(Event::IncludeJumpServer),
            )
            .into()
    }

    fn encryption_options(&self) -> Element<'_, Event> {
        let selected = self.encryption;
        let mut encryption = column![
            text("Encryption")
                .font(dialog_design::ui_font(iced::font::Weight::Bold))
                .size(13),
            radio(
                "No encryption",
                Encryption::None,
                Some(selected),
                Event::Encryption
            )
            .size(16)
            .text_size(13)
            .style(dialog_design::form_radio),
            radio(
                "Password-protected ZIP",
                Encryption::Password,
                Some(selected),
                Event::Encryption
            )
            .size(16)
            .text_size(13)
            .style(dialog_design::form_radio),
        ]
        .spacing(6);
        if self.recipients.is_empty() {
            encryption = encryption.push(
                text("OpenPGP requires a verified recipient.")
                    .size(13)
                    .style(text::secondary),
            );
        } else {
            encryption = encryption.push(
                radio(
                    "OpenPGP",
                    Encryption::OpenPgp,
                    Some(selected),
                    Event::Encryption,
                )
                .size(16)
                .text_size(13)
                .style(dialog_design::form_radio),
            );
        }
        match selected {
            Encryption::None => {}
            Encryption::Password => {
                encryption = encryption.push(
                    text_input("Archive password", &self.password)
                        .size(13)
                        .padding([5, 8])
                        .style(dialog_design::form_input)
                        .secure(true)
                        .on_input(|input| Event::Password(PasswordInput(Secret::new(input)))),
                );
                encryption = encryption.push(
                    text_input("Confirm password", &self.confirm)
                        .size(13)
                        .padding([5, 8])
                        .style(dialog_design::form_input)
                        .secure(true)
                        .on_input(|input| {
                            Event::ConfirmPassword(PasswordInput(Secret::new(input)))
                        }),
                );
                if !self.confirm.is_empty() && self.confirm != self.password {
                    encryption = encryption.push(text("The passwords do not match.").size(13));
                }
            }
            Encryption::OpenPgp => {
                encryption = encryption.push(
                    pick_list(
                        self.recipients.as_slice(),
                        self.recipient.as_ref(),
                        Event::Recipient,
                    )
                    .placeholder("Select a verified recipient")
                    .text_size(13)
                    .padding([5, 8])
                    .style(dialog_design::form_select)
                    .width(Length::Fill),
                );
            }
        }
        encryption.into()
    }

    fn options(&self) -> Element<'_, Event> {
        let (locals, rust_only) = self.local_selection();
        let count = self.selection().len();
        let title = if self.manager.is_some() {
            format!(
                "{count} {} to export",
                if count == 1 {
                    "connection"
                } else {
                    "connections"
                }
            )
        } else {
            TITLE.to_owned()
        };
        let body = column![
            row![text("Export format").size(13).width(90), pick_list(Format::ALL, Some(self.format), Event::Format)
                .text_size(13).padding([5,8]).style(dialog_design::form_select).width(Length::Fill)]
                .spacing(8).align_y(iced::Alignment::Center),
            self.manager.as_ref().map_or_else(|| self.tree(), |manager| self.manager_options(manager)),
            (locals != 0 && self.format != Format::Kortty).then(|| text("Select kortty XML to export local shell profiles.").size(13)),
            (self.serial_selected() && self.format != Format::Kortty).then(|| text("Select kortty XML to export serial profiles.").size(13)),
            (rust_only != 0 && self.format == Format::Kortty).then(|| text(format!("{rust_only} selected local shell profile(s) require the Rust version to import their exact arguments or shell preset.")).size(13)),
            (locals != 0).then(|| text("Local profiles include executable paths, arguments and working directories.").size(13)),
            self.manager.is_none().then(|| self.encryption_options()),
            text("Passwords, stored credentials and private keys are excluded from the export.").size(12).style(text::secondary),
        ].padding([8,12]).spacing(10);
        column![
            container(
                text(title)
                    .font(dialog_design::ui_font(iced::font::Weight::Bold))
                    .size(15)
            )
            .padding([10, 14])
            .style(dialog_design::header)
            .width(Length::Fill),
            scrollable(container(body).padding(iced::padding::right(10))).height(Length::Fill),
            rule::horizontal(1),
            row![
                space::horizontal(),
                dialog_design::secondary_action("Cancel").on_press(Event::Close),
                button(text("Export…").size(13))
                    .padding([6, 12])
                    .on_press_maybe(self.can_choose().then_some(Event::Choose)),
            ]
            .spacing(8)
            .padding([8, 12]),
        ]
        .height(Length::Fill)
        .into()
    }

    fn choose(&mut self) -> Task<Desktop> {
        let extension = self.format.extension();
        let (filename, suffix) = match self.encryption {
            Encryption::None => (
                format!("connections.{extension}"),
                match self.format {
                    Format::Kortty | Format::Mtputty => ".xml",
                    Format::Mobaxterm => ".mxtsessions",
                    Format::PuttyCm => ".csv",
                },
            ),
            Encryption::Password => ("connections.zip".into(), ".zip"),
            Encryption::OpenPgp => (format!("connections.{extension}.gpg"), ".gpg"),
        };
        self.attempt = self.attempt.wrapping_add(1);
        let (id, attempt) = (self.id, self.attempt);
        let mut browser = Browser::new(filename, suffix);
        let task = browser.update_event(FileEvent::List);
        self.destination = Some(Destination {
            browser,
            phase: Phase::Choose,
        });
        task.map(move |action| event(id, Event::File(attempt, action)))
    }

    fn publish(&mut self, review: Arc<Review>, themes: &Themes) -> Task<Desktop> {
        let selected = self.selection().into_owned();
        let Some(destination) = &mut self.destination else {
            return Task::none();
        };
        destination.phase = Phase::Write;
        let store = Arc::clone(&self.store);
        let format = self.format;
        let themes = (format == Format::Kortty).then(|| themes.clone());
        let options = self.options;
        let encryption = self.encryption;
        let password = self.password.clone();
        let recipient = self.recipient.clone();
        let attempt = self.attempt;
        work(
            self.id,
            move || {
                let entries = store
                    .connections()
                    .iter()
                    .filter(|entry| selected.contains(&entry.id))
                    .map(|connection| Entry {
                        connection,
                        group: store.group_of(connection.id).unwrap_or_default(),
                        os_badge: store.os_badge_id(connection.id),
                    })
                    .collect::<Vec<_>>();
                let locals = store
                    .local_profiles()
                    .iter()
                    .filter(|entry| selected.contains(&entry.id))
                    .map(|profile| LocalEntry {
                        profile,
                        group: store.group_of(profile.id).unwrap_or_default(),
                        tag: store.profile_tag(profile.id).unwrap_or_default(),
                    })
                    .collect::<Vec<_>>();
                let serials = store
                    .serial_profiles()
                    .iter()
                    .filter(|entry| selected.contains(&entry.id))
                    .map(|profile| SerialEntry {
                        profile,
                        group: store.group_of(profile.id).unwrap_or_default(),
                    })
                    .collect::<Vec<_>>();
                let telnet: Vec<_> = store
                    .telnet_profiles()
                    .iter()
                    .filter(|entry| selected.contains(&entry.id))
                    .map(|profile| TelnetEntry {
                        profile,
                        group: store.group_of(profile.id).unwrap_or_default(),
                        settings: store.editor_settings(profile.id),
                    })
                    .collect();
                let payload = encode_profiles(
                    format,
                    &entries,
                    &locals,
                    &serials,
                    &telnet,
                    options,
                    themes.as_ref(),
                )?;
                let output = match encryption {
                    Encryption::None => {
                        protection::protect(payload, format.extension(), Protection::None)?
                    }
                    Encryption::Password => protection::protect(
                        payload,
                        format.extension(),
                        Protection::Password(&password),
                    )?,
                    Encryption::OpenPgp => {
                        let root = profile::root()?;
                        let recipient = recipient.as_ref().ok_or_else(|| {
                            std::io::Error::other("Choose a verified OpenPGP recipient.")
                        })?;
                        protection::protect(
                            payload,
                            format.extension(),
                            Protection::OpenPgp {
                                profile: &root,
                                recipient,
                            },
                        )?
                    }
                };
                let warning = review.0.publish_bytes(&output)?;
                Ok(Arc::new(Receipt {
                    path: review.0.path().to_owned(),
                    count: entries.len() + locals.len() + serials.len() + telnet.len(),
                    warning,
                }))
            },
            move |result| Event::Written(attempt, result),
        )
    }

    fn update(&mut self, action: Event, themes: &Themes) -> Task<Desktop> {
        let (id, attempt) = (self.id, self.attempt);
        if let Some(destination) = &mut self.destination {
            match action {
                Event::File(current, action)
                    if current == attempt && matches!(destination.phase, Phase::Choose) =>
                {
                    match action {
                        FileEvent::Cancel => self.destination = None,
                        FileEvent::Save => match destination.browser.selection() {
                            Ok(selection) => {
                                destination.phase = Phase::Review;
                                return work(
                                    id,
                                    move || {
                                        selection.review().map(|review| Arc::new(Review(review)))
                                    },
                                    move |result| Event::Reviewed(attempt, result),
                                );
                            }
                            Err(problem) => destination.browser.set_problem(problem.to_string()),
                        },
                        action => {
                            return destination
                                .browser
                                .update_event(action)
                                .map(move |action| event(id, Event::File(attempt, action)));
                        }
                    }
                }
                Event::Reviewed(current, result)
                    if current == attempt && matches!(destination.phase, Phase::Review) =>
                {
                    match result {
                        Ok(review) if review.0.exists() => {
                            destination.phase = Phase::Confirm(review)
                        }
                        Ok(review) => return self.publish(review, themes),
                        Err(problem) => {
                            destination.browser.set_problem(problem);
                            destination.phase = Phase::Choose;
                        }
                    }
                }
                Event::Replace(current, replace) if current == attempt => {
                    if let Phase::Confirm(review) = &destination.phase {
                        if replace {
                            let review = Arc::clone(review);
                            return self.publish(review, themes);
                        }
                        destination.phase = Phase::Choose;
                    }
                }
                Event::Written(current, result)
                    if current == attempt && matches!(destination.phase, Phase::Write) =>
                {
                    match result {
                        Ok(receipt) => {
                            self.clear_password();
                            self.destination = None;
                            self.receipt = Some(receipt);
                        }
                        Err(problem) => {
                            destination.browser.set_problem(problem);
                            destination.phase = Phase::Choose;
                        }
                    }
                }
                _ => {}
            }
            return Task::none();
        }
        if self.receipt.is_some() {
            return Task::none();
        }
        match action {
            Event::Format(format) => self.format = format,
            Event::Select(id, selected)
                if self.manager.is_none()
                    && (self.store.get(id).is_some()
                        || self.store.local(id).is_some()
                        || self.store.serial(id).is_some()
                        || self.store.telnet(id).is_some()) =>
            {
                if selected {
                    self.selected.insert(id);
                } else {
                    self.selected.remove(&id);
                }
            }
            Event::All(selected) if self.manager.is_none() => {
                self.selected.clear();
                if selected {
                    self.selected
                        .extend(self.store.connections().iter().map(|entry| entry.id));
                    self.selected
                        .extend(self.store.local_profiles().iter().map(|entry| entry.id));
                    self.selected
                        .extend(self.store.serial_profiles().iter().map(|entry| entry.id));
                    self.selected
                        .extend(self.store.telnet_profiles().iter().map(|entry| entry.id));
                }
            }
            Event::Folder(folder, selected) if self.manager.is_none() => {
                let members = self
                    .store
                    .direct_group_ids(&folder)
                    .filter(|id| self.store.local(*id).is_none());
                for id in members {
                    if selected {
                        self.selected.insert(id);
                    } else {
                        self.selected.remove(&id);
                    }
                }
            }
            Event::ByTags(by_tags) => {
                if let Some(manager) = self
                    .manager
                    .as_mut()
                    .filter(|manager| !manager.tags.is_empty())
                {
                    manager.by_tags = by_tags;
                }
            }
            Event::Tag(tag, selected) => {
                if let Some(manager) = self
                    .manager
                    .as_mut()
                    .filter(|manager| manager.by_tags && manager.tags.contains(&tag))
                {
                    if selected {
                        manager.selected_tags.insert(tag);
                    } else {
                        manager.selected_tags.remove(&tag);
                    }
                }
            }
            Event::IncludeUsername(value) if self.manager.is_some() => {
                self.options.include_username = value
            }
            Event::IncludeTunnels(value) if self.manager.is_some() => {
                self.options.include_tunnels = value
            }
            Event::IncludeJumpServer(value) if self.manager.is_some() => {
                self.options.include_jump_server = value
            }
            Event::Encryption(encryption)
                if self.manager.is_none()
                    && (encryption != Encryption::OpenPgp || !self.recipients.is_empty()) =>
            {
                if encryption != Encryption::Password {
                    self.clear_password();
                }
                self.encryption = encryption;
            }
            Event::Password(input)
                if input.0.len() <= MAX_PASSWORD_BYTES
                    && self.encryption == Encryption::Password =>
            {
                self.password = input.0
            }
            Event::ConfirmPassword(input)
                if input.0.len() <= MAX_PASSWORD_BYTES
                    && self.encryption == Encryption::Password =>
            {
                self.confirm = input.0
            }
            Event::Recipient(choice) if self.recipients.contains(&choice) => {
                self.recipient = Some(choice)
            }
            Event::Choose if self.can_choose() => return self.choose(),
            _ => {}
        }
        Task::none()
    }
}

impl Workspace {
    pub(super) fn show_connection_export(&mut self, owner: window::Id) -> Task<Desktop> {
        if !self.windows.contains_key(&owner) || !self.connection_export_allowed() {
            return Task::none();
        }
        if let Some((id, focus)) = self.owner_dialog(owner) {
            return window::gain_focus(id).chain(Task::done(focus));
        }
        match profile::connections_path().and_then(Store::open) {
            Ok(store)
                if store.connections().is_empty()
                    && store.local_profiles().is_empty()
                    && store.serial_profiles().is_empty()
                    && store.telnet_profiles().is_empty() =>
            {
                self.notice(owner, "No saved connections to export.".into());
                Task::none()
            }
            Ok(store) => {
                let selected = store
                    .connections()
                    .iter()
                    .map(|entry| entry.id)
                    .chain(store.local_profiles().iter().map(|entry| entry.id))
                    .chain(store.serial_profiles().iter().map(|entry| entry.id))
                    .chain(store.telnet_profiles().iter().map(|entry| entry.id))
                    .collect();
                self.open_connection_export(owner, store, selected, None)
            }
            Err(error) => {
                self.notice(
                    owner,
                    format!("Could not read saved connections ({error})."),
                );
                Task::none()
            }
        }
    }

    pub(in crate::workspace) fn show_connection_manager_export(
        &mut self,
        owner: window::Id,
    ) -> Task<Desktop> {
        if !self.connection_export_allowed() {
            return Task::none();
        }
        if let Some((id, focus)) = self.owner_dialog(owner) {
            return window::gain_focus(id).chain(Task::done(focus));
        }
        let Some((store, selected)) = self
            .connection_managers
            .get(&owner)
            .and_then(|manager| manager.window.export_connections_sources())
        else {
            return Task::none();
        };
        let manager = ManagerSelection::new(store);
        self.open_connection_export(
            owner,
            store.clone(),
            selected.into_iter().collect(),
            Some(manager),
        )
    }

    fn open_connection_export(
        &mut self,
        owner: window::Id,
        store: Store,
        selected: BTreeSet<u64>,
        manager: Option<ManagerSelection>,
    ) -> Task<Desktop> {
        if let Some(window) = self.windows.get_mut(&owner) {
            window.cancel_paste();
        }
        let recipients = self.backup_recipient_choices();
        let recipient = recipients.first().cloned();
        let settings = window::Settings {
            size: if manager.is_some() {
                Size::new(538.0, 439.0)
            } else {
                Size::new(660.0, 710.0)
            },
            min_size: Some(Size::new(460.0, 365.0)),
            position: window::Position::Centered,
            exit_on_close_request: false,
            ..window::Settings::default()
        };
        let (id, opened) = if manager.is_some() {
            self.open_owned_placed_dialog(owner, Kind::ConnectionExport, settings, Some(focus))
        } else {
            let (id, opened) = self.open_placed_dialog(Kind::ConnectionExport, settings);
            (id, opened.discard())
        };
        self.chrome.connection_export.insert(
            id,
            Dialog {
                id,
                owner,
                store: Arc::new(store),
                selected,
                manager,
                options: Options::default(),
                format: Format::Kortty,
                encryption: Encryption::None,
                password: Secret::default(),
                confirm: Secret::default(),
                recipients,
                recipient,
                destination: None,
                receipt: None,
                attempt: 0,
            },
        );
        opened
    }

    pub(in crate::workspace) fn connection_export_allowed(&self) -> bool {
        !self.exiting && !self.scheduler_draining && self.clipboard.policy.problem.is_none()
    }

    pub(in crate::workspace) fn connection_export_open(&self) -> bool {
        !self.chrome.connection_export.is_empty()
    }

    pub(in crate::workspace) fn connection_export_for_owner(
        &self,
        owner: window::Id,
    ) -> Option<window::Id> {
        self.chrome
            .connection_export
            .values()
            .find(|dialog| dialog.owner == owner)
            .map(|dialog| dialog.id)
    }

    pub(in crate::workspace) fn connection_export_title(
        &self,
        id: window::Id,
    ) -> Option<&'static str> {
        self.chrome
            .connection_export
            .contains_key(&id)
            .then_some(TITLE)
    }

    pub(in crate::workspace) fn connection_export_saving(&self) -> Option<window::Id> {
        self.chrome
            .connection_export
            .values()
            .find(|dialog| dialog.busy())
            .map(|dialog| dialog.id)
    }

    pub(in crate::workspace) fn connection_export_view(
        &self,
        id: window::Id,
    ) -> Option<Element<'_, Desktop>> {
        let dialog = self.chrome.connection_export.get(&id)?;
        Some(dialog.view().map(move |action| event(id, action)))
    }

    pub(in crate::workspace) fn close_connection_export(
        &mut self,
        id: window::Id,
    ) -> Option<Task<Desktop>> {
        if let Some(dialog) = self.connection_export_for_owner(id) {
            return Some(window::gain_focus(dialog));
        }
        if self.chrome.connection_export.get(&id)?.busy() {
            return Some(Task::none());
        }
        let dialog = self.chrome.connection_export.remove(&id)?;
        Some(self.close_placed_dialog_and_focus(id, dialog.owner))
    }

    pub(super) fn update_connection_export(
        &mut self,
        id: window::Id,
        action: Event,
    ) -> Task<Desktop> {
        if self.connection_export_title(id).is_none() {
            return Task::none();
        }
        match action {
            Event::Focus => window::gain_focus(id),
            Event::Close => self.close_connection_export(id).unwrap_or_else(Task::none),
            action => self
                .chrome
                .connection_export
                .get_mut(&id)
                .map_or_else(Task::none, |dialog| {
                    dialog.update(action, &self.window_settings.themes)
                }),
        }
    }
}

pub(in crate::workspace) fn focus(id: window::Id) -> Desktop {
    event(id, Event::Focus)
}

fn event(id: window::Id, action: Event) -> Desktop {
    wrap(Message::ConnectionExport(id, action))
}

fn work<T: Send + 'static>(
    id: window::Id,
    run: impl FnOnce() -> std::io::Result<T> + Send + 'static,
    done: impl FnOnce(Result<T, String>) -> Event + Send + 'static,
) -> Task<Desktop> {
    Task::future(async move {
        let (send, receive) = async_channel::bounded(1);
        let worker = std::thread::Builder::new()
            .name("kortty-connection-export".into())
            .spawn(move || {
                let _ = send.try_send(run().map_err(|problem| problem.to_string()));
            });
        let result = match worker {
            Ok(_) => receive
                .recv()
                .await
                .unwrap_or_else(|_| Err("The export worker stopped.".into())),
            Err(problem) => Err(problem.to_string()),
        };
        event(id, done(result))
    })
}
