use std::{fmt, time::Duration};

use iced::widget::Id;
use iced::widget::{
    button, checkbox, column, container, pick_list, responsive, row, rule, scrollable, space, text,
    text_input, tooltip,
};
use iced::{
    Alignment, Color, Element, Length, Theme,
    keyboard::{Key, key::Named},
    window,
};
use iced_runtime::accessibility::{NodeId, Role};

use super::{
    Connection, Desktop, Dialog, GroupMove, IbmKind, Message, Protocol, Section, Store,
    TerminalProfile, Workspace, wrap,
};
use crate::ssh_dialog::{self, LoginMessage};
use crate::terminal_logging::EditorAction;
use crate::vault_window::Kind;
use crate::workspace::dialog_design::{
    TAB_LABEL_SIZE, accessibility, focus, keyboard_table, label_with_ellipsis, tab_label_width,
};
use crate::workspace::dialog_placement::escape::on_escape;
use crate::workspace::ssh_access::DefaultEncoding;

const RECENT_COUNT: usize = 10;
const LABEL_WIDTH: f32 = 220.0;
const GROUP_LIST: NodeId = NodeId(525);

#[derive(Clone, Copy, Debug)]
pub(super) enum Control {
    Individual,
    GroupTab,
    LoadProject,
    Cancel,
    Connect,
    SavedSearch,
    Manage,
    Vault,
    Save,
    Name,
    Reset,
    SkillSearch = 30,
    SkillAll,
    SkillClear,
    SkillSave,
    SkillReviewJava,
    SkillAddJava,
    TelnetHost,
    TelnetPort,
    TelnetEncoding,
}

impl Control {
    pub(super) fn node(self) -> u64 {
        510 + self as u64
    }

    pub(super) fn widget(self) -> Id {
        Id::from(format!("quick-connect-{self:?}"))
    }

    fn press<'a>(
        self,
        node: iced_runtime::accessibility::Node,
        content: Element<'a, Message>,
        message: Option<Message>,
        repeat: bool,
    ) -> Element<'a, Message> {
        press_control(self.node(), self.widget(), node, content, message, repeat)
    }
}

fn press_control<'a>(
    id: u64,
    focus: Id,
    node: iced_runtime::accessibility::Node,
    content: Element<'a, Message>,
    message: Option<Message>,
    repeat: bool,
) -> Element<'a, Message> {
    accessibility::press(
        keyboard_table::action_with_id(content, message.clone(), repeat, Some(focus.clone())),
        id,
        node,
        Some(focus),
        message,
    )
}

