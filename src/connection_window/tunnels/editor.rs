use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use iced::keyboard::{Key, key::Named};
use iced::widget::{
    Id, button, checkbox, column, container, pick_list, row, rule, scrollable, space, text,
    text_input,
};
use iced::{Alignment, Color, Element, Length, Task, Theme};
use iced_runtime::accessibility::{NodeId, Role, control};

use crate::connection_store::{TunnelConfig, TunnelRule, TunnelTarget};
use crate::ssh_dialog::normalize_host;
use crate::workspace::dialog_design::{self, accessibility, focus, keyboard_table, number_input};

#[derive(Clone, Debug)]
pub(crate) enum Event {
    Focus,
    FocusFirst,
    Change(Edit),
    Save,
    Cancel,
}

#[derive(Clone, Debug)]
pub(crate) enum Edit {
    Enabled(bool),
    Mode(Mode),
    LocalHost(String),
    LocalPort(String),
    RemoteHost(String),
    RemotePort(String),
    Description(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Mode {
    #[default]
    Local,
    Remote,
    Dynamic,
}

impl Mode {
    const ALL: [Self; 3] = [Self::Local, Self::Remote, Self::Dynamic];
}

impl fmt::Display for Mode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Local => "Local (-L)",
            Self::Remote => "Remote (-R)",
            Self::Dynamic => "Dynamic (-D)",
        })
    }
}

struct Endpoint {
    host: String,
    port: String,
}

impl Endpoint {
    fn new(host: impl Into<String>, port: u16) -> Self {
        Self {
            host: host.into(),
            port: port.to_string(),
        }
    }

    fn host(&self) -> &str {
        let host = self.host.trim();
        if host.is_empty() { "localhost" } else { host }
    }

    fn port(&self, error: &'static str) -> Result<u16, &'static str> {
        self.port
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|&port| port != 0)
            .ok_or(error)
    }

    fn bind_ip(&self) -> Result<IpAddr, &'static str> {
        let host = self.host();
        if host.eq_ignore_ascii_case("localhost") {
            return Ok(Ipv4Addr::LOCALHOST.into());
        }
        let address = if let Some(host) = host
            .strip_prefix('[')
            .and_then(|host| host.strip_suffix(']'))
        {
            host.parse::<Ipv6Addr>().map(IpAddr::V6)
        } else {
            host.parse()
        };
        address.map_err(|_| "Use localhost or a numeric bind address.")
    }

    fn bind(&self) -> Result<SocketAddr, &'static str> {
        Ok(SocketAddr::new(
            self.bind_ip()?,
            self.port("Enter a listen port from 1 to 65535.")?,
        ))
    }

    fn service(&self) -> Result<(String, u16), &'static str> {
        let host =
            normalize_host(self.host()).map_err(|_| "Enter a service hostname or IP address.")?;
        Ok((host, self.port("Enter a service port from 1 to 65535.")?))
    }
}

pub(crate) struct Editor {
    pub(super) source: Id,
    pub(super) original: Option<(usize, TunnelConfig)>,
    focus: Id,
    fields_scope: Id,
    viewport: Id,
    mode_picker: Id,
    enabled: bool,
    mode: Mode,
    local: Endpoint,
    remote: Endpoint,
    description: String,
}

#[derive(Clone, Copy)]
enum Side {
    Local,
    Remote,
}

impl Side {
    fn name(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Remote => "remote",
        }
    }

    fn host_node(self) -> u64 {
        match self {
            Self::Local => 3,
            Self::Remote => 5,
        }
    }
}

impl Editor {
    pub(super) fn new(source: Id, original: Option<(usize, TunnelConfig)>) -> Self {
        let mut editor = Self {
            source,
            original,
            focus: Id::unique(),
            fields_scope: Id::unique(),
            viewport: Id::unique(),
            mode_picker: Id::unique(),
            enabled: true,
            mode: Mode::Local,
            local: Endpoint::new("localhost", 8080),
            remote: Endpoint::new("localhost", 80),
            description: String::new(),
        };
        if let Some((_, tunnel)) = &editor.original {
            editor.enabled = tunnel.enabled;
            editor.description = tunnel.description.clone();
            let address = Endpoint::new(tunnel.rule.bind.ip().to_string(), tunnel.rule.bind.port());
            match &tunnel.rule.target {
                TunnelTarget::Local { host, port } => {
                    editor.local = address;
                    editor.remote = Endpoint::new(host.clone(), *port);
                }
                TunnelTarget::Remote { host, port } => {
                    editor.mode = Mode::Remote;
                    editor.remote = address;
                    editor.local = Endpoint::new(host.clone(), *port);
                }
                TunnelTarget::Dynamic => {
                    editor.mode = Mode::Dynamic;
                    editor.local = address;
                }
            }
        }
        editor
    }

