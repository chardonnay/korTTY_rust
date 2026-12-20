use std::fmt;

use iced::widget::{
    button, column, container, pick_list, row, scrollable, space, text, text_input,
};
use iced::{Alignment, Element, Length};

use crate::workspace::dialog_design;

use super::*;

impl Workspace {
    pub(in crate::workspace) fn ssh_keys_view(
        &self,
        id: window::Id,
    ) -> Option<Element<'_, Desktop>> {
        let manager = self.ssh_keys.native.as_ref()?;
        let vault = self.vault.as_ref();
        let view = if manager.focused_window() == id && manager.discard.is_some() {
            discard_view()
        } else if manager.id == id {
            manager.view()
        } else {
            match &manager.child.as_ref().filter(|child| child.id == id)?.kind {
                ChildKind::Edit(form) => form.view(vault),
                ChildKind::Delete { name, .. } => delete_view(name),
            }
        };
        Some(view.map(move |message| wrap(id, message)))
    }

    pub(in crate::workspace) fn hosted_ssh_keys_view(
        &self,
        id: window::Id,
    ) -> Option<Element<'_, Desktop>> {
        let manager = self.ssh_keys.hosted.get(&id)?;
        if let Some(token) = manager.hosted_close.filter(|_| !manager.busy()) {
            return Some(discard_view().map(move |message| {
                let approve = matches!(message, Message::Discard);
                wrap(id, Message::HostedClose(token, approve))
            }));
        }
        let (surface, view) = if let Some(child) = &manager.child {
            let view = match &child.kind {
                ChildKind::Edit(form) => form.view(self.vault.as_ref()),
                ChildKind::Delete { name, .. } => delete_view(name),
            };
            (child.id, view)
        } else {
            (id, manager.view())
        };
        Some(view.map(move |message| wrap(surface, message)))
    }
}

impl Manager {
    fn view(&self) -> Element<'_, Message> {
        let interactive = self.ready() && self.child.is_none() && self.discard.is_none();
        let selected = self.selected();
        let mut list = column![].spacing(1).width(Length::Fill);
        let count = self.visible_count();
        for key in self
            .entries
            .iter()
            .filter(|key| self.filter.matches(key))
            .skip(self.page * PAGE)
            .take(PAGE)
        {
            let name = if key.description.is_empty() {
                key.name.clone()
            } else {
                format!(
                    "{} - {}",
                    key.name,
                    key.description.replace(['\r', '\n'], " ")
                )
            };
            let location = if key.path.managed() {
                "[Copied]".into()
            } else if matches!(key.path, PathEdit::Copy(_)) {
                "[Copy pending]".into()
            } else {
                key.path
                    .path()
                    .map_or_else(String::new, |path| format!("[{}]", path.display()))
            };
            let checked = self.selected == Some(key.id);
            list = list.push(
                button(
                    text(format!("{name} {location}"))
                        .size(13)
                        .wrapping(text::Wrapping::None),
                )
                .width(Length::Fill)
                .padding([6, 8])
                .style(move |theme, state| dialog_design::table_button(theme, state, checked))
                .on_press_maybe(interactive.then_some(Message::Select(key.id))),
            );
        }
        if count == 0 {
            let message = if self.loading {
                "Loading SSH keys…"
            } else if self.entries.is_empty() {
                "No SSH keys stored."
            } else {
                "No SSH keys match this search."
            };
            list = list.push(container(text(message).size(13)).padding(8));
        }
        let list = container(scrollable(list).width(Length::Fill).height(Length::Fill))
            .style(dialog_design::page)
            .height(Length::Fill)
            .width(Length::Fill);
        let controls = row![
            dialog_design::secondary_action("Add")
                .on_press_maybe(interactive.then_some(Message::Add)),
            dialog_design::secondary_action("Edit")
                .on_press_maybe((interactive && selected.is_some()).then_some(Message::Edit)),
            dialog_design::secondary_action("Delete")
                .on_press_maybe((interactive && selected.is_some()).then_some(Message::Delete)),
            dialog_design::secondary_action("Copy to User Directory").on_press_maybe(
                (interactive
                    && selected.is_some_and(|key| !key.path.managed()
                        && !matches!(key.path, PathEdit::Copy(_))
                        && key.path.path().is_some()))
                .then_some(Message::Copy)
            ),
            space::horizontal(),
            (count > PAGE).then(|| pagination(self.page, count, Message::Page)),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .wrap();
        let body = column![
            row![text("Search:").size(13), text_input("Search by name or path… (* as wildcard)", &self.filter.query)
                .size(13).padding([5, 8]).style(dialog_design::form_input)
                .on_input_maybe(interactive.then_some(Message::Search))].spacing(8).align_y(Alignment::Center),
            text("Stored SSH Keys:").size(13),
            list,
            controls,
            text("Copy keys to the kortty user directory to take them with you when moving to another computer. Passphrases are stored encrypted in the vault.").size(13),
            self.status.as_ref().map(|status| text(status).size(13)),
            row![space::horizontal(),
                dialog_design::secondary_action("Cancel").on_press_maybe((!self.saving && self.child.is_none()).then_some(Message::Cancel)),
                button(text(if self.saving { "Saving…" } else { "OK" }).size(13)).padding([6, 10]).on_press_maybe(interactive.then_some(Message::Accept)),
            ].spacing(8),
        ].spacing(8).height(Length::Fill);
        column![
            container(text("Manage your private SSH keys").size(15))
                .padding([10, 14])
                .width(Length::Fill)
                .style(dialog_design::header),
            container(body)
                .padding(12)
                .height(Length::Fill)
                .width(Length::Fill),
        ]
        .height(Length::Fill)
        .into()
    }
}