impl Workspace {
    pub(in crate::workspace) fn quick_connect_view(
        &self,
        id: window::Id,
    ) -> Option<Element<'_, Desktop>> {
        let dialog = self
            .quick_connect
            .as_ref()
            .filter(|dialog| dialog.id == id)?;
        let content = container(self.quick_view(dialog))
            .id(dialog.focus_scope.clone())
            .into();
        let content = if dialog.group_tab {
            content
        } else {
            focus::reveal_native_focus(
                content,
                dialog.focus_scope.clone(),
                dialog.form_scroll.clone(),
            )
        };
        Some(
            crate::workspace::dialog_placement::escape::on_key_press(
                on_escape(
                    content,
                    if dialog.saved_search_selection.is_some() {
                        Message::DismissSavedSearch
                    } else {
                        Message::Cancel
                    },
                ),
                |key, modifiers| {
                    (key == &iced::keyboard::Key::Named(iced::keyboard::key::Named::Tab)
                        && (modifiers - iced::keyboard::Modifiers::SHIFT).is_empty())
                    .then_some(Message::Navigate(modifiers.shift()))
                },
            )
            .map(move |message| wrap(id, message)),
        )
    }

    fn quick_view<'a>(&'a self, dialog: &'a Dialog) -> Element<'a, Message> {
        let recent: Vec<_> = dialog
            .store
            .iter()
            .flat_map(|store| {
                store
                    .recent_ids()
                    .filter_map(|id| dialog.recent_button(store, id))
            })
            .take(RECENT_COUNT)
            .collect();
        let mut content = column![].spacing(10);
        if !recent.is_empty() {
            let choices = row(recent).spacing(8).wrap();
            let buttons = column![
                text("Recently used connections").size(13).font(
                    crate::workspace::dialog_design::ui_font(iced::font::Weight::Bold)
                ),
                choices
            ]
            .spacing(6);
            content = content.push(buttons).push(rule::horizontal(1));
        }
        let tabs = row![
            tab(
                Control::Individual,
                "Individual Connection",
                !dialog.group_tab,
                Message::GroupTab(false)
            ),
            tab(
                Control::GroupTab,
                "Open Group",
                dialog.group_tab,
                Message::GroupTab(true)
            ),
            (!dialog.group_tab && !dialog.has_saved_connections()).then(space::horizontal),
            (!dialog.group_tab && !dialog.has_saved_connections()).then(|| action(
                Control::Manage,
                "Manage Connections…",
                (!dialog.saving).then_some(Message::Manage),
                false
            )),
        ]
        .spacing(4);
        let standard_actions = dialog.split.is_none() && !dialog.incognito;
        let body = if dialog.group_tab {
            dialog.group_view()
        } else {
            self.quick_individual_view(dialog)
        };
        let enabled = dialog.can_connect()
            && self.clipboard.policy.problem.is_none()
            && (!dialog.incognito || self.clipboard.policy.incognito_allowed)
            && (dialog.group_tab || self.quick_protocols(dialog).contains(&dialog.protocol));
        let connect = if dialog.group_tab {
            "Open Group"
        } else {
            "Connect"
        };
        let actions = row![
            space::horizontal(),
            standard_actions.then(|| footer_action(
                Control::LoadProject,
                "Load Project",
                (!dialog.saving).then_some(Message::LoadProject),
                false
            )),
            standard_actions.then(space::horizontal),
            footer_action(
                Control::Cancel,
                "Cancel",
                (!dialog.saving).then_some(Message::Cancel),
                false
            ),
            footer_action(
                Control::Connect,
                connect,
                enabled.then_some(Message::Connect),
                true
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        let logging_error = dialog
            .section_visible(Section::Logging)
            .then(|| dialog.logging_form().config().err())
            .flatten()
            .map(|e| e.to_string());
        let status = if dialog.saving {
            Some("Saving connection…")
        } else if dialog.section_visible(Section::Appearance) && !dialog.appearance.valid() {
            Some("Enter colors as #RRGGBB or leave them empty.")
        } else {
            logging_error.as_deref().or(dialog.status.as_deref())
        };
        if standard_actions {
            content = content.push(tabs).push(rule::horizontal(1));
        }
        content = content.push(body);
        if let Some(status) = status {
            content = content.push(text(status.to_owned()).size(13));
        }
        content
            .push(actions)
            .padding(15)
            .height(Length::Fill)
            .into()
    }

    fn quick_individual_view<'a>(&'a self, dialog: &'a Dialog) -> Element<'a, Message> {
        let section =
            |kind, title: &str| {
                let expanded = self
                    .window_settings
                    .quick_connect_expanded_sections
                    .as_ref()
                    .is_some_and(|sections| sections.contains(&kind));
                let label = format!("{} {title}", if expanded { "▾" } else { "▸" });
                let message = Message::ToggleSection(kind);
                let mut node = accessibility::named(Role::Button, title);
                node.set_expanded(expanded);
                let header =
                    press_control(
                        530 + kind as u64,
                        Id::from(format!("quick-connect-section-{kind:?}")),
                        node,
                        button(text(label).size(13).font(
                            crate::workspace::dialog_design::ui_font(iced::font::Weight::Bold),
                        ))
                        .style(neutral_button)
                        .on_press(message.clone())
                        .width(Length::Fill)
                        .into(),
                        Some(message),
                        true,
                    );
                (header, expanded)
            };
        let active = dialog.protocol.is_ssh();
        let mut body =
            column![dialog.has_saved_connections().then(|| dialog.saved_view())].spacing(10);
        if dialog.incognito && !dialog.has_saved_connections() && dialog.split.is_none() {
            body = body.push(action(
                Control::Manage,
                "Manage Connections…",
                (!dialog.saving).then_some(Message::Manage),
                false,
            ));
        }
        if dialog.protocol == Protocol::Telnet {
            let submit = dialog.can_connect().then_some(Message::Connect);
            let host = text_input("Hostname or IP address", &dialog.telnet.host)
                .id(Control::TelnetHost.widget())
                .style(crate::workspace::dialog_design::form_input)
                .on_input(Message::TelnetHost)
                .on_submit_maybe(submit.clone())
                .size(13)
                .width(250);
            let port = crate::workspace::dialog_design::number_input(
                text_input("23", &dialog.telnet.port)
                    .id(Control::TelnetPort.widget())
                    .on_input(Message::TelnetPort)
                    .on_submit_maybe(submit),
                &dialog.telnet.port,
                1..=65535,
                1,
                Some(Message::TelnetPort),
                54.0,
            );
            body = body.push(labeled(
                "Host",
                row![host, text("Port").size(13), port]
                    .spacing(10)
                    .align_y(Alignment::Center),
            ));
        } else if dialog.protocol.ibm_models().is_none() {
            body = body.push(
                dialog
                    .ssh
                    .quick_identity_view(LABEL_WIDTH, active)
                    .map(Message::Ssh),
            );
        }
        body = body.push(labeled(
            "Protocol",
            pick_list(
                self.quick_protocols(dialog),
                Some(dialog.protocol),
                Message::Protocol,
            )
            .width(180)
            .text_size(13)
            .keyboard_navigation(dialog.protocol_picker.clone())
            .accessibility(
                NodeId(24 << 32),
                "Protocol",
                NodeId((24 << 32) + 1),
                NodeId((24 << 32) + 2),
            )
            .on_open(Message::FocusWidget(dialog.protocol_picker.clone())),
        ));
        if dialog.protocol == Protocol::Telnet {
            body = body.push(labeled(
                "",
                text("Telnet sends data in plaintext. Sign in at the terminal prompt.").size(13),
            ));
        }
        if dialog.protocol.ibm_models().is_none() {
            if dialog.protocol != Protocol::Sftp {
                body = body.push(labeled(
                    "Terminal emulation",
                    pick_list(
                        TerminalProfile::ALL,
                        Some(match dialog.protocol {
                            Protocol::Serial => dialog.serial.profile(),
                            Protocol::Telnet => dialog.telnet_emulation,
                            Protocol::Local => dialog.local_emulation,
                            _ => dialog.ssh.profile(),
                        }),
                        Message::Profile,
                    )
                    .text_size(13)
                    .width(Length::Fill)
                    .keyboard_navigation(dialog.emulation_picker.clone())
                    .accessibility(
                        NodeId(25 << 32),
                        "Terminal emulation",
                        NodeId((25 << 32) + 1),
                        NodeId((25 << 32) + 2),
                    )
                    .on_open(Message::FocusWidget(dialog.emulation_picker.clone())),
                ));
            }
            if dialog.protocol != Protocol::Telnet {
                body = body.push(
                    dialog
                        .ssh
                        .quick_authentication_view(LABEL_WIDTH, active)
                        .map(Message::Ssh),
                );
                let credentials = dialog
                    .ssh
                    .target_endpoint()
                    .map_or_else(Vec::new, |endpoint| {
                        let mut values = self.scoped_credential_choices(Kind::Password, &endpoint);
                        values.extend(
                            self.scoped_credential_choices(Kind::PasswordCommand, &endpoint),
                        );
                        values
                    });
                let selected = credentials
                    .iter()
                    .find(|choice| Some(choice.id.as_str()) == dialog.ssh.vault_password())
                    .cloned();
                let credentials: Element<'a, Message> = if dialog.ssh.quick_password_enabled(active)
                {
                    pick_list(credentials, selected, |choice| {
                        Message::Ssh(ssh_dialog::Message::Target(LoginMessage::VaultPassword(
                            choice.id,
                        )))
                    })
                    .placeholder("Select a vault credential")
                    .width(300)
                    .text_size(13)
                    .keyboard_navigation(dialog.credential_picker.clone())
                    .accessibility(
                        NodeId(26 << 32),
                        "Stored credentials",
                        NodeId((26 << 32) + 1),
                        NodeId((26 << 32) + 2),
                    )
                    .accessibility_key(|choice| choice.id.clone())
                    .on_open(Message::FocusWidget(dialog.credential_picker.clone()))
                    .into()
                } else {
                    let value = selected
                        .map_or_else(|| "Select a vault credential".into(), |v| v.to_string());
                    let mut node = accessibility::named(Role::ComboBox, "Stored credentials");
                    node.set_disabled();
                    node.set_value(&value);
                    iced_runtime::accessibility::control(
                        button(text(value).size(13))
                            .width(300)
                            .style(neutral_button)
                            .into(),
                        NodeId(26 << 32),
                        node,
                        None,
                        |_| None,
                    )
                };
                body = body.push(labeled(
                    "Stored credentials",
                    row![
                        credentials,
                        action(
                            Control::Vault,
                            "Vault…",
                            active.then_some(Message::Ssh(ssh_dialog::Message::OpenVault)),
                            false
                        )
                    ]
                    .spacing(7),
                ));
                body = body.push(
                    dialog
                        .ssh
                        .quick_key_view(
                            LABEL_WIDTH,
                            active,
                            &self.ssh_key_choices,
                            dialog.key_picker.clone(),
                        )
                        .map(Message::Ssh),
                );
                body = body.push(self.quick_local_view(dialog));
            }
            if dialog.protocol == Protocol::Serial {
                body = body.push(
                    dialog
                        .serial
                        .protocol_fields_at(true, LABEL_WIDTH as u16)
                        .map(Message::Serial),
                );
            }
            {
                let native_private = matches!(
                    dialog.protocol,
                    Protocol::Local | Protocol::Serial | Protocol::Telnet
                ) && (dialog.selected_incognito()
                    || dialog.split.is_some_and(|target| {
                        self.split_connection_privacy(dialog.owner, target, false) != Ok(false)
                    }));
                let save_allowed = !dialog.incognito
                    && dialog.protocol != Protocol::Sftp
                    && (dialog.protocol == Protocol::Telnet
                        || !dialog.ssh.temporary_key_selected())
                    && !native_private;
                body = body
                    .push(labeled(
                        "",
                        Control::Save.press(
                            accessibility::checked(Role::CheckBox, "Save Connection", dialog.save),
                            checkbox(dialog.save)
                                .label("Save Connection")
                                .text_size(13)
                                .on_toggle_maybe(save_allowed.then_some(Message::SaveConnection))
                                .into(),
                            save_allowed.then_some(Message::SaveConnection(!dialog.save)),
                            false,
                        ),
                    ))
                    .push(labeled(
                        "Name",
                        accessibility::text_value(
                            text_input("Connection name (optional)", &dialog.name)
                                .style(crate::workspace::dialog_design::form_input)
                                .size(13)
                                .id(Control::Name.widget())
                                .on_input_maybe(
                                    (save_allowed && dialog.save)
                                        .then_some(Message::ConnectionName),
                                )
                                .into(),
                            Control::Name.node(),
                            "Connection name",
                            Control::Name.widget(),
                            &dialog.name,
                            (save_allowed && dialog.save).then_some(Message::ConnectionName),
                        ),
                    ));
            }
            if dialog.protocol == Protocol::Telnet {
                let (header, expanded) = section(Section::ConnectionSettings, "Connection Timeout");
                body = body.push(header);
                if expanded {
                    body = body.push(
                        dialog
                            .telnet_startup
                            .view(LABEL_WIDTH)
                            .map(|(field, value)| Message::TelnetStartup(field, value)),
                    );
                    let focus = Control::TelnetEncoding.widget();
                    let selected = dialog
                        .telnet_encoding
                        .map_or(DefaultEncoding::Emulation, DefaultEncoding::Text);
                    body = body.push(labeled(
                        "Character encoding",
                        pick_list(DefaultEncoding::ALL, Some(selected), |choice| {
                            Message::TelnetEncoding(match choice {
                                DefaultEncoding::Emulation => None,
                                DefaultEncoding::Text(encoding) => Some(encoding),
                            })
                        })
                        .text_size(13)
                        .width(Length::Fill)
                        .keyboard_navigation(focus.clone())
                        .accessibility(
                            NodeId(28 << 32),
                            "Character encoding",
                            NodeId((28 << 32) + 1),
                            NodeId((28 << 32) + 2),
                        )
                        .on_open(Message::FocusWidget(focus)),
                    ));
                }
            } else {
                let (header, expanded) = section(Section::ConnectionSettings, "Connection Timeout");
                body = body.push(header);
                if expanded {
                    body = body.push(
                        dialog
                            .ssh
                            .quick_options_view(LABEL_WIDTH, active, &self.ssh_key_choices)
                            .map(Message::Ssh),
                    );
                    if active {
                        body = body.push(text("Host-key verification is required.").size(12));
                    }
                }
                if active && let Some(notice) = dialog.ssh.validation_notice() {
                    body = body.push(text(notice).size(13));
                }
            }
        } else if let Some(models) = dialog.protocol.ibm_models() {
            body = body.push(dialog.ibm_view(models));
        }
        if dialog.section_visible(Section::Appearance) {
            let (header, expanded) = section(Section::Appearance, "Terminal Appearance");
            body = body.push(header);
            if expanded {
                body = body.push(self.quick_appearance_view(dialog));
            }
        }
        if self.terminal_effects_enabled() && dialog.section_visible(Section::Effect) {
            let (header, expanded) = section(Section::Effect, "Terminal Effect");
            body = body.push(header);
            if expanded {
                let available: Vec<_> = crate::terminal_effects::Effect::ALL
                    .into_iter()
                    .filter(|effect| self.allowed_terminal_effect(*effect))
                    .collect();
                body = body.push(dialog.effect.view(
                    &available,
                    Message::Effect,
                    Message::EffectSpeed,
                ));
            }
        }
        if dialog.section_visible(Section::Logging) {
            let (header, expanded) = section(Section::Logging, "Terminal log");
            body = body.push(header);
            if expanded {
                body = body.push(
                    dialog
                        .logging_form()
                        .compact_editor_view(self.quick_logging_available(dialog), LABEL_WIDTH)
                        .map(|action| match action {
                            EditorAction::Edit(edit) => {
                                Message::Ssh(ssh_dialog::Message::Logging(edit))
                            }
                            EditorAction::Browse => Message::BrowseTerminalLogFolder,
                        }),
                );
            }
        }
        if dialog.section_visible(Section::Ai)
            && let Some(config) = self.ai_configuration()
            && let Some(ai) = dialog.ai_view(&config)
        {
            let (header, expanded) = section(Section::Ai, "AI");
            body = body.push(header);
            if expanded {
                body = body.push(ai);
            }
        }
        if dialog.section_visible(Section::Appearance) {
            body = body.push(action(
                Control::Reset,
                "Reset to Global Defaults",
                Some(Message::Reset),
                false,
            ));
        }
        scrollable(
            container(body.padding(15))
                .width(Length::Fill)
                .style(form_panel),
        )
        .id(dialog.form_scroll.clone())
        .height(Length::Fill)
        .into()
    }
}

impl Dialog {
    fn has_saved_connections(&self) -> bool {
        self.store.as_ref().is_some_and(|store| {
            !store.connections().is_empty()
                || !store.local_profiles().is_empty()
                || !store.serial_profiles().is_empty()
                || !store.telnet_profiles().is_empty()
        })
    }

    fn recent_button(&self, store: &Store, id: u64) -> Option<Element<'static, Message>> {
        let (label, endpoint, tag) = if let Some(connection) = store.get(id) {
            if connection.incognito {
                return None;
            }
            (
                connection.name.clone(),
                connection.login.endpoint.label(),
                connection.tag.as_str(),
            )
        } else if let Some(profile) = store.serial(id) {
            (
                profile.display_name(),
                format!(
                    "Serial · {} · {} baud",
                    profile.connection.device.display(),
                    profile.connection.settings.baud_rate
                ),
                profile.tag.as_str(),
            )
        } else if let Some(profile) = store.telnet(id) {
            if store
                .editor_settings(id)
                .is_some_and(|settings| settings.incognito)
            {
                return None;
            }
            (
                profile.terminal_label(),
                format!("{} · Port {}", profile.host, profile.port),
                "",
            )
        } else {
            let profile = store.local(id)?;
            let shell = if profile.command.is_some() {
                "Custom program".to_owned()
            } else {
                profile.shell.to_string()
            };
            (profile.display_name(), format!("Local shell · {shell}"), "")
        };
        let last_used = store.last_used_at(id);
        let last_used = i64::try_from(last_used)
            .ok()
            .filter(|&value| value > 0)
            .and_then(|value| jiff::Timestamp::from_millisecond(value).ok());
        let detail = |value: String| text(value).size(13).wrapping(text::Wrapping::WordOrGlyph);
        let details = column![
            detail(label.clone()),
            detail(endpoint),
            (!tag.is_empty()).then(|| detail(format!("Tag  {tag}"))),
            store
                .use_count(id)
                .map(|count| detail(format!("Recorded uses  {count}"))),
            last_used.map(|timestamp| detail(format!(
                "Last used  {}",
                timestamp
                    .to_zoned(jiff::tz::TimeZone::system())
                    .strftime("%Y-%m-%d %H:%M:%S %Z")
            ))),
        ]
        .spacing(4);
        let name = accessibility::named(Role::Button, &label);
        let caption = responsive(move |size| {
            text(label_with_ellipsis(&label, size.width, tab_label_width).into_owned())
                .size(TAB_LABEL_SIZE)
                .shaping(text::Shaping::Advanced)
                .wrapping(text::Wrapping::None)
                .width(Length::Fill)
                .center()
                .into()
        })
        .height(Length::Shrink);
        let message = (!self.saving).then_some(Message::Recent(id));
        let button = press_control(
            self.choice_node(format!("recent-{id}")),
            Id::from(format!("quick-connect-recent-{id}")),
            name,
            button(caption)
                .width(140)
                .clip(true)
                .style(neutral_button)
                .on_press_maybe(message.clone())
                .into(),
            message,
            true,
        );
        Some(
            tooltip(
                button,
                container(details).max_width(360),
                tooltip::Position::Bottom,
            )
            .style(container::bordered_box)
            .padding(8)
            .gap(4)
            .delay(Duration::from_millis(450))
            .into(),
        )
    }

    fn choice_node(&self, key: String) -> u64 {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1 << 45);
        *self
            .native_choices
            .borrow_mut()
            .entry(key)
            .or_insert_with(|| NEXT.fetch_add(1, Ordering::Relaxed))
    }

    pub(super) fn saved_choices(&self) -> Vec<SavedChoice> {
        let serial_choice = |profile: &crate::connection_store::SerialProfile| SavedChoice {
            id: profile.id,
            label: format!(
                "{} ({} · {})",
                profile.display_name(),
                if profile.pinned {
                    "Pinned serial"
                } else {
                    "Serial"
                },
                profile.line()
            ),
        };
        self.store
            .iter()
            .flat_map(|store| {
                let (pinned, serials): (Vec<_>, Vec<_>) = store
                    .search_serial(&self.query)
                    .partition(|profile| profile.pinned);
                pinned
                    .into_iter()
                    .map(serial_choice)
                    .chain(store.search(&self.query).map(SavedChoice::from))
                    .chain(serials.into_iter().map(serial_choice))
                    .chain(store.search_telnet(&self.query).map(|profile| SavedChoice {
                        id: profile.id,
                        label: profile.terminal_label(),
                    }))
                    .chain(store.search_local(&self.query).map(|profile| SavedChoice {
                        id: profile.id,
                        label: format!("{} (Local Shell)", profile.display_name()),
                    }))
            })
            .collect()
    }

    pub(super) fn first_saved_match(&self) -> Option<usize> {
        (!self.group_tab && !self.query.trim().is_empty() && !self.saved_choices().is_empty())
            .then_some(0)
    }

    fn saved_view(&self) -> Element<'_, Message> {
        let options = self.saved_choices();
        let empty = options.is_empty();
        let selected = options
            .iter()
            .find(|choice| Some(choice.id) == self.selected_profile_id())
            .cloned();
        let search = accessibility::text_value(
            text_input(
                "Search by name, host, user or tag (* wildcard)",
                &self.query,
            )
            .style(crate::workspace::dialog_design::form_input)
            .size(13)
            .width(400)
            .id(Control::SavedSearch.widget())
            .on_input_maybe((!self.saving).then_some(Message::Query))
            .on_submit_maybe((!empty).then_some(Message::ChooseSavedSearchResult))
            .into(),
            Control::SavedSearch.node(),
            "Search saved connections",
            Control::SavedSearch.widget(),
            &self.query,
            (!self.saving).then_some(Message::Query),
        );
        let matches = self
            .saved_search_selection
            .filter(|_| !empty)
            .map(|selected| {
                let rows = column(options.iter().enumerate().map(|(index, choice)| {
                    let active = selected == index;
                    let result = button(
                        text(choice.label.clone())
                            .size(13)
                            .wrapping(text::Wrapping::None),
                    )
                    .width(Length::Fill)
                    .clip(true)
                    .style(if active {
                        button::primary
                    } else {
                        button::text
                    })
                    .on_press(Message::Select(choice.id));
                    let row = container(result);
                    if active {
                        row.id(self.saved_result_row.clone())
                    } else {
                        row
                    }
                    .into()
                }));
                container(scrollable(rows).id(self.saved_results.clone()))
                    .width(400)
                    .max_height(180)
                    .padding(3)
                    .style(container::bordered_box)
                    .into()
            });
        let search = crate::workspace::chrome::popup::search_options(
            search,
            matches,
            Message::DismissSavedSearch,
            |key, modifiers| {
                if !modifiers.is_empty() {
                    return None;
                }
                match key {
                    Key::Named(Named::ArrowUp) => Some(Message::SavedSearchStep(-1)),
                    Key::Named(Named::ArrowDown) => Some(Message::SavedSearchStep(1)),
                    Key::Named(Named::Enter) => Some(Message::ChooseSavedSearchResult),
                    Key::Named(Named::Escape) => Some(Message::DismissSavedSearch),
                    _ => None,
                }
            },
        );
        let mut fields = column![
            text("Saved Connections:").size(13),
            search,
            row![
                pick_list(options, selected, |choice| Message::Select(choice.id))
                    .placeholder("Select a saved connection")
                    .width(400)
                    .text_size(13)
                    .keyboard_navigation(self.saved_picker.clone())
                    .accessibility(
                        NodeId(27 << 32),
                        "Saved connections",
                        NodeId((27 << 32) + 1),
                        NodeId((27 << 32) + 2)
                    )
                    .accessibility_key(|choice| choice.id.to_string())
                    .on_open(Message::FocusWidget(self.saved_picker.clone())),
                action(
                    Control::Manage,
                    "Manage Connections…",
                    self.split.is_none().then_some(Message::Manage),
                    false
                ),
            ]
            .spacing(7),
        ]
        .spacing(6);
        if !self.query.trim().is_empty() && self.store.is_some() && empty {
            fields = fields.push(text("No saved connections match.").size(13));
        }
        fields.push(rule::horizontal(1)).into()
    }

    fn group_view(&self) -> Element<'_, Message> {
        use keyboard_table::TableKey;

        let mut rows = column![].spacing(1);
        let mut active_descendant = None;
        let mut empty = true;
        for (name, count) in self.groups() {
            empty = false;
            let selected = self.group.as_deref() == Some(name);
            let unit = if count == 1 {
                "connection"
            } else {
                "connections"
            };
            let label = format!("{name} ({count} {unit})");
            let id = self.choice_node(format!("group-{name}"));
            let mut node = accessibility::named(Role::ListBoxOption, &label);
            node.set_selected(selected);
            let action = (!self.saving).then(|| Message::Group(name.to_owned()));
            let item = button(text(label).size(14))
                .style(if selected {
                    button::primary
                } else {
                    button::text
                })
                .on_press_maybe(action.clone())
                .width(Length::Fill);
            let row = if selected {
                active_descendant = Some(NodeId(id));
                container(item).id(self.group_row.clone())
            } else {
                container(item)
            };
            rows = rows.push(accessibility::press_in(
                row.into(),
                id,
                node,
                Some(self.group_list.clone()),
                action,
                Some(GROUP_LIST),
            ));
        }
        let body = if empty {
            text("No connection groups with saved connections.").into()
        } else {
            let mut node = accessibility::named(Role::ListBox, "Connection groups");
            node.add_action(iced_runtime::accessibility::Action::Focus);
            if let Some(selected) = active_descendant {
                node.set_active_descendant(selected);
            }
            let list = scrollable(rows)
                .id(self.form_scroll.clone())
                .height(Length::Fill);
            let list = iced_runtime::accessibility::control(
                container(list).style(container::bordered_box).into(),
                GROUP_LIST,
                node,
                Some(self.group_list.clone()),
                |_| None,
            );
            keyboard_table::control_with_id_enabled(
                list,
                self.group_list.clone(),
                !self.saving,
                |key, modifiers, _| {
                    if !modifiers.is_empty() {
                        return TableKey::Ignored;
                    }
                    let movement = match key {
                        Key::Named(Named::ArrowUp) => GroupMove::Previous,
                        Key::Named(Named::ArrowDown) => GroupMove::Next,
                        Key::Named(Named::Home) => GroupMove::First,
                        Key::Named(Named::End) => GroupMove::Last,
                        Key::Named(Named::Enter | Named::Space) => return TableKey::Handled(None),
                        _ => return TableKey::Ignored,
                    };
                    TableKey::Handled(Some(Message::MoveGroup(movement)))
                },
            )
        };
        container(column![text("Select a connection group").size(13), body].spacing(8))
            .style(form_panel)
            .padding(15)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn ibm_view(&self, models: [IbmKind; 2]) -> Element<'_, Message> {
        let mut fields = column![
            labeled(
                "Terminal model",
                pick_list(models, Some(self.ibm.kind), Message::IbmDevice)
            ),
            labeled(
                "Host and port",
                text_input("Numeric IP:port", &self.ibm.address)
                    .on_input(Message::IbmAddress)
                    .on_submit_maybe(self.ibm.connection().map(|_| Message::Connect))
            ),
        ]
        .spacing(8);
        if self.ibm.kind.model_5250().is_some() {
            fields = fields.push(labeled(
                "Device name",
                text_input("Optional", &self.ibm.device_name).on_input(Message::IbmName),
            ));
            if let Err(error) = self.ibm.device_name() {
                fields = fields.push(text(error.to_string()).size(13));
            }
        }
        fields
            .push(
                checkbox(self.ibm.plaintext)
                    .label("Allow plaintext for this connection")
                    .on_toggle(Message::IbmPlaintext),
            )
            .into()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct SavedChoice {
    pub(super) id: u64,
    label: String,
}