    pub(crate) fn title(&self) -> &'static str {
        if self.original.is_some() {
            "Edit SSH Tunnel"
        } else {
            "Add SSH Tunnel"
        }
    }

    pub(crate) fn update(&mut self, edit: Edit) {
        match edit {
            Edit::Enabled(value) => self.enabled = value,
            Edit::Mode(value) => self.mode = value,
            Edit::LocalHost(value) if value.len() <= 256 => self.local.host = value,
            Edit::LocalPort(value) if valid_port_input(&value) => self.local.port = value,
            Edit::RemoteHost(value) if self.mode != Mode::Dynamic && value.len() <= 256 => {
                self.remote.host = value;
            }
            Edit::RemotePort(value) if self.mode != Mode::Dynamic && valid_port_input(&value) => {
                self.remote.port = value;
            }
            Edit::Description(value) if value.len() <= 160 => self.description = value,
            _ => {}
        }
    }

    pub(crate) fn config(&self) -> Result<TunnelConfig, &'static str> {
        let (bind, target) = match self.mode {
            Mode::Local => {
                let (host, port) = self.remote.service()?;
                (self.local.bind()?, TunnelTarget::Local { host, port })
            }
            Mode::Remote => {
                let (host, port) = self.local.service()?;
                (self.remote.bind()?, TunnelTarget::Remote { host, port })
            }
            Mode::Dynamic => (self.local.bind()?, TunnelTarget::Dynamic),
        };
        let tunnel = TunnelConfig {
            enabled: self.enabled,
            description: self.description.trim().into(),
            rule: TunnelRule { bind, target },
        };
        tunnel
            .validate()
            .map_err(|_| "Enter a valid tunnel description and endpoints.")?;
        Ok(tunnel)
    }

    fn exposure_warning(&self) -> Option<&'static str> {
        let (endpoint, warning) = match self.mode {
            Mode::Local | Mode::Dynamic => {
                (&self.local, "Other devices may reach this local listener.")
            }
            Mode::Remote => (
                &self.remote,
                "Other devices may reach this listener if the SSH server's GatewayPorts setting permits it.",
            ),
        };
        endpoint
            .bind_ip()
            .ok()
            .filter(|ip| !ip.is_loopback())
            .map(|_| warning)
    }

    pub(crate) fn focus_first(&self) -> Task<Event> {
        crate::settings_search::focus_if_present(self.control_id("enabled"))
    }

    fn control_id(&self, name: &str) -> Id {
        Id::from(format!("connection-tunnel-{:?}-{name}", self.focus))
    }

    pub(crate) fn view(&self) -> Element<'_, Event> {
        let remote_first = self.mode == Mode::Remote;
        let dynamic = self.mode == Mode::Dynamic;
        let local = self.endpoint_fields(
            Side::Local,
            if remote_first {
                "Local host"
            } else {
                "Local bind address"
            },
            "Local port",
            &self.local,
            Some(|value| Event::Change(Edit::LocalHost(value))),
            Some(|value| Event::Change(Edit::LocalPort(value))),
        );
        let remote = self.endpoint_fields(
            Side::Remote,
            if remote_first {
                "Remote bind address"
            } else {
                "Remote host"
            },
            "Remote port",
            &self.remote,
            (!dynamic).then_some(|value| Event::Change(Edit::RemoteHost(value))),
            (!dynamic).then_some(|value| Event::Change(Edit::RemotePort(value))),
        );
        let endpoints = if remote_first {
            column![remote, local]
        } else {
            column![local, remote]
        };
        let label = "Enable tunnel";
        let switch = checkbox(self.enabled)
            .label(label)
            .text_size(13)
            .on_toggle(|value| Event::Change(Edit::Enabled(value)));
        let validation = self.config();
        let save = validation.is_ok().then_some(Event::Save);
        let fields = column![
            accessible_action(
                switch.into(),
                1,
                accessibility::checked(Role::CheckBox, label, self.enabled),
                Some(Event::Change(Edit::Enabled(!self.enabled))),
                false,
                self.control_id("enabled")
            ),
            field("Type", self.mode_control()),
            endpoints.spacing(10),
            self.exposure_warning().map(|warning| {
                container(accessible_label(
                    text(warning)
                        .size(13)
                        .wrapping(text::Wrapping::WordOrGlyph)
                        .style(exposure_warning_style)
                        .into(),
                    10,
                    warning,
                ))
                .max_width(320)
            }),
            field(
                "Description",
                accessibility::text_value(
                    text_input("Optional description", &self.description)
                        .id(self.control_id("description"))
                        .width(200)
                        .style(dialog_design::form_input)
                        .on_input(|value| Event::Change(Edit::Description(value)))
                        .into(),
                    7,
                    "Description",
                    self.control_id("description"),
                    &self.description,
                    Some(|value| Event::Change(Edit::Description(value))),
                )
            ),
            validation
                .err()
                .map(|error| accessible_label(text(error).size(13).into(), 11, error)),
            text(super::HELP).size(12).style(text::secondary),
        ]
        .spacing(10);
        let header = container(
            text(if self.original.is_some() {
                "Edit SSH tunnel settings"
            } else {
                "Configure a new SSH tunnel"
            })
            .size(16),
        )
        .padding([12, 20])
        .width(Length::Fill)
        .style(dialog_design::header);
        let footer = row![
            space::horizontal(),
            accessible_action(
                button("Save").on_press_maybe(save.clone()).into(),
                8,
                accessibility::named(Role::Button, "Save"),
                save,
                true,
                self.control_id("save")
            ),
            accessible_action(
                button("Cancel")
                    .style(dialog_design::secondary_button)
                    .on_press(Event::Cancel)
                    .into(),
                9,
                accessibility::named(Role::Button, "Cancel"),
                Some(Event::Cancel),
                true,
                self.control_id("cancel")
            ),
        ]
        .spacing(8)
        .padding([10, 16]);
        let body = column![
            header,
            container(
                scrollable(container(fields).padding(20).width(Length::Fill))
                    .id(self.viewport.clone())
                    .height(Length::Fill)
            )
            .id(self.fields_scope.clone())
            .height(Length::Fill),
            rule::horizontal(1),
            footer,
        ]
        .height(Length::Fill);
        let body = dialog_design::on_key_press(
            container(body).id(self.focus.clone()).into(),
            |key, modifiers| {
                (*key == Key::Named(Named::Escape) && modifiers.is_empty()).then_some(Event::Cancel)
            },
        );
        focus::on_tab_cycle(
            body,
            self.focus.clone(),
            self.fields_scope.clone(),
            self.viewport.clone(),
        )
    }

    fn mode_control(&self) -> Element<'_, Event> {
        pick_list(Mode::ALL, Some(self.mode), |mode| {
            Event::Change(Edit::Mode(mode))
        })
        .width(200)
        .keyboard_navigation(self.mode_picker.clone())
        .accessibility(NodeId(2), "Tunnel type", NodeId(19), NodeId(20))
        .into()
    }

    fn endpoint_fields<'a>(
        &self,
        side: Side,
        host_label: &'static str,
        port_label: &'static str,
        endpoint: &'a Endpoint,
        host_edit: Option<fn(String) -> Event>,
        port_edit: Option<fn(String) -> Event>,
    ) -> Element<'a, Event> {
        let host_id = self.control_id(&format!("{}-host", side.name()));
        let port_id = self.control_id(&format!("{}-port", side.name()));
        let host = text_input("localhost", &endpoint.host)
            .id(host_id.clone())
            .width(200)
            .style(dialog_design::form_input)
            .on_input_maybe(host_edit);
        let port = number_input(
            text_input("", &endpoint.port)
                .id(port_id.clone())
                .on_input_maybe(port_edit),
            &endpoint.port,
            1..=65535,
            1,
            port_edit,
            174.0,
        );
        column![
            field(
                host_label,
                accessibility::text_value(
                    host.into(),
                    side.host_node(),
                    host_label,
                    host_id,
                    &endpoint.host,
                    host_edit
                )
            ),
            field(
                port_label,
                accessibility::spin(
                    port,
                    side.host_node() + 1,
                    port_label,
                    port_id,
                    &endpoint.port,
                    1..=65535,
                    port_edit
                )
            ),
        ]
        .spacing(10)
        .into()
    }
}

