use std::collections::BTreeMap;
use std::fmt;

use iced::widget::{
    button, checkbox, column, container, pick_list, row, rule, scrollable, space, stack, text,
    text_input, tooltip,
};
use iced::{Alignment, Color, Element, Length, Theme};

use crate::ai_manager::ProfileRef;
use crate::clipboard_policy::PasteWarningMode;
use crate::connection_store::teamwork;
use crate::connection_store::{
    Auth, Connection, JavaGroupColor, LocalProfile, SerialProfile, Store, UsageHistory,
};
use crate::session_security::{
    IsolationChoice, IsolationLevel, IsolationSource, resolve_isolation,
};
use crate::ssh_dialog::KeyChoice;
use crate::terminal_agent::design::Choice as AgentDesignChoice;
use crate::terminal_effects::Effect;
use crate::terminal_theme::Themes;
use crate::workspace::dialog_design;

use super::color::ColorDraft;
use super::folder_moves::{DragZone, Profile as MovableProfile};
use super::navigation::{Navigation, PromptAction};
use super::selection::{RowKey, VisualRow};
use super::{
    ConnectionWindow, CredentialChoice, FolderDialog, JavaTeamworkAuth, Message, Scope,
    TeamworkAuthDraft, os_badge,
};

pub(super) mod icons;
use icons::Icon;

const SIDEBAR_WIDTH: u32 = 210;
const INSPECTOR_WIDTH: u32 = 370;

pub(crate) struct ViewChoices<'a> {
    pub(crate) primer_light: bool,
    pub(crate) passwords: &'a [CredentialChoice],
    pub(crate) passphrases: &'a [CredentialChoice],
    pub(crate) keys: &'a [KeyChoice],
    pub(crate) temporary_keys: bool,
    pub(crate) vault_unlocked: bool,
    pub(crate) temporary_key_vault: Option<&'a crate::vault_window::VaultWindow>,
    pub(crate) ai_profiles: &'a [(Option<u64>, ProfileRef, String)],
    pub(crate) java_ai_profiles: &'a [(crate::ai_manager::JavaProfileSource, ProfileRef, String)],
    pub(crate) ai_skills: &'a [crate::ai_manager::ConnectionSkillChoice<'a>],
    pub(crate) ai_agent_designs: &'a [AgentDesignChoice],
    pub(crate) highlighting: HighlightChoices<'a>,
    pub(crate) themes: &'a Themes,
    pub(crate) terminal_style: crate::connection_store::TerminalStyle,
    pub(crate) journal_policy: super::JournalEditorPolicy,
    pub(crate) logging_policy: crate::terminal_logging::ManagedFields,
    pub(crate) incognito_allowed: bool,
    pub(crate) serial_allowed: bool,
    pub(crate) telnet_allowed: bool,
    pub(crate) terminal_effects: Option<&'a [Effect]>,
    pub(crate) default_paste_warning: PasteWarningMode,
    pub(crate) default_paste_line_delay_ms: u16,
    pub(crate) minimum_paste_warning: PasteWarningMode,
    pub(crate) isolation: (IsolationLevel, IsolationLevel),
    pub(crate) local_isolation_default: IsolationLevel,
}

#[derive(Default)]
pub(crate) struct HighlightChoices<'a> {
    pub(crate) sets: &'a [(String, String)],
    pub(crate) default_set: Option<&'a str>,
    pub(crate) enabled: bool,
}

#[derive(Clone, PartialEq, Eq)]
struct TeamworkAuthChoice {
    value: teamwork::DefaultAuth,
    label: String,
}

impl fmt::Display for TeamworkAuthChoice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.label)
    }
}

impl JavaTeamworkAuth {
    fn choices(
        &self,
        passwords: &[CredentialChoice],
        keys: &[KeyChoice],
    ) -> Vec<TeamworkAuthChoice> {
        use teamwork::DefaultAuth;

        let username = self
            .username
            .as_deref()
            .filter(|value| crate::ssh_dialog::valid_username(value))
            .unwrap_or_default();
        let mut options = Vec::new();
        if self.credential.is_some() {
            options.extend(passwords.iter().map(|choice| TeamworkAuthChoice {
                value: DefaultAuth::Password {
                    credential: choice.id.clone(),
                },
                label: format!("Vault password · {}", choice.label),
            }));
        }
        if self.key.is_some() || self.username.is_some() {
            options.extend(keys.iter().map(|choice| TeamworkAuthChoice {
                value: DefaultAuth::Key {
                    id: choice.id,
                    username: username.to_owned(),
                },
                label: format!("SSH key · {}", choice.name),
            }));
        }
        if self.temporary_key == Some(true) {
            options.push(TeamworkAuthChoice {
                value: DefaultAuth::TemporaryKey {
                    username: username.to_owned(),
                },
                label: "Temporary SSH key".into(),
            });
        }
        options
    }

    fn view<'a>(
        &'a self,
        choices: &ViewChoices<'_>,
        editable: bool,
        ordered: Option<&teamwork::OrderedAuth>,
    ) -> Element<'a, Message> {
        let mut body = column![text("Imported Java authentication").size(14)].spacing(4);
        for (label, reference) in [
            ("Java credential ID", &self.credential),
            ("Java SSH key ID", &self.key),
            ("Java SSH username", &self.username),
        ] {
            if let Some(reference) = reference {
                body = body.push(
                    text(format!("{label} · {reference}"))
                        .size(13)
                        .wrapping(text::Wrapping::WordOrGlyph),
                );
            }
        }
        if let Some(value) = self.temporary_key {
            body = body.push(
                text(if value {
                    "Java temporary key preference · On"
                } else {
                    "Java temporary key preference · Off"
                })
                .size(13),
            );
        }
        if editable {
            let mut options = self.choices(choices.passwords, choices.keys);
            if let Some(ordered) = ordered {
                for option in &mut options {
                    let mut settings = ordered.clone();
                    let selected = option.value.ordered();
                    if let Some(credential) = selected.credential {
                        settings.credential = Some(credential);
                    }
                    if let Some(key) = selected.key {
                        settings.key = Some(key);
                    }
                    settings.temporary_key |= selected.temporary_key;
                    if let Some(username) = &self.username {
                        settings.username.clone_from(username);
                    }
                    option.value = teamwork::DefaultAuth::Ordered(settings);
                }
            }
            if !options.is_empty() {
                body = body.push(
                    pick_list(options, None::<TeamworkAuthChoice>, |choice| {
                        Message::TeamworkAuthEdit(choice.value)
                    })
                    .placeholder("Select local authentication for the draft"),
                );
            } else if self.credential.is_some() || self.key.is_some() {
                body = body.push(
                    text("Add or unlock the local credential or SSH key to map this reference.")
                        .size(13)
                        .wrapping(text::Wrapping::WordOrGlyph),
                );
            }
        }
        body.into()
    }
}

fn teamwork_auth_choices(
    draft: &teamwork::DefaultAuth,
    choices: &ViewChoices<'_>,
) -> (Vec<TeamworkAuthChoice>, TeamworkAuthChoice, bool) {
    use teamwork::DefaultAuth;

    let username = match draft {
        DefaultAuth::Key { username, .. } | DefaultAuth::TemporaryKey { username } => username,
        _ => "",
    };
    let mut options = vec![TeamworkAuthChoice {
        value: DefaultAuth::Prompt,
        label: "Ask when connecting".into(),
    }];
    options.extend(choices.passwords.iter().map(|choice| TeamworkAuthChoice {
        value: DefaultAuth::Password {
            credential: choice.id.clone(),
        },
        label: format!("Vault password · {}", choice.label),
    }));
    options.extend(choices.keys.iter().map(|choice| TeamworkAuthChoice {
        value: DefaultAuth::Key {
            id: choice.id,
            username: username.to_owned(),
        },
        label: format!("SSH key · {}", choice.name),
    }));
    options.push(TeamworkAuthChoice {
        value: DefaultAuth::TemporaryKey {
            username: username.to_owned(),
        },
        label: "Temporary SSH key".into(),
    });

    if let Some(selected) = options
        .iter()
        .find(|option| option.value == *draft)
        .cloned()
    {
        return (options, selected, true);
    }
    let label = if matches!(draft, DefaultAuth::Password { .. }) {
        "Saved vault password unavailable"
    } else {
        "Saved SSH key unavailable"
    };
    let selected = TeamworkAuthChoice {
        value: draft.clone(),
        label: label.into(),
    };
    (options, selected, false)
}

fn ordered_teamwork_controls<'a>(
    settings: &'a teamwork::OrderedAuth,
    choices: &ViewChoices<'_>,
    editable: bool,
) -> Element<'a, Message> {
    use teamwork::DefaultAuth;

    let choice = |settings, label: String| TeamworkAuthChoice {
        value: DefaultAuth::Ordered(settings),
        label,
    };
    let mut no_password = settings.clone();
    no_password.credential = None;
    let mut passwords = vec![choice(no_password, "No vault password".into())];
    passwords.extend(choices.passwords.iter().map(|password| {
        let mut next = settings.clone();
        next.credential = Some(password.id.clone());
        choice(next, password.label.clone())
    }));
    let password = passwords
        .iter()
        .find(|option| option.value.credential() == settings.credential.as_deref())
        .cloned()
        .unwrap_or_else(|| choice(settings.clone(), "Saved vault password unavailable".into()));

    let mut no_key = settings.clone();
    no_key.key = None;
    let mut keys = vec![choice(no_key, "No registered SSH key".into())];
    keys.extend(choices.keys.iter().map(|key| {
        let mut next = settings.clone();
        next.key = Some(key.id);
        choice(next, key.name.clone())
    }));
    let key = keys
        .iter()
        .find(|option| option.value.key() == settings.key)
        .cloned()
        .unwrap_or_else(|| choice(settings.clone(), "Saved SSH key unavailable".into()));

    let mut controls = column![text("Use the first available method").size(13)].spacing(6);
    if editable {
        controls = controls.push(
            row![
                pick_list(passwords, Some(password), |option| {
                    Message::TeamworkAuthEdit(option.value)
                }),
                pick_list(keys, Some(key), |option| Message::TeamworkAuthEdit(
                    option.value
                )),
                checkbox(settings.temporary_key)
                    .label("Temporary SSH key")
                    .on_toggle(move |temporary_key| {
                        let mut next = settings.clone();
                        next.temporary_key = temporary_key;
                        Message::TeamworkAuthEdit(DefaultAuth::Ordered(next))
                    }),
                text_input("SSH username (optional)", &settings.username)
                    .on_input(move |username| {
                        let mut next = settings.clone();
                        next.username = username;
                        Message::TeamworkAuthEdit(DefaultAuth::Ordered(next))
                    })
                    .width(180),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .wrap(),
        );
    } else {
        controls = controls.push(text(format!(
            "{} · {} · {}",
            password.label,
            key.label,
            if settings.temporary_key {
                "Temporary SSH key"
            } else {
                "No temporary SSH key"
            }
        )));
    }
    controls.into()
}