impl From<&Connection> for SavedChoice {
    fn from(connection: &Connection) -> Self {
        let login = &connection.login.endpoint;
        let mut label = format!("{} ({}@{})", connection.name, login.username, login.host);
        if !connection.tag.is_empty() {
            label.push_str(" · ");
            label.push_str(&connection.tag);
        }
        Self {
            id: connection.id,
            label,
        }
    }
}

impl fmt::Display for SavedChoice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.label)
    }
}

fn tab(id: Control, label: &str, selected: bool, message: Message) -> Element<'_, Message> {
    let control = button(text(label).size(13))
        .style(move |theme, status| tab_style(theme, status, selected))
        .on_press(message.clone());
    let mut node = accessibility::named(Role::Tab, label);
    node.set_selected(selected);
    id.press(node, control.into(), Some(message), true)
}

pub(super) fn labeled<'a>(
    label: &'a str,
    field: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    row![text(label).size(13).width(LABEL_WIDTH), field.into()]
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
}

pub(super) fn action<'a>(
    id: Control,
    label: &'a str,
    message: Option<Message>,
    primary: bool,
) -> Element<'a, Message> {
    action_width(id, label, message, primary, Length::Shrink)
}

fn footer_action<'a>(
    id: Control,
    label: &'a str,
    message: Option<Message>,
    primary: bool,
) -> Element<'a, Message> {
    action_width(id, label, message, primary, Length::Fixed(100.0))
}