#[derive(Clone, Eq, PartialEq)]
struct PassphraseChoice {
    id: Option<String>,
    label: String,
}

impl fmt::Display for PassphraseChoice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.label)
    }
}

impl Form {
    fn view(&self, vault: Option<&VaultWindow>) -> Element<'_, Message> {
        if let Some(browser) = &self.browser {
            return self.browser_view(browser);
        }
        let ready = vault.is_some_and(VaultWindow::can_manage_environments);
        let mut choices = vec![PassphraseChoice {
            id: None,
            label: "No stored passphrase".into(),
        }];
        if let Some(vault) = vault {
            choices.extend(
                vault
                    .choices(Kind::KeyPassphrase)
                    .into_iter()
                    .map(|choice| PassphraseChoice {
                        id: Some(choice.id),
                        label: choice.label,
                    }),
            );
        }
        if self.passphrase.is_some() && choices.iter().all(|choice| choice.id != self.passphrase) {
            choices.push(PassphraseChoice {
                id: self.passphrase.clone(),
                label: "Existing vault reference (locked or missing)".into(),
            });
        }
        let selected = choices
            .iter()
            .find(|choice| choice.id == self.passphrase)
            .cloned();
        let passphrase = row![
            pick_list(choices, selected, |choice| Message::Credential(choice.id))
                .text_size(13)
                .padding([5, 8])
                .style(dialog_design::form_select)
                .width(Length::Fill),
            (!ready).then(
                || dialog_design::secondary_action("Open Vault…").on_press(Message::OpenVault)
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        let secret = text_input("Passphrase (optional)", &self.new_passphrase)
            .size(13)
            .padding([5, 8])
            .style(dialog_design::form_input)
            .secure(true)
            .on_input_maybe(ready.then_some(|value| Message::Passphrase(Password::new(value))));
        let body = column![
            field(
                "Name:",
                text_input("Name for this key", &self.name)
                    .size(13)
                    .padding([5, 8])
                    .style(dialog_design::form_input)
                    .on_input(Message::Name)
            ),
            field(
                "Key Path:",
                row![
                    text_input("Path to private SSH key", &self.path)
                        .size(13)
                        .padding([5, 8])
                        .style(dialog_design::form_input)
                        .on_input(Message::Path),
                    dialog_design::secondary_action("…").on_press(Message::Browse)
                ]
                .spacing(8)
            ),
            field("Passphrase:", column![passphrase, secret].spacing(7)),
            field(
                "Description:",
                text_editor(&self.description)
                    .placeholder("Description (optional)")
                    .size(13)
                    .height(70)
                    .on_action(Message::Description)
            ),
            self.problem.as_ref().map(|problem| text(problem).size(13)),
        ]
        .spacing(8);
        column![
            container(
                text(if self.key.is_some() {
                    "Edit SSH Key"
                } else {
                    "Add New SSH Key"
                })
                .size(15)
            )
            .padding([10, 14])
            .width(Length::Fill)
            .style(dialog_design::header),
            scrollable(container(body).padding(12).width(Length::Fill)).height(Length::Fill),
            container(actions(Message::Accept, Message::Cancel))
                .padding([8, 12])
                .width(Length::Fill),
        ]
        .height(Length::Fill)
        .into()
    }

    fn browser_view<'a>(&self, browser: &'a Browser) -> Element<'a, Message> {
        let mut list = column![].spacing(1).width(Length::Fill);
        if let Some(directory) = &browser.result {
            for (index, entry) in directory
                .entries
                .iter()
                .enumerate()
                .skip(browser.page * PAGE)
                .take(PAGE)
            {
                let title = if entry.kind == EntryKind::Directory {
                    format!("{}/", entry.display)
                } else {
                    entry.display.clone()
                };
                let valid = matches!(entry.kind, EntryKind::Directory | EntryKind::File);
                list = list.push(
                    button(text(title).size(13))
                        .style(|theme, state| dialog_design::table_button(theme, state, false))
                        .width(Length::Fill)
                        .on_press_maybe(
                            valid.then_some(Message::BrowseEntry(self.browse_revision, index)),
                        ),
                );
            }
        } else if browser.loading {
            list = list.push(text("Loading folder…"));
        }
        column![
            text("Select Private SSH Key").size(15),
            row![
                dialog_design::secondary_action("Parent folder").on_press_maybe(
                    (!browser.loading && browser.folder.parent().is_some())
                        .then_some(Message::BrowseUp)
                ),
                text(browser.folder.to_string_lossy())
                    .size(13)
                    .wrapping(text::Wrapping::None)
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            scrollable(list).height(Length::Fill),
            self.problem
                .as_ref()
                .map(|problem| text(problem.clone()).size(13)),
            row![
                dialog_design::secondary_action("Cancel").on_press(Message::BrowseBack),
                space::horizontal(),
                browser
                    .result
                    .as_ref()
                    .filter(|directory| directory.entries.len() > PAGE)
                    .map(|directory| pagination(
                        browser.page,
                        directory.entries.len(),
                        Message::BrowsePage
                    )),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(8)
        .padding(12)
        .height(Length::Fill)
        .into()
    }
}

fn delete_view(name: &str) -> Element<'_, Message> {
    column![
        text("Delete SSH Key").size(15),
        text(format!("Do you really want to delete '{name}'?")).size(13),
        space::vertical(),
        actions(Message::Accept, Message::Cancel),
    ]
    .spacing(10)
    .padding(20)
    .height(Length::Fill)
    .into()
}

fn discard_view() -> Element<'static, Message> {
    column![
        text("Discard SSH key changes?").size(15),
        space::vertical(),
        row![
            space::horizontal(),
            dialog_design::secondary_action("Keep Editing").on_press(Message::KeepEditing),
            button(text("Discard").size(13))
                .padding([6, 10])
                .style(button::danger)
                .on_press(Message::Discard)
        ]
        .spacing(8),
    ]
    .spacing(10)
    .padding(20)
    .height(Length::Fill)
    .into()
}

fn field<'a>(label: &'static str, input: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    row![text(label).size(13).width(100), input.into()]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
}

fn actions(accept: Message, cancel: Message) -> Element<'static, Message> {
    row![
        space::horizontal(),
        dialog_design::secondary_action("Cancel").on_press(cancel),
        button(text("OK").size(13))
            .padding([6, 10])
            .on_press(accept),
    ]
    .spacing(8)
    .into()
}

fn pagination<'a>(
    current: usize,
    count: usize,
    message: fn(bool) -> Message,
) -> Element<'a, Message> {
    let pages = count.div_ceil(PAGE);
    row![
        dialog_design::secondary_action("‹")
            .on_press_maybe((current > 0).then_some(message(false))),
        text(format!("{} / {pages}", current + 1)).size(13),
        dialog_design::secondary_action("›")
            .on_press_maybe((current + 1 < pages).then_some(message(true))),
    ]
    .spacing(5)
    .align_y(Alignment::Center)
    .into()
}