impl ConnectionWindow {
    pub(crate) fn editor_title(&self) -> Option<&'static str> {
        if let Some(draft) = &self.local_draft {
            Some(if draft.id == 0 {
                "New local shell profile"
            } else {
                "Edit local shell profile"
            })
        } else if let Some(draft) = &self.serial_draft {
            Some(if draft.id == 0 {
                "New serial connection"
            } else {
                "Edit serial connection"
            })
        } else {
            self.draft.as_ref().map(|draft| {
                if draft.id() == 0 {
                    "New connection"
                } else {
                    "Edit connection"
                }
            })
        }
    }

    pub(crate) fn editor_view(&self, choices: ViewChoices<'_>) -> Option<Element<'_, Message>> {
        let title = self.editor_title()?;
        if self.confirming_close {
            use iced::keyboard::{Key, Modifiers, key::Named};
            let review = self.navigation.prompt_root(
                column![
                    text("Discard unsaved changes?").size(21),
                    self.navigation.prompt_button(
                        "Keep editing",
                        PromptAction::KeepEditing,
                        !self.busy()
                    ),
                    self.navigation.prompt_button(
                        "Discard and close",
                        PromptAction::DiscardAndClose,
                        !self.busy()
                    ),
                ]
                .spacing(10)
                .into(),
            );
            return Some(crate::workspace::dialog_design::on_key_press(
                container(review)
                    .padding(16)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into(),
                |key, modifiers| {
                    if *key == Key::Named(Named::Tab) && (modifiers - Modifiers::SHIFT).is_empty() {
                        Some(Message::FocusNext(modifiers.shift()))
                    } else if *key == Key::Named(Named::Escape) && modifiers.is_empty() {
                        self.navigation.prompt_message(PromptAction::KeepEditing)
                    } else if crate::settings_search::find_shortcut(key, modifiers) {
                        Some(Message::FocusSearch)
                    } else {
                        None
                    }
                },
            ));
        }
        let contents = if self.busy {
            text("Updating connection profiles…").into()
        } else if let Some(draft) = &self.local_draft {
            let inherited = self
                .draft_group
                .as_deref()
                .and_then(|path| self.store.inherited_group_isolation(path));
            draft
                .view(
                    title,
                    &choices,
                    self.editor_group_row(super::local::Edit::Folder),
                    inherited,
                )
                .map(Message::Local)
        } else if let Some(draft) = &self.serial_draft {
            column![
                text(title).size(21),
                text_input("Name (defaults to port and speed)", &draft.name)
                    .on_input(Message::SerialName),
                text_input("Tag", &draft.tag).on_input(Message::SerialTag),
                self.editor_group_row(Message::DraftGroup),
                draft.form.editor_fields().map(Message::Serial),
                row![
                    text("Paste line delay (ms)"),
                    text_input("Inherit", &draft.paste_line_delay)
                        .on_input(Message::SerialPasteLineDelay),
                ]
                .spacing(8)
                .align_y(iced::Alignment::Center),
                row![
                    text("Strict terminal mode"),
                    super::terminal_overrides::strict_terminal_mode(
                        draft.strict_terminal_mode,
                        Message::SerialStrictTerminalMode,
                        None,
                    ),
                ]
                .spacing(8)
                .align_y(iced::Alignment::Center),
                column![
                    text("Session journal").size(16),
                    draft
                        .journal
                        .view(choices.journal_policy)
                        .map(Message::SerialJournal),
                ]
                .spacing(8),
                row![
                    text("Keyword highlighting"),
                    super::terminal_overrides::highlight_picker(
                        &choices.highlighting,
                        draft.highlight_set.as_deref(),
                        Message::SerialHighlightSet,
                    ),
                ]
                .spacing(8)
                .align_y(iced::Alignment::Center),
                choices.terminal_effects.map(|effects| column![
                    text("Terminal Effect").size(16),
                    draft
                        .effect
                        .view(effects, Message::SerialEffect, Message::SerialEffectSpeed),
                ]
                .spacing(6)),
            ]
            .spacing(10)
            .into()
        } else {
            let draft = self.draft.as_ref()?;
            let inherited = self
                .draft_group
                .as_deref()
                .and_then(|path| self.store.inherited_group_isolation(path));
            draft.view(
                &choices,
                &self.custom_badges,
                self.editor_group_picker(Message::DraftGroup, Some(draft.folder_picker_id())),
                inherited,
            )
        };
        let form: Element<'_, Message> =
            if self.draft.is_some() && !self.confirming_close && !self.busy {
                container(contents)
                    .padding([8, 12])
                    .height(Length::Fill)
                    .into()
            } else {
                scrollable(container(contents).padding(16).width(Length::Fill))
                    .height(Length::Fill)
                    .into()
            };
        let mut body = column![form].height(Length::Fill);
        let mut default_save = None;
        let focus_scope = self.draft.as_ref().and_then(|draft| draft.focus_scope());
        if !self.confirming_close && !self.busy {
            let valid = if let Some(draft) = &self.local_draft {
                draft.profile().is_ok()
            } else if let Some(draft) = &self.serial_draft {
                draft.profile().is_ok()
            } else {
                self.draft
                    .as_ref()
                    .is_some_and(|draft| draft.prepared().is_ok())
            };
            let save_action = (!self.draft_conflict && valid).then_some(Message::Save);
            default_save = save_action.clone();
            let save = button(text("Save").size(13))
                .width(64)
                .padding([7, 10])
                .on_press_maybe(save_action.clone());
            let cancel_label = if self.draft.as_ref().is_some_and(|draft| draft.changed) {
                "Discard draft"
            } else {
                "Cancel"
            };
            let cancel = button(text(cancel_label).size(13))
                .width(if cancel_label == "Cancel" {
                    Length::Fixed(72.0)
                } else {
                    Length::Shrink
                })
                .padding([7, 10])
                .style(dialog_design::secondary_button)
                .on_press(Message::CancelEdit);
            let (save, cancel) = if focus_scope.is_some() {
                use crate::workspace::dialog_design::accessibility;
                use crate::workspace::dialog_design::keyboard_table::action_with_id;
                use iced_runtime::accessibility::Role;
                let draft = self.draft.as_ref().expect("connection editor focus scope");
                let save_id = draft.action_id("Save");
                let cancel_id = draft.action_id("Cancel");
                (
                    accessibility::press(
                        action_with_id(
                            save.into(),
                            save_action.clone(),
                            true,
                            Some(save_id.clone()),
                        ),
                        200,
                        accessibility::named(Role::Button, "Save"),
                        Some(save_id),
                        save_action,
                    ),
                    accessibility::press(
                        action_with_id(
                            cancel.into(),
                            Some(Message::CancelEdit),
                            true,
                            Some(cancel_id.clone()),
                        ),
                        201,
                        accessibility::named(Role::Button, cancel_label),
                        Some(cancel_id),
                        Some(Message::CancelEdit),
                    ),
                )
            } else {
                (save.into(), cancel.into())
            };
            body = body.push(rule::horizontal(1)).push(
                row![space::horizontal(), cancel, save]
                    .spacing(8)
                    .padding([8, 16]),
            );
        }
        if !self.confirming_close
            && !self.busy
            && let Some(error) = self.draft.as_ref().and_then(|draft| draft.prepared().err())
        {
            body = body.push(container(text(error).size(13)).padding([4, 16]));
        }
        if let Some(notice) = &self.notice {
            use crate::workspace::dialog_design::accessibility;
            use iced_runtime::accessibility::{self as native, Live, NodeId, Role};

            let mut node = accessibility::named(Role::Label, notice);
            node.set_live(Live::Polite);
            let notice = native::control(
                text(notice).size(13).into(),
                NodeId(202),
                node,
                None,
                |_| None,
            );
            body = body
                .push(rule::horizontal(1))
                .push(container(notice).padding([8, 16]));
        }
        let body = if let Some(root) = focus_scope {
            container(body).id(root).height(Length::Fill).into()
        } else {
            body.into()
        };
        let body =
            crate::workspace::dialog_design::on_unhandled_key_press(body, move |key, modifiers| {
                (key == &iced::keyboard::Key::Named(iced::keyboard::key::Named::Enter)
                    && modifiers.is_empty())
                .then(|| default_save.clone())
                .flatten()
            });
        Some(
            if let Some(draft) = self
                .draft
                .as_ref()
                .filter(|_| !self.confirming_close && !self.busy)
            {
                let body = crate::workspace::dialog_design::on_key_press(body, |key, modifiers| {
                    if crate::settings_search::find_shortcut(key, modifiers) {
                        Some(Message::FocusSearch)
                    } else {
                        draft.tab_shortcut(key, modifiers)
                    }
                });
                draft.immediate_tab_navigation(body)
            } else {
                body
            },
        )
    }

    pub(crate) fn view(&self, choices: ViewChoices<'_>) -> Element<'_, Message> {
        let selected = self.connect_selection().is_some()
            || self.selected_serial().is_some()
            || self.selected_telnet().is_some()
            || self.selected_local().is_some()
            || self.selected_shared().is_some();
        let status = [self.notice.as_deref(), self.teamwork_notice.as_deref()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ");
        let footer = row![
            self.navigation.action(
                "Reload",
                button("Reload")
                    .style(button::text)
                    .on_press_maybe(self.can_browse().then_some(Message::Reload))
                    .into(),
                self.can_browse().then_some(Message::Reload)
            ),
            self.navigation.action(
                "Vault",
                button("Vault…")
                    .style(button::text)
                    .on_press(Message::OpenVault)
                    .into(),
                self.can_browse().then_some(Message::OpenVault)
            ),
            text(status)
                .size(13)
                .width(Length::Fill)
                .wrapping(text::Wrapping::WordOrGlyph),
            self.navigation.action(
                "Close",
                button(container(text("Close").size(13)).center_x(Length::Fill))
                    .width(76)
                    .padding([7, 5])
                    .style(dialog_design::secondary_button)
                    .on_press(Message::Close)
                    .into(),
                self.can_browse().then_some(Message::Close)
            ),
            self.navigation.action(
                "Connect",
                button(container(text("Connect").size(13)).center_x(Length::Fill))
                    .width(82)
                    .padding([7, 5])
                    .on_press_maybe(selected.then_some(Message::Connect(false)))
                    .into(),
                (selected && self.can_browse()).then_some(Message::Connect(false))
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .padding([8, 10]);
        let panes = crate::internal_folder_drag::scope(
            |zone| {
                row![
                    container(self.sidebar(&zone))
                        .id(self.navigation.sidebar_scope.clone())
                        .width(SIDEBAR_WIDTH)
                        .height(Length::Fill)
                        .style(crate::workspace::dialog_design::sidebar),
                    rule::vertical(4),
                    container(self.results(&zone, &choices))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .style(crate::workspace::dialog_design::page),
                    rule::vertical(4),
                    container(
                        scrollable(self.inspector(&choices))
                            .id(self.navigation.inspector.clone())
                            .height(Length::Fill)
                    )
                    .id(self.navigation.inspector_scope.clone())
                    .width(INSPECTOR_WIDTH)
                    .height(Length::Fill)
                    .style(crate::workspace::dialog_design::page),
                ]
                .height(Length::Fill)
                .into()
            },
            |profile, folder: &str| Message::TreeMove(profile, folder.to_owned()),
        );
        let content = column![
            self.toolbar(choices.serial_allowed),
            rule::horizontal(1),
            panes,
            rule::horizontal(1),
            footer,
        ]
        .padding([0, 12])
        .height(Length::Fill)
        .into();
        self.navigation
            .root(content, self.can_browse() || self.prompt_tab_available())
    }

    fn teamwork_auth_bar<'a>(
        &'a self,
        auth: &'a TeamworkAuthDraft,
        choices: &ViewChoices<'_>,
    ) -> Element<'a, Message> {
        use teamwork::DefaultAuth;

        let editable = self.can_edit_teamwork_auth();
        let (options, selected, available) = teamwork_auth_choices(&auth.draft, choices);
        let ordered = match &auth.draft {
            DefaultAuth::Ordered(settings) => Some(settings),
            _ => None,
        };
        let picker: Element<'_, Message> = if let Some(settings) = ordered {
            ordered_teamwork_controls(settings, choices, editable)
        } else if editable {
            pick_list(options, Some(selected), |choice: TeamworkAuthChoice| {
                Message::TeamworkAuthEdit(choice.value)
            })
            .width(242)
            .into()
        } else {
            text(selected.label).size(14).into()
        };
        let username = match &auth.draft {
            DefaultAuth::Key { id, username } => {
                let id = *id;
                Some(
                    text_input("SSH username (optional)", username).on_input_maybe(
                        editable.then_some(move |username| {
                            Message::TeamworkAuthEdit(DefaultAuth::Key { id, username })
                        }),
                    ),
                )
            }
            DefaultAuth::TemporaryKey { username } => Some(
                text_input("SSH username (optional)", username).on_input_maybe(editable.then_some(
                    |username| Message::TeamworkAuthEdit(DefaultAuth::TemporaryKey { username }),
                )),
            ),
            _ => None,
        };
        let username = username.map(|input| input.width(180));
        let mut body = column![
            row![
                text("Default Teamwork authentication").size(14),
                picker,
                username,
                button("Apply").on_press_maybe(
                    ((available || ordered.is_some()) && self.teamwork_auth_change().is_some())
                        .then_some(Message::SaveTeamworkAuth)
                ),
                button("Discard changes")
                    .style(button::text)
                    .on_press_maybe(
                        (editable && auth.dirty()).then_some(Message::ResetTeamworkAuth)
                    ),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .wrap()
        ]
        .spacing(4);
        if ordered.is_none() && editable {
            body = body.push(
                button("Set fallback methods").on_press(Message::TeamworkAuthEdit(
                    DefaultAuth::Ordered(auth.draft.ordered()),
                )),
            );
        }
        let issue = if self.teamwork_auth_saving {
            Some("Saving Teamwork authentication…".into())
        } else if auth.conflict {
            Some("The saved default changed in another window. Discard this draft to use the current setting.".into())
        } else if !available && ordered.is_none() {
            Some("Choose an available credential or SSH key before applying changes.".into())
        } else {
            auth.draft.validate().err().map(|error| error.to_string())
        };
        if let Some(issue) = issue {
            body = body.push(
                text(issue)
                    .size(13)
                    .style(text::secondary)
                    .wrapping(text::Wrapping::WordOrGlyph),
            );
        }
        if let Some(proposal) = &self.java_teamwork_auth {
            body = body.push(proposal.view(choices, editable, ordered));
        }
        container(body)
            .padding([7, 10])
            .width(Length::Fill)
            .style(crate::workspace::dialog_design::sidebar)
            .into()
    }

    fn keyboard_tool<'a>(
        &self,
        icon: Icon,
        label: &'a str,
        message: Option<Message>,
    ) -> Element<'a, Message> {
        let message = message.filter(|_| self.can_browse());
        self.navigation
            .action(label, tool(icon, label, message.clone()), message)
    }

    fn toolbar(&self, serial_allowed: bool) -> Element<'_, Message> {
        let browsing = self.can_browse();
        let local = browsing && self.scope != Scope::Teamwork;
        let direct_selected = self.selected_serial().is_some()
            || self.selected_telnet().is_some()
            || self.selected_local().is_some();
        let selected = self.selected().is_some() || direct_selected;
        let group = browsing && self.active_group().is_some();
        let delete_local = direct_selected || !self.selected_profile_ids().is_empty();
        let hide_shared = browsing && self.selected_shared_entries().next().is_some();
        let delete_label = match (hide_shared, delete_local) {
            (true, true) => "Hide shared and delete local connections",
            (true, false) => "Hide Teamwork connection",
            (false, _) => "Delete connection",
        };
        let search = text_input(
            "Search by name, host, IP address or tag… (* as wildcard)",
            &self.query,
        )
        .id(self.navigation.search.clone())
        .on_submit(Message::FocusTree)
        .on_input_maybe(browsing.then_some(Message::Search))
        .width(Length::Fill);
        let search = self
            .navigation
            .accessible_search(search.into(), &self.query, browsing);
        row![
            tool_group(
                "Connection",
                [
                    self.keyboard_tool(
                        Icon::AddServer,
                        "New connection",
                        local.then_some(Message::New)
                    ),
                    self.keyboard_tool(
                        Icon::Edit,
                        "Edit connection",
                        selected.then_some(Message::EditSelected)
                    ),
                    self.keyboard_tool(
                        Icon::Duplicate,
                        "Duplicate connection",
                        selected.then_some(Message::Duplicate)
                    ),
                    self.keyboard_tool(
                        Icon::Delete,
                        delete_label,
                        (hide_shared || delete_local).then_some(Message::Delete)
                    ),
                    self.keyboard_tool(
                        Icon::Serial,
                        "New serial connection",
                        (local && serial_allowed).then_some(Message::NewSerial)
                    ),
                    self.keyboard_tool(
                        Icon::Tab,
                        "New local shell profile",
                        local.then_some(Message::NewLocal)
                    ),
                ]
            ),
            container(rule::vertical(1)).height(44),
            tool_group(
                "Folder",
                [
                    self.keyboard_tool(
                        Icon::FolderAdd,
                        "New folder",
                        local.then_some(Message::NewGroup)
                    ),
                    self.keyboard_tool(
                        Icon::Rename,
                        "Rename folder",
                        group.then_some(Message::RenameGroup)
                    ),
                    self.keyboard_tool(
                        Icon::Undo,
                        "Undo folder move",
                        self.can_undo_folder_move()
                            .then_some(Message::UndoFolderMove)
                    ),
                    self.keyboard_tool(
                        Icon::Colors,
                        "Tab Color…",
                        group.then_some(Message::EditGroupColor)
                    ),
                    self.keyboard_tool(
                        Icon::Delete,
                        "Delete folder",
                        group.then_some(Message::DeleteGroup)
                    ),
                ]
            ),
            container(rule::vertical(1)).height(44),
            tool_group(
                "Import & export",
                [
                    self.keyboard_tool(
                        Icon::ImportConnections,
                        "Import connections…",
                        self.can_import_connections()
                            .then_some(Message::ImportConnections),
                    ),
                    self.keyboard_tool(
                        Icon::ExportConnections,
                        "Export connections…",
                        self.can_export_connections()
                            .then_some(Message::ExportConnections),
                    ),
                    self.keyboard_tool(
                        Icon::ExportOverview,
                        "Export overview…",
                        self.can_export_overview()
                            .then_some(Message::ExportOverview),
                    ),
                ],
            ),
            container(rule::vertical(1)).height(44),
            tool_group(
                "Teamwork",
                [
                    self.keyboard_tool(
                        Icon::Sync,
                        "Refresh Teamwork connections",
                        self.can_restore_teamwork()
                            .then_some(Message::RefreshTeamwork),
                    ),
                    self.keyboard_tool(
                        Icon::Restore,
                        "Restore hidden Teamwork connections…",
                        self.can_restore_teamwork()
                            .then_some(Message::RestoreTeamwork),
                    ),
                ],
            ),
            space::horizontal(),
            Icon::Search.widget(17, browsing),
            container(search)
                .width(Length::FillPortion(4))
                .max_width(320),
        ]
        .padding([7, 10])
        .spacing(8)
        .align_y(Alignment::End)
        .into()
    }

    fn sidebar<'a>(&'a self, zone: &DragZone<'a>) -> Element<'a, Message> {
        let shared_count = self.shared_entries().count();
        let mut items = column![
            sidebar_heading("Library"),
            self.scope_item(
                Scope::All,
                Icon::ViewList,
                "All connections",
                self.store.profile_ids().count() + shared_count,
                0
            ),
            self.scope_item(
                Scope::Favorites,
                Icon::Star,
                "Favorites",
                self.favorite_count(),
                0
            ),
            self.scope_item(
                Scope::Recent,
                Icon::Clock,
                "Recently used",
                self.recent_entries().len(),
                0
            ),
        ]
        .spacing(1);
        if self.open_counts.is_some() {
            items = items.push(
                self.scope_item(
                    Scope::Open,
                    Icon::Tab,
                    "Open now",
                    self.store
                        .profile_ids()
                        .filter(|id| self.open_count(*id) > 0)
                        .count()
                        + self
                            .shared_entries()
                            .filter(|entry| self.shared_open_count(entry.identity()) > 0)
                            .count(),
                    0,
                ),
            );
        }
        let counts = group_counts(&self.store, self.store.profile_ids());
        let mut folders: Vec<_> = self.store.groups().collect();
        folders.sort_by_cached_key(|path| path.to_lowercase());
        if !folders.is_empty() {
            items = items.push(sidebar_heading("Folders"));
            for path in folders {
                let item = self.scope_item(
                    Scope::Group(path.to_owned()),
                    Icon::Folder,
                    basename(path),
                    counts.get(path).copied().unwrap_or(0),
                    depth(path) - 1,
                );
                items = items.push(if self.can_move_folders() && !self.network_map.visible {
                    zone.item(item, None, Some(path))
                } else {
                    item
                });
            }
        }
        let mut tags = BTreeMap::new();
        for tag in self.library_tags() {
            tags.entry(tag.to_lowercase()).or_insert(tag);
        }
        if !tags.is_empty() {
            let chips = tags
                .into_iter()
                .fold(row![].spacing(6), |chips, (key, label)| {
                    let scope = Scope::Tag(key);
                    let id = format!("tag-{scope:?}");
                    let message = self.can_browse().then(|| {
                        Message::Scope(if self.scope == scope {
                            Scope::All
                        } else {
                            scope.clone()
                        })
                    });
                    chips.push(
                        self.navigation.action_with_label(
                            &id,
                            label,
                            button(chip(Icon::Tag, label))
                                .style(selectable(self.scope == scope))
                                .padding([3, 6])
                                .on_press_maybe(message.clone())
                                .into(),
                            message,
                        ),
                    )
                });
            items = items.push(sidebar_heading("Tags")).push(chips.wrap());
        }
        items = items
            .push(sidebar_heading("Teamwork"))
            .push(self.scope_item(
                Scope::Teamwork,
                Icon::Teamwork,
                "Teamwork connections",
                shared_count,
                0,
            ));
        scrollable(items.padding(iced::Padding {
            top: 6.0,
            bottom: 10.0,
            left: 6.0,
            right: 6.0,
        }))
        .id(self.navigation.sidebar.clone())
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn scope_item<'a>(
        &self,
        scope: Scope,
        icon: Icon,
        label: &'a str,
        count: usize,
        indent: usize,
    ) -> Element<'a, Message> {
        let message = self.can_browse().then_some(Message::Scope(scope.clone()));
        let key = format!("scope-{scope:?}");
        let content = button(
            row![
                icon.widget(17, true),
                text(label)
                    .size(14)
                    .width(Length::Fill)
                    .wrapping(text::Wrapping::None),
                text(count.to_string()).size(12).style(text::secondary),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .style(selectable(self.scope == scope))
        .width(Length::Fill)
        .padding(iced::Padding {
            top: 4.0,
            bottom: 4.0,
            left: 8.0 + indent as f32 * 16.0,
            right: 8.0,
        })
        .clip(true)
        .on_press_maybe(message.clone())
        .into();
        self.navigation
            .action_with_label(&key, label, content, message)
    }

    fn results<'a>(
        &'a self,
        zone: &DragZone<'a>,
        choices: &ViewChoices<'_>,
    ) -> Element<'a, Message> {
        let entries = self.visible_entries();
        let count = entries.len();
        let scope = match &self.scope {
            Scope::All => "All connections",
            Scope::Favorites => "Favorites",
            Scope::Recent => "Recently used",
            Scope::Open => "Open now",
            Scope::Teamwork => "Teamwork connections",
            Scope::Group(path) => basename(path),
            Scope::Tag(tag) => self
                .library_tags()
                .find(|entry| entry.to_lowercase() == *tag)
                .unwrap_or(tag.as_str()),
        };
        let summary = row![
            container(
                text(scope)
                    .size(15)
                    .font(dialog_design::ui_font(iced::font::Weight::Bold))
                    .wrapping(text::Wrapping::None)
            )
            .clip(true),
            text(format!(
                "{count} {}",
                if count == 1 {
                    "connection"
                } else {
                    "connections"
                }
            ))
            .size(13)
            .style(text::secondary),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .wrap()
        .vertical_spacing(2);
        let header = row![
            container(summary).width(Length::Fill),
            row![
                self.navigation.action(
                    "List",
                    button(
                        row![
                            Icon::ViewList.widget(14, self.can_browse()),
                            text("List").size(13)
                        ]
                        .spacing(4)
                        .align_y(Alignment::Center)
                    )
                    .style(move |theme, status| dialog_design::segment(
                        theme,
                        status,
                        !self.network_map.visible
                    ))
                    .on_press_maybe(self.can_browse().then_some(Message::MapView(false)))
                    .into(),
                    self.can_browse().then_some(Message::MapView(false))
                ),
                self.navigation.action(
                    "Map",
                    button(
                        row![
                            Icon::ViewMap.widget(14, self.can_browse()),
                            text("Map").size(13)
                        ]
                        .spacing(4)
                        .align_y(Alignment::Center)
                    )
                    .style(move |theme, status| dialog_design::segment(
                        theme,
                        status,
                        self.network_map.visible
                    ))
                    .on_press_maybe(self.can_browse().then_some(Message::MapView(true)))
                    .into(),
                    self.can_browse().then_some(Message::MapView(true))
                ),
            ]
            .spacing(1),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .padding([10, 12]);
        let mut body = column![header].height(Length::Fill);
        if self.scope == Scope::Teamwork
            && let Some(draft) = &self.teamwork_auth
        {
            body = body.push(
                container(
                    scrollable(self.teamwork_auth_bar(draft, choices)).height(Length::Shrink),
                )
                .max_height(200),
            );
        }
        if self.network_map.visible {
            return body.push(self.network_map_view(count)).into();
        }
        let rows = self.visible_rows(entries);
        let has_rows = !rows.is_empty();
        let mut list = column![].spacing(1);
        for entry in rows {
            let key = entry.key();
            let (source, folder) = match &entry {
                VisualRow::Connection(connection, _) => {
                    (Some(MovableProfile::Ssh(connection.id)), None)
                }
                VisualRow::Serial(profile, _) => (Some(MovableProfile::Serial(profile.id)), None),
                VisualRow::Group { path, .. } => (None, Some(*path)),
                _ => (None, None),
            };
            let row = match &entry {
                VisualRow::Connection(connection, indent) => {
                    self.connection_row(connection, *indent)
                }
                VisualRow::Serial(profile, indent) => self.serial_row(profile, *indent),
                VisualRow::Telnet(profile, indent) => self.telnet_row(profile, *indent),
                VisualRow::Local(profile, indent) => self.local_row(profile, *indent),
                VisualRow::Shared(entry, indent) => self.shared_row(entry, *indent),
                VisualRow::Group {
                    path,
                    indent,
                    count,
                    collapsed,
                } => self.group_row(path, *indent, *count, *collapsed),
                VisualRow::SharedGroup {
                    path,
                    indent,
                    count,
                    collapsed,
                } => self.shared_group_row(path, *indent, *count, *collapsed),
            };
            let row = self.navigation.row(&key, row);
            let row = self.accessible_result(&entry, key, row);
            list = list.push(
                if self.can_move_folders() && (source.is_some() || folder.is_some()) {
                    zone.item(row, source, folder)
                } else {
                    row
                },
            );
        }
        if !has_rows {
            list = list.push(
                container(
                    text(if self.query.trim().is_empty() {
                        "No connections in this view."
                    } else {
                        "No matching connections."
                    })
                    .size(14)
                    .style(text::secondary),
                )
                .padding(12),
            );
        }
        let list = scrollable(list.padding(iced::Padding {
            bottom: 12.0,
            ..Default::default()
        }))
        .id(self.navigation.viewport.clone())
        .width(Length::Fill)
        .height(Length::Fill)
        .into();
        let list = if self.scope == Scope::Teamwork {
            list
        } else {
            self.tree_context_view(&RowKey::Empty, list)
        };
        body.push(self.keyboard_tree(list)).into()
    }

    fn group_row<'a>(
        &'a self,
        path: &'a str,
        indent: usize,
        count: usize,
        collapsed: bool,
    ) -> Element<'a, Message> {
        let row_key = RowKey::Group(path.to_owned());
        let base = row![
            space::horizontal().width((10 + indent * 20) as u32),
            button(if collapsed { "▸" } else { "▾" })
                .style(button::text)
                .padding(2)
                .on_press_maybe(
                    self.can_browse()
                        .then(|| Message::ToggleGroup(path.to_owned()))
                ),
            button(
                row![
                    Icon::Folder.widget(17, true),
                    text(basename(path)).size(15),
                    text(count.to_string()).size(12).style(text::secondary),
                    self.store.group_color(path).map(|color| tooltip(
                        text("●").color(color.color()),
                        text(format!("Tab color of this folder · {color}")),
                        tooltip::Position::Bottom,
                    )),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
            )
            .style(selectable(self.selection.contains(&row_key)))
            .width(Length::Fill)
            .on_press_maybe(
                self.can_browse()
                    .then(|| Message::SelectGroup(path.to_owned()))
            ),
        ]
        .align_y(Alignment::Center)
        .into();
        self.tree_context_view(&row_key, base)
    }

    fn connection_row<'a>(
        &'a self,
        connection: &'a Connection,
        indent: usize,
    ) -> Element<'a, Message> {
        let blocked = connection.blocked_server(&self.server_access);
        let name = text(&connection.name)
            .size(15)
            .wrapping(text::Wrapping::None);
        let name = if blocked.is_some() {
            name.style(text::secondary)
        } else {
            name
        };
        let mut line = row![
            space::horizontal().width((10 + indent * 20) as u32),
            server_tile(self.connection_badge(connection.id), 20, 29, 15),
            column![
                name,
                text(address(connection))
                    .size(13)
                    .style(text::secondary)
                    .wrapping(text::Wrapping::None),
            ]
            .spacing(1),
        ]
        .spacing(9)
        .align_y(Alignment::Center);
        if !connection.tag.is_empty() {
            line = line.push(chip(Icon::Tag, &connection.tag));
        }
        if connection.jump.is_some() {
            line = line.push(Icon::Jump.widget(16, true));
        }
        if connection.tunnels.iter().any(|tunnel| tunnel.enabled) {
            line = line.push(Icon::Tunnel.widget(16, true));
        }
        if self.store.is_favorite(connection.id) {
            line = line.push(Icon::Star.widget(16, true));
        }
        if let Some((host, port)) = blocked {
            line = line.push(blocked_server_badge(host, port));
        }
        let open = self.open_count(connection.id);
        if open > 0 {
            line = line.push(text(format!("{open} open")).size(12));
        }
        let base = button(line)
            .width(Length::Fill)
            .padding([5, 8])
            .clip(true)
            .style(selectable(
                self.selection.contains(&RowKey::Connection(connection.id)),
            ))
            .on_press_maybe(self.can_browse().then_some(Message::Select(connection.id)))
            .into();
        self.tree_context_view(&RowKey::Connection(connection.id), base)
    }

    fn inspector(&self, choices: &ViewChoices<'_>) -> Element<'_, Message> {
        if self.editor_title().is_some() {
            return container(text("Connection editor is open.").style(text::secondary))
                .padding(16)
                .width(Length::Fill)
                .into();
        }
        let contents = if self.confirming_close {
            column![
                text("Discard unsaved changes?").size(21),
                self.navigation
                    .prompt_button("Keep editing", PromptAction::KeepEditing, true),
                self.navigation.prompt_button(
                    "Discard and close",
                    PromptAction::DiscardAndClose,
                    true
                ),
            ]
            .spacing(10)
            .into()
        } else if self.busy {
            text("Updating connection profiles…").into()
        } else if !self.confirming_teamwork_hide.is_empty() {
            let count = self.confirming_teamwork_hide.len();
            let title = if count == 1 {
                "Hide this Teamwork connection?".into()
            } else {
                format!("Hide {count} Teamwork connections?")
            };
            column![
                text(title).size(21),
                text("You can restore hidden connections from the Teamwork toolbar.").size(14),
                row![
                    self.navigation
                        .prompt_button("Cancel", PromptAction::Hide(false), true),
                    self.navigation
                        .prompt_button("Hide locally", PromptAction::Hide(true), true),
                ]
                .spacing(8),
            ]
            .spacing(10)
            .into()
        } else if !self.confirming_delete.is_empty() {
            column![
                text(format!(
                    "Delete {} selected connection(s)?",
                    self.confirming_delete.len()
                ))
                .size(21),
                row![
                    self.navigation
                        .prompt_button("Cancel", PromptAction::Delete(false), true),
                    self.navigation.prompt_button(
                        "Delete profile",
                        PromptAction::Delete(true),
                        true
                    ),
                ]
                .spacing(8),
            ]
            .spacing(10)
            .into()
        } else if let Some(prompt) = self.tree_context_prompt() {
            prompt
        } else if let Some(dialog) = &self.folder {
            folder_dialog(dialog, &self.store, choices.isolation, &self.navigation)
        } else if let Some(path) = self.selection.single_group() {
            self.group_inspector(path)
        } else if let Some(connection) = self.single_connection() {
            self.connection_inspector(connection, choices)
        } else if let Some(entry) = self.selected_shared() {
            let endpoint = &entry.connection.login.endpoint;
            let blocked = entry.connection.blocked_server(&self.server_access);
            let open = self.shared_open_count(entry.identity());
            column![
                text(&entry.connection.name).size(21),
                row![Icon::Teamwork.widget(17, true), text("Shared (Teamwork)")].spacing(6),
                text(format!(
                    "{}@{}:{}",
                    endpoint.username, endpoint.host, endpoint.port
                )),
                text(format!("Source  {}", entry.source())).size(13),
                blocked.map(|(host, port)| text(server_policy_note(host, port)).size(13)),
                row![
                    button("Connect")
                        .on_press_maybe(blocked.is_none().then_some(Message::Connect(false))),
                    favorite_tool(self.store.is_teamwork_favorite(entry.identity()), true),
                    tool(
                        Icon::Delete,
                        "Hide Teamwork connection",
                        Some(Message::Delete),
                    ),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
                usage_section(
                    "SOURCE USAGE · 14 DAYS",
                    Some(&entry.usage_history),
                    entry.use_count,
                    entry.last_used_at.unwrap_or_default(),
                    open,
                ),
            ]
            .spacing(10)
            .into()
        } else if let Some(profile) = self.single_telnet() {
            let blocked = !self.server_access.allows(&profile.host, profile.port);
            column![
                text(profile.display_name()).size(22),
                text("Telnet (plaintext)").size(13),
                fact("Host", profile.host.clone()),
                fact("Port", profile.port.to_string()),
                self.store
                    .group_of(profile.id)
                    .map(|group| fact("Folder", group.to_owned())),
                self.profile_tag(profile.id)
                    .filter(|tag| !tag.is_empty())
                    .map(|tag| fact("Tag", tag.to_owned())),
                blocked.then(|| text(server_policy_note(&profile.host, profile.port)).size(13)),
                row![
                    button("Connect").on_press_maybe(
                        (choices.telnet_allowed && !blocked).then_some(Message::Connect(false))
                    ),
                    tool(Icon::Edit, "Edit", Some(Message::EditSelected)),
                    favorite_tool(self.store.is_favorite(profile.id), true),
                ]
                .spacing(7),
                self.usage_section(profile.id),
            ]
            .spacing(9)
            .into()
        } else if let Some(profile) = self.single_local() {
            let folder = self
                .store
                .group_of(profile.id)
                .and_then(|path| self.store.inherited_group_isolation(path));
            let (isolation, source) = profile.isolation.resolve(
                choices.local_isolation_default,
                folder,
                choices.isolation.1,
            );
            let program = profile
                .command
                .as_ref()
                .and_then(|argv| argv.first().map(String::as_str))
                .or_else(|| profile.shell.preset_title())
                .unwrap_or("System default");
            column![
                row![tile(Icon::Tab, 28, 50), text(&profile.name).size(21)]
                    .spacing(10)
                    .align_y(Alignment::Center),
                fact("Program", program.to_owned()),
                profile
                    .working_directory
                    .as_ref()
                    .map(|directory| fact("Starting directory", directory.display().to_string())),
                fact(
                    "Emulation",
                    profile.profile().unwrap_or_default().to_string()
                ),
                fact("Isolation", format!("{isolation} · {source}")),
                self.store
                    .group_of(profile.id)
                    .map(|group| fact("Folder", group.to_owned())),
                self.profile_tag(profile.id)
                    .filter(|tag| !tag.is_empty())
                    .map(|tag| fact("Tag", tag.to_owned())),
                self.native_launch_actions(),
                favorite_tool(self.store.is_favorite(profile.id), self.can_browse()),
                self.java_favorite_review(profile.id),
                self.usage_section(profile.id),
            ]
            .spacing(10)
            .into()
        } else if let Some(profile) = self.single_serial() {
            column![
                row![
                    tile(Icon::Serial, 28, 50),
                    text(profile.display_name()).size(21)
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                text(format!(
                    "Serial port  {}",
                    profile.connection.device.display()
                ))
                .size(14),
                text(format!("Line  {}", profile.line())).size(14),
                self.native_launch_actions(),
                self.store
                    .group_of(profile.id)
                    .map(|group| fact("Folder", group.to_owned())),
                (!profile.tag.is_empty()).then(|| fact("Tag", profile.tag.clone())),
                text(format!(
                    "Emulation  {}",
                    profile.profile().unwrap_or_default()
                ))
                .size(14),
                row![
                    favorite_tool(self.store.is_favorite(profile.id), self.can_browse()),
                    button(if profile.pinned { "Unpin" } else { "Pin" })
                        .on_press_maybe(self.can_browse().then_some(Message::ToggleSerialPin)),
                ]
                .spacing(6),
                self.java_favorite_review(profile.id),
                self.usage_section(profile.id),
            ]
            .spacing(10)
            .into()
        } else {
            column![
                text("Inspector").size(20),
                text("Select a connection or folder to see its details.")
                    .size(14)
                    .style(text::secondary),
            ]
            .spacing(10)
            .into()
        };
        container(self.navigation.prompt_root(contents))
            .padding(16)
            .width(Length::Fill)
            .into()
    }

    fn native_launch_actions(&self) -> Element<'_, Message> {
        column![
            button("Connect").on_press_maybe(self.can_browse().then_some(Message::Connect(false))),
            button("Connect in New Window")
                .style(button::secondary)
                .on_press_maybe(self.can_browse().then_some(Message::ConnectInNewWindow)),
        ]
        .spacing(6)
        .into()
    }

    fn usage_section(&self, id: u64) -> Element<'static, Message> {
        usage_section(
            "USAGE · 14 DAYS",
            self.store.usage_history(id),
            self.store.use_count(id).unwrap_or_default(),
            self.store.last_used_at(id),
            self.open_count(id),
        )
    }

    fn shared_group_row<'a>(
        &'a self,
        path: &'a str,
        indent: usize,
        count: usize,
        collapsed: bool,
    ) -> Element<'a, Message> {
        let key = path.to_lowercase();
        let row_key = RowKey::SharedGroup(key.clone());
        let (icon, label) = if path.is_empty() {
            (Icon::Teamwork, "Teamwork connections")
        } else {
            (Icon::Folder, basename(path))
        };
        let base = row![
            space::horizontal().width((10 + indent * 20) as u32),
            button(if collapsed { "▸" } else { "▾" })
                .style(button::text)
                .padding(2)
                .on_press_maybe(
                    self.can_browse()
                        .then(|| Message::ToggleSharedGroup(key.clone()))
                ),
            button(
                row![
                    icon.widget(17, true),
                    text(label).size(15).wrapping(text::Wrapping::None),
                    text(count.to_string()).size(12).style(text::secondary),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
            )
            .style(selectable(self.selection.contains(&row_key)))
            .clip(true)
            .width(Length::Fill)
            .on_press_maybe(self.can_browse().then_some(Message::SelectSharedGroup(key))),
        ]
        .align_y(Alignment::Center)
        .into();
        self.tree_context_view(&row_key, base)
    }

    fn shared_row<'a>(&'a self, entry: &'a teamwork::Entry, indent: usize) -> Element<'a, Message> {
        let endpoint = &entry.connection.login.endpoint;
        let key = RowKey::Shared(entry.identity.clone());
        let blocked = entry.connection.blocked_server(&self.server_access);
        let open = self.shared_open_count(entry.identity());
        let name = text(&entry.connection.name)
            .size(15)
            .wrapping(text::Wrapping::None);
        let name = if blocked.is_some() {
            name.style(text::secondary)
        } else {
            name
        };
        let base = button(
            row![
                tile(Icon::Teamwork, 20, 29),
                column![
                    name,
                    text(format!("{}@{}", endpoint.username, endpoint.host))
                        .size(13)
                        .style(text::secondary)
                        .wrapping(text::Wrapping::None),
                ]
                .spacing(1),
                (!entry.connection.tag.is_empty()).then(|| chip(Icon::Tag, &entry.connection.tag)),
                self.store
                    .is_teamwork_favorite(entry.identity())
                    .then(|| Icon::Star.widget(16, true)),
                (open > 0).then(|| text(format!("{open} open")).size(12)),
                blocked.map(|(host, port)| blocked_server_badge(host, port)),
            ]
            .align_y(Alignment::Center)
            .spacing(9),
        )
        .width(Length::Fill)
        .padding(iced::Padding {
            top: 5.0,
            bottom: 5.0,
            left: 18.0 + indent as f32 * 20.0,
            right: 18.0,
        })
        .clip(true)
        .style(selectable(self.selection.contains(&key)))
        .on_press_maybe(
            self.can_browse()
                .then(|| Message::SelectShared(entry.identity.clone())),
        )
        .into();
        self.tree_context_view(&key, base)
    }

    fn editor_group_row<Msg: Clone + 'static>(
        &self,
        edit: fn(Option<String>) -> Msg,
    ) -> Element<'_, Msg> {
        row![
            text("Folder").size(14),
            self.editor_group_picker(edit, None)
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
    }

    fn editor_group_picker<Msg: Clone + 'static>(
        &self,
        edit: fn(Option<String>) -> Msg,
        keyboard: Option<iced::widget::Id>,
    ) -> Element<'_, Msg> {
        let options: Vec<_> = std::iter::once(GroupChoice(None))
            .chain(
                self.store
                    .groups()
                    .map(|path| GroupChoice(Some(path.to_owned()))),
            )
            .collect();
        let selected = GroupChoice(self.draft_group.clone());
        let picker = pick_list(options, Some(selected), move |choice: GroupChoice| {
            edit(choice.0)
        });
        if let Some(id) = keyboard {
            super::form::PickerControl::Folder
                .bind(
                    picker
                        .width(300)
                        .keyboard_navigation(id)
                        .accessibility_key(|choice| choice.0.clone().unwrap_or_default()),
                )
                .into()
        } else {
            picker.width(Length::Fill).into()
        }
    }

    fn serial_row<'a>(&'a self, profile: &'a SerialProfile, indent: usize) -> Element<'a, Message> {
        let key = RowKey::Serial(profile.id);
        let mut line = row![
            space::horizontal().width((10 + indent * 20) as u32),
            tile(Icon::Serial, 20, 29),
            column![
                text(profile.display_name())
                    .size(15)
                    .wrapping(text::Wrapping::None),
                text(format!(
                    "{} · {}",
                    profile.connection.device.display(),
                    profile.line()
                ))
                .size(13)
                .style(text::secondary)
                .wrapping(text::Wrapping::None),
            ]
            .spacing(1),
        ]
        .spacing(9)
        .align_y(Alignment::Center);
        if !profile.tag.is_empty() {
            line = line.push(chip(Icon::Tag, &profile.tag));
        }
        if self.store.is_favorite(profile.id) {
            line = line.push(Icon::Star.widget(16, true));
        }
        if profile.pinned {
            line = line.push(text("Pinned").size(12));
        }
        let open = self.open_count(profile.id);
        if open > 0 {
            line = line.push(text(format!("{open} open")).size(12));
        }
        let base = button(line)
            .width(Length::Fill)
            .padding([5, 8])
            .clip(true)
            .style(selectable(self.selection.contains(&key)))
            .on_press_maybe(
                self.can_browse()
                    .then_some(Message::SelectSerial(profile.id)),
            )
            .into();
        self.tree_context_view(&key, base)
    }

    fn telnet_row(
        &self,
        profile: &crate::connection_store::TelnetProfile,
        indent: usize,
    ) -> Element<'_, Message> {
        let key = RowKey::Telnet(profile.id);
        let open = self.open_count(profile.id);
        let line = row![
            space::horizontal().width((10 + indent * 20) as u32),
            tile(Icon::Tab, 20, 29),
            column![
                text(profile.display_name())
                    .size(15)
                    .wrapping(text::Wrapping::None),
                text("Telnet (plaintext)").size(13).style(text::secondary),
            ]
            .spacing(1),
            self.profile_tag(profile.id)
                .filter(|tag| !tag.is_empty())
                .map(|tag| chip(Icon::Tag, tag)),
            self.store
                .is_favorite(profile.id)
                .then(|| Icon::Star.widget(16, true)),
            (open > 0).then(|| text(format!("{open} open")).size(12)),
        ]
        .spacing(9)
        .align_y(Alignment::Center);
        let base = button(line)
            .width(Length::Fill)
            .padding([5, 8])
            .clip(true)
            .style(selectable(self.selection.contains(&key)))
            .on_press_maybe(
                self.can_browse()
                    .then_some(Message::SelectTelnet(profile.id)),
            )
            .into();
        self.tree_context_view(&key, base)
    }

    fn local_row<'a>(&'a self, profile: &'a LocalProfile, indent: usize) -> Element<'a, Message> {
        let key = RowKey::Local(profile.id);
        let open = self.open_count(profile.id);
        let line = row![
            space::horizontal().width((10 + indent * 20) as u32),
            tile(Icon::Tab, 20, 29),
            column![
                text(&profile.name).size(15).wrapping(text::Wrapping::None),
                text("Local shell").size(13).style(text::secondary),
            ]
            .spacing(1),
            self.profile_tag(profile.id)
                .filter(|tag| !tag.is_empty())
                .map(|tag| chip(Icon::Tag, tag)),
            self.store
                .is_favorite(profile.id)
                .then(|| Icon::Star.widget(16, true)),
            (open > 0).then(|| text(format!("{open} open")).size(12)),
        ]
        .spacing(9)
        .align_y(Alignment::Center);
        let base = button(line)
            .width(Length::Fill)
            .padding([5, 8])
            .clip(true)
            .style(selectable(self.selection.contains(&key)))
            .on_press_maybe(
                self.can_browse()
                    .then_some(Message::SelectLocal(profile.id)),
            )
            .into();
        self.tree_context_view(&key, base)
    }

    fn group_inspector<'a>(&self, path: &'a str) -> Element<'a, Message> {
        column![
            row![
                tile(Icon::Folder, 28, 50),
                column![
                    text(basename(path)).size(22),
                    text(path).size(13).style(text::secondary),
                ]
                .spacing(4)
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            row![
                tool(Icon::FolderAdd, "New subfolder", Some(Message::NewGroup)),
                tool(Icon::Rename, "Rename folder", Some(Message::RenameGroup)),
                tool(Icon::Colors, "Tab Color…", Some(Message::EditGroupColor)),
                tool(Icon::Delete, "Delete folder", Some(Message::DeleteGroup)),
            ]
            .spacing(6),
            heading("FOLDER"),
            row![
                fact(
                    "Session isolation",
                    self.store.inherited_group_isolation(path).map_or_else(
                        || "Global Settings".into(),
                        |(source, level)| format!("{level} · Folder {source}")
                    )
                ),
                button("Edit isolation…")
                    .style(button::secondary)
                    .on_press(Message::EditGroupIsolation),
            ]
            .spacing(8),
            self.store
                .inherited_group_color(path)
                .map(|(source, color)| {
                    fact(
                        "Tab color",
                        if source == path {
                            color.to_string()
                        } else {
                            format!("{color} · From {source}")
                        },
                    )
                }),
            fact("Connections", self.folder_profile_count(path).to_string()),
            fact(
                "Subfolders",
                self.store
                    .groups()
                    .filter(|group| group
                        .rsplit_once('/')
                        .is_some_and(|(parent, _)| parent == path))
                    .count()
                    .to_string()
            ),
        ]
        .spacing(12)
        .into()
    }

    fn connection_inspector<'a>(
        &'a self,
        entry: &'a Connection,
        choices: &ViewChoices<'_>,
    ) -> Element<'a, Message> {
        let keys = choices.keys;
        let browsing = self.can_browse();
        let blocked = entry.blocked_server(&self.server_access);
        let connect = browsing && blocked.is_none();
        let id = entry.id;
        let badge = self.connection_badge(id);
        let mut chips = row![].spacing(6);
        if let Some(group) = self.store.group_of(entry.id) {
            chips = chips.push(chip(Icon::Folder, basename(group)));
        } else {
            chips = chips.push(chip(Icon::Folder, "No folder"));
        }
        if !entry.tag.is_empty() {
            chips = chips.push(chip(Icon::Tag, &entry.tag));
        }
        let sign_in = match &entry.login.auth {
            Auth::Prompt => "Password, asked when connecting",
            Auth::KeyboardInteractive => "Keyboard-interactive",
            Auth::VaultPassword(_) => "Vault password",
            Auth::KeyFile { .. } => "SSH private key",
            Auth::TemporaryKey { .. } => "Temporary SSH key",
            Auth::StoredKey(id) => keys
                .iter()
                .find(|key| key.id == *id)
                .map_or("Registered key unavailable", |key| &key.name),
            Auth::Configured {
                method,
                credential,
                key,
            } => match method {
                crate::connection_store::AuthMethod::Password if credential.is_some() => {
                    "Vault password"
                }
                crate::connection_store::AuthMethod::Password => "Password, asked when connecting",
                crate::connection_store::AuthMethod::KeyboardInteractive => "Keyboard-interactive",
                crate::connection_store::AuthMethod::PublicKey => key
                    .and_then(|id| keys.iter().find(|key| key.id == id))
                    .map_or("Choose a registered key when connecting", |key| &key.name),
            },
        }
        .to_owned();
        let favorite = self.store.is_favorite(entry.id);
        let (isolation, source) =
            self.store
                .connection_isolation(entry, choices.isolation.0, None, choices.isolation.1);
        let mut route = row![text("This computer").size(13), text("→").size(13)].spacing(7);
        if let Some(jump) = &entry.jump {
            route = route
                .push(Icon::Jump.widget(16, true))
                .push(text(jump.endpoint.label()).size(13))
                .push(text("→").size(13));
        }
        route = route.push(text(&entry.name).size(13));
        let mut body = column![
            row![
                server_tile(badge, 27, 48, 24),
                column![
                    text(&entry.name)
                        .size(18)
                        .font(dialog_design::ui_font(iced::font::Weight::Bold)),
                    chips.wrap()
                ]
                .spacing(4),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            row![
                button(
                    row![Icon::Connect.widget(15, connect), text("Connect").size(14)]
                        .spacing(6)
                        .align_y(Alignment::Center)
                )
                .on_press_maybe(connect.then_some(Message::Connect(false))),
                tool(
                    Icon::Sftp,
                    "Open SFTP",
                    connect.then_some(Message::Connect(true))
                ),
                tool(
                    Icon::Edit,
                    "Edit connection",
                    browsing.then_some(Message::EditSelected)
                ),
                tool(
                    Icon::Duplicate,
                    "Duplicate connection",
                    browsing.then_some(Message::Duplicate)
                ),
                favorite_tool(favorite, browsing),
            ]
            .spacing(5)
            .wrap(),
            button("Connect in New Window")
                .style(dialog_design::secondary_button)
                .on_press_maybe(connect.then_some(Message::ConnectInNewWindow)),
            blocked.map(|(host, port)| text(server_policy_note(host, port)).size(13)),
            heading("CONNECTION"),
            column![
                fact("Host", &entry.login.endpoint.host),
                fact("User", &entry.login.endpoint.username),
                fact("Port", entry.login.endpoint.port.to_string()),
                fact("Protocol", "SSH over TCP/IP"),
                fact("Sign-in", sign_in),
                fact("Terminal", entry.emulation.as_str()),
            ]
            .spacing(4),
            self.java_favorite_review(id),
            heading("ROUTE"),
            route.wrap(),
            heading("SECURITY"),
            fact("Isolation", format!("{isolation} · {source}")),
            fact("Host key", "Verify before authentication"),
        ]
        .spacing(6);
        if !entry.tunnels.is_empty() {
            body = body.push(heading("SSH TUNNELS"));
            for tunnel in &entry.tunnels {
                body = body.push(fact(
                    if tunnel.enabled {
                        "Enabled"
                    } else {
                        "Disabled"
                    },
                    format!("{} {}", tunnel.rule.label(), tunnel.description),
                ));
            }
        }
        body = body.push(self.usage_section(entry.id));
        let name = self
            .quick
            .as_ref()
            .map_or(entry.name.as_str(), |quick| &quick.name);
        let tag = self
            .quick
            .as_ref()
            .map_or(entry.tag.as_str(), |quick| &quick.tag);
        let mut name_field = text_input("Connection name", name)
            .id(self.navigation.field_id("quick-name"))
            .size(13)
            .style(dialog_design::form_input)
            .on_input(Message::QuickName);
        let mut tag_field = text_input("Optional tag", tag)
            .id(self.navigation.field_id("quick-tag"))
            .size(13)
            .style(dialog_design::form_input)
            .on_input(Message::QuickTag);
        if !self.draft_conflict {
            name_field =
                name_field.on_submit_maybe(self.navigation.prompt_message(PromptAction::SaveQuick));
            tag_field =
                tag_field.on_submit_maybe(self.navigation.prompt_message(PromptAction::SaveQuick));
        }
        body = body
            .push(heading("QUICK EDIT (ENTER APPLIES)"))
            .push(row![text("Name").size(13).width(72), name_field].align_y(Alignment::Center))
            .push(row![text("Tag").size(13).width(72), tag_field].align_y(Alignment::Center));
        if self.quick.is_some() {
            body = body.push(self.navigation.prompt_button(
                "Discard quick edits",
                PromptAction::CancelQuick,
                true,
            ));
        }
        body.push(self.store.java_badge_hint(id).map(|hint| {
            column![
                text("Review imported Java OS symbol").size(14),
                text(hint.name.as_deref().unwrap_or(&hint.reference)).size(13),
                hint.name.as_ref().map(|_| text(&hint.reference).size(12)),
                hint.file
                    .as_ref()
                    .map(|file| text(format!("Original image: {file}")).size(13)),
                text("Choose a local symbol, or add an image through Manage symbols.").size(13),
            ]
            .spacing(4)
        }))
        .push(os_badge::picker(
            badge,
            &self.custom_badges,
            self.badge_picker == Some(id),
            browsing.then_some(Message::ToggleOsBadgePicker(id)),
            browsing.then_some(Message::ManageOsBadges),
            move |badge| Message::SetOsBadge(id, badge),
        ))
        .into()
    }

    fn java_favorite_review(&self, id: u64) -> Option<Element<'_, Message>> {
        self.store.has_java_favorite(id).then(|| {
            let enabled = self.can_browse();
            column![
                text("This profile was a favorite in the Java backup.").size(13),
                row![
                    button("Add to Favorites")
                        .on_press_maybe(enabled.then_some(Message::ReviewJavaFavorite(id, true))),
                    button("Dismiss")
                        .on_press_maybe(enabled.then_some(Message::ReviewJavaFavorite(id, false))),
                ]
                .spacing(6),
            ]
            .spacing(4)
            .into()
        })
    }
}