fn action_width<'a>(
    id: Control,
    label: &'a str,
    message: Option<Message>,
    primary: bool,
    width: Length,
) -> Element<'a, Message> {
    let button = button(text(label).size(13).width(Length::Fill).center())
        .width(width)
        .on_press_maybe(message.clone());
    let button = if primary {
        button
    } else {
        button.style(neutral_button)
    };
    id.press(
        accessibility::named(Role::Button, label),
        button.into(),
        message,
        true,
    )
}

fn form_panel(theme: &Theme) -> container::Style {
    if theme == &Theme::Dark {
        container::Style::default()
            .background(Color::from_rgb8(31, 31, 31))
            .color(theme.palette().text)
    } else {
        let pair = theme.extended_palette().background.weakest;
        container::Style::default()
            .background(pair.color)
            .color(readable_text(pair.color, pair.text))
    }
}

fn tab_style(theme: &Theme, status: button::Status, selected: bool) -> button::Style {
    let mut style = neutral_button(theme, status);
    if selected && status == button::Status::Active {
        let panel = form_panel(theme);
        style.background = panel.background;
        style.text_color = panel.text_color.unwrap_or(theme.palette().text);
    }
    style
}

fn neutral_button(theme: &Theme, status: button::Status) -> button::Style {
    if theme != &Theme::Dark {
        let mut style = button::secondary(theme, status);
        if status != button::Status::Disabled {
            let colors = theme.extended_palette().secondary;
            let pair = if status == button::Status::Hovered {
                colors.strong
            } else {
                colors.base
            };
            style.text_color = readable_text(pair.color, pair.text);
        }
        return style;
    }
    let color = match status {
        button::Status::Active => Color::from_rgb8(59, 59, 59),
        button::Status::Hovered => Color::from_rgb8(73, 73, 73),
        button::Status::Pressed => Color::from_rgb8(49, 49, 49),
        button::Status::Disabled => Color::from_rgb8(43, 43, 43),
    };
    button::Style {
        text_color: if status == button::Status::Disabled {
            Color::from_rgb8(145, 145, 145)
        } else {
            Color::from_rgb8(229, 229, 229)
        },
        ..button::secondary(theme, status).with_background(color)
    }
}