fn accessible_action<'a>(
    content: Element<'a, Event>,
    id: u64,
    node: iced_runtime::accessibility::Node,
    event: Option<Event>,
    accept_enter: bool,
    focus: Id,
) -> Element<'a, Event> {
    let button =
        keyboard_table::action_with_id(content, event.clone(), accept_enter, Some(focus.clone()));
    accessibility::press(button, id, node, Some(focus), event)
}

fn accessible_label<'a>(content: Element<'a, Event>, id: u64, value: &str) -> Element<'a, Event> {
    let mut node = iced_runtime::accessibility::Node::new(Role::Label);
    node.set_value(value);
    control(content, NodeId(id), node, None, |_| None)
}

fn exposure_warning_style(theme: &Theme) -> text::Style {
    let color = if theme.extended_palette().is_dark {
        Color::from_rgb8(230, 126, 34)
    } else {
        Color::from_rgb8(157, 72, 0)
    };
    text::Style { color: Some(color) }
}

fn valid_port_input(value: &str) -> bool {
    value.len() <= 5 && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn field<'a>(label: &'static str, input: impl Into<Element<'a, Event>>) -> Element<'a, Event> {
    row![text(label).size(13).width(116), input.into()]
        .align_y(Alignment::Center)
        .spacing(10)
        .into()
}

#[cfg(test)]
mod keyboard_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listener_validation_and_exposure_use_the_same_ipv6_address_in_every_mode() {
        for (mode, listener) in [
            (Mode::Local, Edit::LocalHost as fn(String) -> Edit),
            (Mode::Remote, Edit::RemoteHost),
            (Mode::Dynamic, Edit::LocalHost),
        ] {
            let mut editor = Editor::new(Id::unique(), None);
            editor.update(Edit::Mode(mode));
            for spelling in ["::1", " [::1] "] {
                editor.update(listener(spelling.into()));
                assert_eq!(
                    editor.config().unwrap().rule.bind.ip(),
                    IpAddr::V6(Ipv6Addr::LOCALHOST)
                );
                assert!(editor.exposure_warning().is_none());
            }
            for spelling in ["2001:db8::1", "[2001:db8::1]"] {
                editor.update(listener(spelling.into()));
                assert_eq!(
                    editor.config().unwrap().rule.bind.ip().to_string(),
                    "2001:db8::1"
                );
                assert_eq!(
                    editor.exposure_warning().unwrap().contains("GatewayPorts"),
                    mode == Mode::Remote
                );
            }
            for malformed in ["[127.0.0.1]", "[[::1]]", "[::1]:8080", "[localhost]"] {
                editor.update(listener(malformed.into()));
                assert!(editor.config().is_err());
            }
        }
    }

    #[test]
    fn modes_keep_both_endpoint_pairs_and_validate_the_listener() {
        let mut editor = Editor::new(Id::unique(), None);
        let local = editor.config().unwrap();
        assert_eq!(local.rule.bind.to_string(), "127.0.0.1:8080");
        assert!(matches!(
            local.rule.target,
            TunnelTarget::Local { port: 80, .. }
        ));
        editor.update(Edit::RemoteHost("192.0.2.8".into()));
        editor.update(Edit::Mode(Mode::Remote));
        let remote = editor.config().unwrap();
        assert_eq!(remote.rule.bind.to_string(), "192.0.2.8:80");
        assert!(matches!(
            remote.rule.target,
            TunnelTarget::Remote { ref host, port: 8080 } if host == "localhost"
        ));
        assert!(editor.exposure_warning().unwrap().contains("GatewayPorts"));
        editor.update(Edit::RemotePort("0".into()));
        assert!(editor.config().is_err());
        editor.update(Edit::Mode(Mode::Dynamic));
        editor.update(Edit::RemotePort("2222".into()));
        assert!(matches!(
            editor.config().unwrap().rule.target,
            TunnelTarget::Dynamic
        ));
        editor.update(Edit::Mode(Mode::Remote));
        assert!(editor.config().is_err());
        editor.update(Edit::RemotePort("65535".into()));
        assert_eq!(editor.config().unwrap().rule.bind.port(), 65535);
    }
}