fn group_counts(store: &Store, ids: impl Iterator<Item = u64>) -> BTreeMap<&str, usize> {
    let mut counts = BTreeMap::new();
    for id in ids {
        let mut parent = store.group_of(id);
        while let Some(path) = parent {
            *counts.entry(path).or_default() += 1;
            parent = path.rsplit_once('/').map(|(parent, _)| parent);
        }
    }
    counts
}

#[derive(Clone, PartialEq, Eq)]
struct GroupChoice(Option<String>);

impl std::fmt::Display for GroupChoice {
    fn fmt(&self, fmt: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fmt.write_str(self.0.as_deref().unwrap_or("No folder"))
    }
}

fn folder_dialog<'a>(
    dialog: &'a FolderDialog,
    store: &'a Store,
    isolation: (IsolationLevel, IsolationLevel),
    navigation: &Navigation,
) -> Element<'a, Message> {
    let (title, hint, name, action) = match dialog {
        FolderDialog::Create { parent, name } => (
            "New folder",
            parent.as_ref().map(|path| format!("Inside {path}")),
            Some(name.as_str()),
            "Create",
        ),
        FolderDialog::Rename { path, name } => (
            "Rename folder",
            Some(path.clone()),
            Some(name.as_str()),
            "Rename",
        ),
        FolderDialog::Delete { path, count } => (
            "Delete folder?",
            Some(format!(
                "Delete {path}, its subfolders, and {count} saved connection(s)?"
            )),
            None,
            "Delete folder",
        ),
        FolderDialog::Color {
            path,
            draft,
            imported,
            ..
        } => {
            return folder_color_dialog(path, draft, imported.as_ref(), store, navigation);
        }
        FolderDialog::Isolation {
            path,
            draft,
            imported,
            ..
        } => {
            let inherited = path
                .rsplit_once('/')
                .and_then(|(parent, _)| store.inherited_group_isolation(parent));
            let (level, source) =
                resolve_isolation(isolation.0, inherited, draft.0, None, false, isolation.1);
            let source = match source {
                IsolationSource::Connection => "This folder".into(),
                source => source.to_string(),
            };
            return column![
                text("Folder session isolation").size(22),
                text(path),
                pick_list(IsolationChoice::ALL, Some(*draft), Message::GroupIsolation)
                    .keyboard_navigation(navigation.field_id("isolation")),
                text(format!("Effective isolation · {level} · {source}")).size(13),
                (!store.java_group_isolation().is_empty()).then(|| column![
                    text("Isolation from a Java backup").size(14),
                    pick_list(
                        store
                            .java_group_isolation()
                            .iter()
                            .cloned()
                            .collect::<Vec<_>>(),
                        imported.clone(),
                        Message::PickJavaGroupIsolation
                    )
                    .placeholder("Choose an imported folder setting")
                    .keyboard_navigation(navigation.field_id("imported-isolation")),
                    text("Save applies the selected level to this folder.").size(13),
                ]
                .spacing(5)),
                row![
                    navigation.prompt_button("Cancel", PromptAction::CancelFolder, true),
                    navigation.prompt_button("Save", PromptAction::CommitFolder, true),
                ]
                .spacing(8),
            ]
            .spacing(10)
            .into();
        }
    };
    let mut contents = column![text(title).size(22)].spacing(10);
    if let Some(hint) = hint {
        contents = contents.push(text(hint).size(14));
    }
    if let Some(name) = name {
        contents = contents.push(
            text_input("Folder name", name)
                .id(navigation.field_id("folder-name"))
                .on_input(Message::GroupName)
                .on_submit_maybe(navigation.prompt_message(PromptAction::CommitFolder)),
        );
    }
    contents
        .push(
            row![
                navigation.prompt_button("Cancel", PromptAction::CancelFolder, true),
                navigation.prompt_button(
                    action,
                    PromptAction::CommitFolder,
                    name.is_none_or(|name| !name.trim().is_empty())
                ),
            ]
            .spacing(8),
        )
        .into()
}

