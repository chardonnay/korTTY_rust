use iced::widget::{Stack, button, column, container, row, rule, space, text, tooltip};
use iced::{Alignment, Color, Element, Length, window};

use super::{Message, Tab, TabEntry, Window, Workspace, chrome, tab_drag};

const GROUP_BAND: f32 = 22.0;
const GROUP_COLORS: [Color; 4] = [
    Color::from_rgb8(55, 174, 198),
    Color::from_rgb8(166, 138, 209),
    Color::from_rgb8(114, 172, 145),
    Color::from_rgb8(205, 153, 92),
];

impl Workspace {
    pub(super) fn tab_bar<'a>(
        &'a self,
        id: window::Id,
        window: &'a Window,
    ) -> Element<'a, Message> {
        let has_groups = self.window_settings.tab_grouping_enabled
            && window.tabs.iter().any(|entry| group_label(entry).is_some());
        let mut tabs = row![].align_y(Alignment::End);
        let mut colors = std::collections::HashMap::new();
        let mut index = 0;
        for entries in window
            .tabs
            .chunk_by(|a, b| !has_groups || group_label(a) == group_label(b))
        {
            let mut headers = row![].align_y(Alignment::Center);
            for entry in entries {
                let active = index == window.active;
                let header = match entry {
                    TabEntry::Terminal(tab) => self.terminal_tab_header(id, tab, active),
                    TabEntry::Tool(tool) => {
                        let select = button(text(self.hosted_tool_title(tool)))
                            .style(move |theme, status| {
                                chrome::tab_button_style(theme, status, active)
                            })
                            .on_press(Message::SelectTab(id, tool.id));
                        tab_drag::tool_header(select, id, tool.id)
                    }
                };
                let close = button("×")
                    .style(button::text)
                    .on_press(Message::CloseTab(id, entry.id()));
                let mut bar = Stack::new()
                    .push(
                        row![header, close]
                            .align_y(Alignment::Center)
                            .padding([0, 3]),
                    )
                    .push(
                        container(rule::vertical(1))
                            .width(Length::Fill)
                            .align_x(Alignment::End),
                    );
                if active {
                    bar = bar.push(
                        container(
                            rule::horizontal(2).style(|theme: &iced::Theme| rule::Style {
                                color: theme.palette().text,
                                radius: 0.0.into(),
                                fill_mode: rule::FillMode::Full,
                                snap: true,
                            }),
                        )
                        .height(Length::Fill)
                        .align_y(Alignment::End),
                    );
                }
                headers = headers.push(bar);
                index += 1;
            }
            if let Some(group) = group_label(&entries[0]).filter(|_| has_groups) {
                let next = colors.len() % GROUP_COLORS.len();
                let color = GROUP_COLORS[*colors.entry(group).or_insert(next)];
                tabs = tabs.push(
                    Stack::new()
                        .push(column![space::vertical().height(GROUP_BAND), headers])
                        .push(group_bracket(group, color)),
                );
            } else if has_groups {
                tabs = tabs.push(column![space::vertical().height(GROUP_BAND), headers]);
            } else {
                tabs = tabs.push(headers);
            }
        }
        tabs.into()
    }

    fn terminal_tab_header<'a>(
        &'a self,
        id: window::Id,
        tab: &'a Tab,
        selected: bool,
    ) -> Element<'a, Message> {
        let (name, connection) = self.tab_names(tab);
        let connection = connection.unwrap_or_else(|| name.clone());
        let name = if tab.custom_title.is_some() {
            name
        } else {
            format!("{name} {}", tab.id)
        };
        let (markers, security) = self.tab_security(tab);
        let label = if markers.is_empty() {
            name
        } else {
            format!("{name} · {markers}")
        };
        let mut tooltip_text = format!(
            "Connection: {}\nCreated: {}\nIncognito: {}",
            connection,
            tab.created_at
                .to_zoned(jiff::tz::TimeZone::system())
                .strftime("%F %T"),
            if tab.incognito { "Yes" } else { "No" },
        );
        if let Some(security) = security {
            tooltip_text.push('\n');
            tooltip_text.push_str(&security);
        } else {
            tooltip_text.push_str("\nProcess isolation: Off\nSandbox: Off");
        }
        let mirror_marker = self.multi_exec_tab_marker(tab);
        if let Some(marker) = &mirror_marker {
            tooltip_text.push('\n');
            tooltip_text.push_str(marker);
        }
        let mut heading = row![].spacing(5).align_y(Alignment::Center);
        if let Some(pane) = tab
            .grid
            .get(tab.primary)
            .and_then(|id| self.sessions.get(id))
        {
            let state = super::dashboard::ConnectionState::from(&pane.frame.status);
            tooltip_text.push('\n');
            tooltip_text.push_str(state.label());
            heading = heading.push(state.indicator());
        }
        if mirror_marker.is_some() {
            heading = heading.push(text("⇄").size(13));
        }
        if let Some(badge) = self.coding_agent_tab_badge(tab) {
            if let Some(glyph) = badge.glyph {
                heading = heading.push(text(glyph).size(13));
            }
            tooltip_text.push('\n');
            tooltip_text.push_str(&badge.description);
        }
        if let Some(reason) = tab.watch.attention_text() {
            heading = heading.push(text("🔔").size(13));
            tooltip_text.push('\n');
            tooltip_text.push_str(&reason);
        }
        let mark = self.terminal_tab_color(tab);
        if let Some(mark) = &mark {
            heading = heading.push(text("●").size(11).color(mark.color()));
            tooltip_text.push('\n');
            tooltip_text.push_str(&mark.description());
        }
        let frame = mark
            .filter(|_| self.window_settings.connection_color_border_enabled)
            .map(|mark| mark.color());
        let select = button(heading.push(text(label)))
            .style(move |theme, status| {
                let mut style = chrome::tab_button_style(theme, status, selected);
                if let Some(color) = frame {
                    style.border.color = color;
                    style.border.width = 1.0;
                }
                style
            })
            .on_press(Message::SelectTab(id, tab.id));
        let select = tooltip(select, text(tooltip_text), tooltip::Position::Top)
            .gap(4)
            .delay(std::time::Duration::from_millis(500))
            .style(container::bordered_box);
        self.tab_context_header(id, tab.id, tab_drag::header(select, id, tab.id))
    }
}

fn group_label(entry: &TabEntry) -> Option<&str> {
    entry.terminal()?.group.as_deref()
}

fn group_bracket(group: &str, color: Color) -> Element<'_, Message> {
    let line = move |_: &iced::Theme| rule::Style {
        color,
        radius: 0.0.into(),
        fill_mode: rule::FillMode::Full,
        snap: true,
    };
    let arm = |left| {
        column![
            rule::horizontal(1).style(line),
            container(rule::vertical(1).style(line))
                .width(Length::Fill)
                .height(5)
                .align_x(if left {
                    Alignment::Start
                } else {
                    Alignment::End
                }),
        ]
        .width(Length::FillPortion(1))
    };
    row![
        arm(true),
        container(text(group).size(12))
            .width(Length::FillPortion(3))
            .align_x(Alignment::Center)
            .clip(true),
        arm(false),
    ]
    .height(GROUP_BAND)
    .padding([0, 3])
    .spacing(4)
    .align_y(Alignment::Center)
    .into()
}