fn readable_text(background: Color, preferred: Color) -> Color {
    if background.relative_contrast(preferred) >= 4.5 {
        preferred
    } else if background.relative_contrast(Color::WHITE)
        >= background.relative_contrast(Color::BLACK)
    {
        Color::WHITE
    } else {
        Color::BLACK
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::appearance::Design;

    #[test]
    fn recent_captions_fit_the_button_at_the_active_font_scale() {
        let first = "A\u{301}";
        let label =
            format!("{first} very long profile name that should extend past a recent button");
        for scale in [1.0, 1.5] {
            iced_tiny_skia::font_scale::with(scale, || {
                let width = 140.0 - button::DEFAULT_PADDING.x();
                let caption = label_with_ellipsis(&label, width, tab_label_width);
                assert!(caption.ends_with('…'));
                assert!(tab_label_width(&caption) <= width);
                assert_eq!(
                    label_with_ellipsis(
                        &label,
                        tab_label_width(&format!("{first}…")),
                        tab_label_width
                    ),
                    format!("{first}…")
                );
                assert_eq!(label_with_ellipsis("Lab", width, tab_label_width), "Lab");
            });
        }
    }

    fn luminance(color: Color) -> f32 {
        let linear = |channel: f32| {
            if channel <= 0.04045 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
    }

    fn readable(foreground: Color, background: Option<iced::Background>, context: &str) {
        let Some(iced::Background::Color(background)) = background else {
            panic!("{context}: expected an opaque form surface");
        };
        let foreground = luminance(foreground);
        let background = luminance(background);
        let contrast = (foreground.max(background) + 0.05) / (foreground.min(background) + 0.05);
        assert!(
            contrast >= 4.5,
            "{context}: text contrast was {contrast:.2}"
        );
    }

    #[test]
    fn quick_connect_text_remains_readable_across_application_designs() {
        let mut workspace = Workspace::default();
        let id = window::Id::unique();
        for design in Design::ALL {
            workspace.window_settings.appearance.design = Some(design);
            let theme = workspace.window_theme(id);
            let panel = form_panel(&theme);
            readable(
                panel.text_color.unwrap(),
                panel.background,
                &design.to_string(),
            );
            for status in [
                button::Status::Active,
                button::Status::Hovered,
                button::Status::Pressed,
            ] {
                let button = neutral_button(&theme, status);
                readable(
                    button.text_color,
                    button.background,
                    &format!("{design}: {status:?}"),
                );
                let selected = tab_style(&theme, status, true);
                readable(
                    selected.text_color,
                    selected.background,
                    &format!("{design}: selected {status:?}"),
                );
            }
        }
    }
}