fn folder_color_dialog<'a>(
    path: &str,
    draft: &'a ColorDraft,
    imported: Option<&JavaGroupColor>,
    store: &Store,
    navigation: &Navigation,
) -> Element<'a, Message> {
    let inherited = store.ancestor_group_color(path);
    let suggestions = store.java_group_colors();
    column![
        text("Folder Tab Color").size(22),
        text(format!("Tab color of the folder \"{path}\"")),
        (!suggestions.is_empty()).then(|| {
            pick_list(
                suggestions.iter().cloned().collect::<Vec<_>>(),
                imported.cloned(),
                Message::PickJavaGroupColor,
            )
            .placeholder("Choose an imported Java folder color…")
            .keyboard_navigation(navigation.field_id("imported-color"))
            .width(Length::Fill)
        }),
        draft.view(
            "Mark the tabs of this folder's connections with a color",
            Message::GroupColorEnabled,
            Message::GroupColorInput,
            [navigation.field_id("color-enabled"), navigation.field_id("color-input")],
        ),
        inherited.map(|(source, color)| text(format!(
            "Without a color of its own, this folder inherits {color} from \"{source}\"."
        )).size(13)),
        text("Applies to connections in this folder and its subfolders. A connection's own color takes precedence, followed by the nearest folder color and the credential environment.").size(13),
        row![
            navigation.prompt_button("Cancel", PromptAction::CancelFolder, true),
            navigation.prompt_button("OK", PromptAction::CommitFolder, draft.value().is_ok()),
        ].spacing(8),
    ].spacing(10).into()
}

fn address(connection: &Connection) -> String {
    let entry = &connection.login.endpoint;
    if entry.port == 22 {
        format!("{}@{}", entry.username, entry.host)
    } else {
        entry.label()
    }
}

fn basename(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn depth(path: &str) -> usize {
    path.split('/').count()
}

fn usage_section(
    title: &'static str,
    history: Option<&UsageHistory>,
    count: u64,
    last_used: u64,
    open: usize,
) -> Element<'static, Message> {
    let now = jiff::Zoned::now();
    let empty = UsageHistory::default();
    let days = history.unwrap_or(&empty).days_ending(now.date());
    let maximum = days
        .iter()
        .map(|(_, count)| *count)
        .max()
        .unwrap_or(1)
        .max(1);
    let mut bars = row![].spacing(4).align_y(Alignment::End).height(42);
    for (day, uses) in days {
        let height = if uses == 0 {
            3.0
        } else {
            6.0 + 36.0 * (uses as f64 / maximum as f64) as f32
        };
        let color = if uses == 0 {
            Color::from_rgba8(128, 128, 128, 0.28)
        } else {
            Color::from_rgba8(54, 138, 245, 0.8)
        };
        bars = bars.push(tooltip(
            container(space::horizontal())
                .width(Length::Fill)
                .height(Length::Fixed(height))
                .style(move |_| {
                    container::Style::default()
                        .background(color)
                        .border(iced::border::rounded(2))
                }),
            text(format!(
                "{}: {}",
                day.strftime("%b %d, %Y"),
                connection_count_label(uses)
            ))
            .size(13),
            tooltip::Position::Top,
        ));
    }
    let last = i64::try_from(last_used)
        .ok()
        .filter(|value| *value > 0)
        .and_then(|value| jiff::Timestamp::from_millisecond(value).ok())
        .map(|timestamp| timestamp.to_zoned(now.time_zone().clone()));
    let mut summary = if count == 0 && last_used == 0 && history.is_none_or(UsageHistory::is_empty)
    {
        "Never connected yet".to_owned()
    } else if let Some(last) = &last {
        format!(
            "{} · last {}",
            connection_count_label(count),
            relative_use_time(last, &now)
        )
    } else {
        format!("{} · last use unknown", connection_count_label(count))
    };
    if open > 0 {
        summary.push_str(&format!(" · {open} open"));
    }
    let label = text(summary).size(13).wrapping(text::Wrapping::WordOrGlyph);
    let label: Element<'static, Message> = if let Some(last) = last {
        tooltip(
            label,
            text(last.strftime("%b %d, %Y %H:%M").to_string()).size(13),
            tooltip::Position::Top,
        )
        .into()
    } else {
        label.into()
    };
    column![heading(title), bars, label].spacing(8).into()
}

fn connection_count_label(count: u64) -> String {
    let noun = if count == 1 {
        "connection"
    } else {
        "connections"
    };
    format!("{count} {noun}")
}

fn relative_use_time(last: &jiff::Zoned, now: &jiff::Zoned) -> String {
    let minutes = (now
        .timestamp()
        .as_millisecond()
        .saturating_sub(last.timestamp().as_millisecond())
        / 60_000)
        .max(0);
    let days = now
        .date()
        .since(last.date())
        .map_or(7, |span| span.get_days());
    match (minutes, days) {
        (0, _) => "just now".into(),
        (1..=59, _) => format!("{minutes} min ago"),
        (_, 0) => format!("{} h ago", (minutes / 60).max(1)),
        (_, 1) => "yesterday".into(),
        (_, 2..=6) => format!("{days} days ago"),
        _ => last.date().strftime("%b %d, %Y").to_string(),
    }
}

fn tool_group<'a, const N: usize>(
    label: &'a str,
    tools: [Element<'a, Message>; N],
) -> Element<'a, Message> {
    column![
        text(label).size(12).style(text::secondary),
        row(tools).spacing(2)
    ]
    .spacing(3)
    .into()
}

fn tool<'a>(icon: Icon, label: &'a str, action: Option<Message>) -> Element<'a, Message> {
    tooltip(
        button(icon.widget(20, action.is_some()))
            .style(button::text)
            .padding([5, 8])
            .on_press_maybe(action),
        container(text(label).size(13))
            .padding(6)
            .style(container::bordered_box),
        tooltip::Position::Bottom,
    )
    .into()
}

fn favorite_tool(favorite: bool, enabled: bool) -> Element<'static, Message> {
    tool(
        Icon::Star,
        if favorite {
            "Remove favorite"
        } else {
            "Add favorite"
        },
        enabled.then_some(Message::ToggleFavorite),
    )
}

fn sidebar_heading(label: &'static str) -> Element<'static, Message> {
    container(
        text(label)
            .size(12)
            .style(text::secondary)
            .font(iced::Font {
                weight: iced::font::Weight::Bold,
                ..iced::Font::DEFAULT
            }),
    )
    .padding(iced::Padding {
        top: 10.0,
        bottom: 3.0,
        left: 8.0,
        right: 8.0,
    })
    .into()
}

fn heading<'a>(label: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    container(text(label).size(12).style(text::secondary))
        .padding(iced::Padding {
            top: 8.0,
            bottom: 2.0,
            ..iced::Padding::ZERO
        })
        .into()
}

fn fact<'a>(label: &'static str, value: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    row![
        text(label).size(13).style(text::secondary).width(78),
        text(value).size(14).width(Length::Fill),
    ]
    .spacing(6)
    .into()
}

fn chip<'a>(icon: Icon, label: &'a str) -> Element<'a, Message> {
    container(
        row![icon.widget(12, true), text(label).size(12)]
            .spacing(4)
            .align_y(Alignment::Center),
    )
    .padding([2, 6])
    .style(container::bordered_box)
    .into()
}

fn tile<'a>(icon: Icon, size: u32, side: u32) -> Element<'a, Message> {
    container(icon.widget(size, true))
        .center(side)
        .style(container::bordered_box)
        .into()
}

fn server_tile<'a>(
    badge: Option<os_badge::Badge<'a>>,
    size: u32,
    side: u32,
    badge_size: u32,
) -> Element<'a, Message> {
    let tile = tile(Icon::Server, size, side);
    if let Some(badge) = badge {
        stack![
            tile,
            container(badge.image(badge_size))
                .width(side)
                .align_bottom(side),
        ]
        .into()
    } else {
        tile
    }
}

fn server_policy_note(host: &str, port: u16) -> String {
    format!("Managed server policy blocks {host}:{port}.")
}

fn blocked_server_badge(host: &str, port: u16) -> Element<'_, Message> {
    tooltip(
        text("Blocked").size(12).style(text::secondary),
        text(server_policy_note(host, port)),
        tooltip::Position::Bottom,
    )
    .into()
}

pub(super) fn selectable(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let base = button::text(theme, status);
        if active {
            button::Style {
                background: Some(Color::from_rgba8(54, 138, 245, 0.24).into()),
                ..base
            }
        } else {
            base
        }
    }
}

#[cfg(test)]
#[test]
fn java_teamwork_auth_mapping_builds_only_locally_selectable_drafts() {
    use teamwork::DefaultAuth;

    let proposal = JavaTeamworkAuth {
        credential: Some("java-password".into()),
        key: Some("27".into()),
        username: Some("operator".into()),
        temporary_key: Some(true),
    };
    let passwords = [CredentialChoice {
        id: "local-password".into(),
        label: "Operations".into(),
        username: "vault-user".into(),
    }];
    let keys = [KeyChoice {
        id: 42,
        name: "Team key".into(),
    }];
    let options = proposal
        .choices(&passwords, &keys)
        .into_iter()
        .map(|option| option.value)
        .collect::<Vec<_>>();
    assert_eq!(
        options,
        [
            DefaultAuth::Password {
                credential: "local-password".into()
            },
            DefaultAuth::Key {
                id: 42,
                username: "operator".into()
            },
            DefaultAuth::TemporaryKey {
                username: "operator".into()
            },
        ]
    );
    let mut draft = TeamworkAuthDraft::new(DefaultAuth::Prompt);
    assert!(draft.change().is_none());
    draft.draft = options[1].clone();
    assert_eq!(
        draft.change(),
        Some((DefaultAuth::Prompt, options[1].clone()))
    );
    let unavailable = JavaTeamworkAuth {
        temporary_key: Some(false),
        ..proposal
    };
    assert!(unavailable.choices(&[], &[]).is_empty());
}

#[cfg(test)]
#[test]
fn teamwork_auth_picker_displays_missing_references_without_offering_them() {
    use teamwork::DefaultAuth;

    let passwords = [CredentialChoice {
        id: "password-id".into(),
        label: "Operations".into(),
        username: "operator".into(),
    }];
    let keys = [KeyChoice {
        id: 4,
        name: "Team key".into(),
    }];
    let choices = ViewChoices {
        primer_light: false,
        temporary_keys: false,
        vault_unlocked: false,
        temporary_key_vault: None,
        passwords: &passwords,
        passphrases: &[],
        keys: &keys,
        ai_profiles: &[],
        java_ai_profiles: &[],
        ai_skills: &[],
        ai_agent_designs: &[],
        highlighting: HighlightChoices::default(),
        themes: &Themes::default(),
        terminal_style: Default::default(),
        journal_policy: super::JournalEditorPolicy::default(),
        logging_policy: Default::default(),
        incognito_allowed: true,
        serial_allowed: true,
        telnet_allowed: true,
        terminal_effects: None,
        default_paste_warning: PasteWarningMode::default(),
        default_paste_line_delay_ms: 0,
        minimum_paste_warning: PasteWarningMode::Off,
        isolation: Default::default(),
        local_isolation_default: Default::default(),
    };
    for draft in [
        DefaultAuth::Password {
            credential: "missing".into(),
        },
        DefaultAuth::Key {
            id: 99,
            username: "operator".into(),
        },
    ] {
        let (options, selected, available) = teamwork_auth_choices(&draft, &choices);
        assert!(!available);
        assert_eq!(selected.value, draft);
        assert!(selected.label.contains("unavailable"));
        assert!(options.iter().all(|option| option.value != draft));
    }
    let key = DefaultAuth::Key {
        id: 4,
        username: "operator".into(),
    };
    let (options, selected, available) = teamwork_auth_choices(&key, &choices);
    assert!(available);
    assert_eq!(selected.value, key);
    assert!(options.iter().any(|option| {
        option.value
            == DefaultAuth::TemporaryKey {
                username: "operator".into(),
            }
    }));
}
