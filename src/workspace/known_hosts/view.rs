use std::path::Path;

use iced::widget::{
    button, column, container, responsive, row, rule, scrollable, space, text, text_input,
};
use iced::{Alignment, Element, Font, Length, window};
use kortty_ssh::{ImportConflict, ImportReport, TrustedHost};

use crate::sftp_window::{Directory, EntryKind, EntryName, Location};
use crate::workspace::dialog_design;

use super::{Desktop, KnownHosts, Message, Mode, PAGE_SIZE, SortColumn, Workspace, wrap};

const MIN_TABLE_WIDTH: f32 = 1000.0;
const HOST_WIDTH: f32 = 180.0;
const PORT_WIDTH: f32 = 60.0;
const ALGORITHM_WIDTH: f32 = 152.0;
const DATE_WIDTH: f32 = 133.0;

impl Workspace {
    pub(in crate::workspace) fn known_hosts_view(
        &self,
        id: window::Id,
    ) -> Option<Element<'_, Desktop>> {
        let tool = self.known_hosts.get(&id)?;
        Some(
            tool.view(
                self.host_pins_locked(),
                self.clipboard.policy.problem.is_none(),
            )
            .map(move |message| wrap(id, message)),
        )
    }
}

impl KnownHosts {
    fn view(&self, locked: bool, can_import: bool) -> Element<'_, Message> {
        let body = match &self.mode {
            Mode::Table => self.table(locked, can_import),
            Mode::Remove(pin) => self.remove(pin, locked),
            Mode::Source { path, browse } => self.source(path, browse.as_deref()),
            Mode::Review(review) => self.report(review.report(), Some(can_import)),
            Mode::Summary(report) => self.report(report, None),
        };
        let mut content = column![body].spacing(8);
        if let Some(error) = &self.load_error {
            content =
                content.push(text(format!("Could not load trusted host keys ({error}).")).size(13));
        }
        if let Some(status) = &self.status {
            content = content.push(text(status).size(13));
        }
        if locked {
            content = content.push(
                text("Managed policy locks removal and replacement of trusted SSH keys.").size(13),
            );
        }
        content
            .push(row![
                space::horizontal(),
                dialog_design::secondary_action("Close")
                    .on_press_maybe((!self.writing()).then_some(Message::Close)),
            ])
            .padding(12)
            .height(Length::Fill)
            .into()
    }

    fn table(&self, locked: bool, can_import: bool) -> Element<'_, Message> {
        responsive(move |size| self.table_body(locked, can_import, size.width)).into()
    }

    fn table_body(&self, locked: bool, can_import: bool, width: f32) -> Element<'_, Message> {
        let needle = self.query.trim().to_ascii_lowercase();
        let mut lines = column![].spacing(1);
        let rows = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, row)| row.matches(&needle));
        let mut count = 0;
        for (index, item) in rows.skip(self.page * PAGE_SIZE).take(PAGE_SIZE) {
            let columns = table_row(
                text(item.pin.endpoint.host())
                    .size(13)
                    .wrapping(text::Wrapping::None),
                text(item.pin.endpoint.port()).size(13),
                text(&item.algorithm).size(13),
                text(&item.fingerprint)
                    .font(Font::MONOSPACE)
                    .size(13)
                    .wrapping(text::Wrapping::None),
                text(&item.date).size(13),
            );
            let selected = self.selected == Some(index);
            lines = lines.push(
                button(columns)
                    .width(Length::Fill)
                    .padding([6, 8])
                    .style(move |theme, status| {
                        dialog_design::table_button(theme, status, selected)
                    })
                    .on_press_maybe(self.ready().then(|| Message::Select(item.pin.clone()))),
            );
            count += 1;
        }
        let body: Element<'_, Message> = if count == 0 && self.load_error.is_none() {
            let label = if self.busy() {
                "Loading trusted SSH host keys…"
            } else if self.entries.is_empty() {
                "There are no trusted SSH host keys."
            } else {
                "No trusted host keys match this search."
            };
            container(text(label).size(13))
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .into()
        } else {
            scrollable(lines)
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        };
        let header = container(
            row![
                self.header_cell(SortColumn::Host, "Host", HOST_WIDTH),
                self.header_cell(SortColumn::Port, "Port", PORT_WIDTH),
                self.header_cell(SortColumn::Algorithm, "Algorithm", ALGORITHM_WIDTH),
                self.header_cell(SortColumn::Fingerprint, "SHA-256 Fingerprint", Length::Fill),
                self.header_cell(SortColumn::TrustedSince, "Trusted Since", DATE_WIDTH),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([7, 8])
        .width(Length::Fill)
        .style(dialog_design::header);
        let grid = column![header, body].height(Length::Fill);
        let grid: Element<'_, Message> = if width < MIN_TABLE_WIDTH {
            scrollable(container(grid).width(MIN_TABLE_WIDTH).height(Length::Fill))
                .direction(scrollable::Direction::Horizontal(
                    scrollable::Scrollbar::new().width(8).scroller_width(8),
                ))
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        } else {
            grid.into()
        };
        let controls = row![
            dialog_design::secondary_action("Remove…").on_press_maybe(
                (self.ready() && !locked && self.selected.is_some()).then_some(Message::Remove)
            ),
            dialog_design::secondary_action("Import from known_hosts…")
                .on_press_maybe((self.ready() && can_import).then_some(Message::Import)),
            dialog_design::secondary_action("Reload")
                .on_press_maybe((!self.busy()).then_some(Message::Reload)),
            space::horizontal(),
            self.pagination(),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .wrap();
        column![
            text_input("Search host, port, algorithm or fingerprint", &self.query)
                .size(13)
                .padding([5, 8])
                .style(dialog_design::form_input)
                .on_input(Message::Search),
            grid,
            controls,
        ]
        .spacing(8)
        .height(Length::Fill)
        .into()
    }

    fn header_cell(
        &self,
        column: SortColumn,
        label: &'static str,
        width: impl Into<Length>,
    ) -> Element<'_, Message> {
        button(
            row![
                text(label)
                    .size(13)
                    .font(dialog_design::ui_font(iced::font::Weight::Bold)),
                self.sort
                    .indicator(column, None)
                    .map(|indicator| text(indicator).size(13)),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        )
        .padding(0)
        .width(width)
        .style(button::text)
        .on_press_maybe(self.ready().then_some(Message::Sort(column)))
        .into()
    }

    fn remove(&self, pin: &TrustedHost, locked: bool) -> Element<'_, Message> {
        column![
            text(format!("Remove the trusted SSH key for {}?", pin.endpoint)).size(20),
            text("The next connection will require first-use verification again."),
            text(pin.key.algorithm()),
            text(pin.key.fingerprint()).font(Font::MONOSPACE),
            row![
                dialog_design::secondary_action("Cancel")
                    .on_press_maybe((!self.busy()).then_some(Message::Back)),
                button(text("Remove trusted key").size(13))
                    .padding([6, 10])
                    .style(button::danger)
                    .on_press_maybe((self.ready() && !locked).then_some(Message::ConfirmRemoval)),
            ]
            .spacing(8),
            space::vertical(),
        ]
        .spacing(12)
        .height(Length::Fill)
        .into()
    }

    fn source<'a>(&'a self, path: &'a str, browse: Option<&'a Directory>) -> Element<'a, Message> {
        let absolute = Path::new(path).is_absolute();
        let parent = Path::new(path).parent().filter(|path| path.is_absolute());
        let open_directory = parent.map(|path| Message::Browse(path.to_path_buf()));
        let fields = row![
            text_input("Absolute path to an OpenSSH known_hosts file", path)
                .size(13)
                .padding([5, 8])
                .style(dialog_design::form_input)
                .on_input(Message::SourcePath)
                .on_submit_maybe((absolute && self.ready()).then_some(Message::Preview)),
            dialog_design::secondary_action("Browse…")
                .on_press_maybe(open_directory.filter(|_| !self.busy())),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        let mut body = column![text("Import from known_hosts").size(15), fields].spacing(8);
        if let Some(directory) = browse
            && let Location::Local(base) = &directory.path
        {
            let mut choices = column![
                text(directory.path.display()).size(13),
                dialog_design::secondary_action("Parent folder").on_press_maybe(
                    base.parent()
                        .filter(|_| !self.busy())
                        .map(|path| Message::Browse(path.to_path_buf()))
                ),
                rule::horizontal(1),
            ]
            .spacing(4);
            for entry in directory
                .entries
                .iter()
                .filter(|entry| matches!(entry.kind, EntryKind::Directory | EntryKind::File))
                .take(512)
            {
                let EntryName::Local(name) = &entry.name else {
                    continue;
                };
                let file = base.join(name);
                let action = if entry.kind == EntryKind::Directory {
                    file.to_str().map(|_| Message::Browse(file.clone()))
                } else {
                    file.to_str()
                        .map(|file| Message::SourcePath(file.to_owned()))
                };
                let label = if entry.kind == EntryKind::Directory {
                    format!("{}/", entry.display)
                } else {
                    entry.display.clone()
                };
                choices = choices.push(
                    button(text(label).size(13))
                        .width(Length::Fill)
                        .style(|theme, state| dialog_design::table_button(theme, state, false))
                        .on_press_maybe(action.filter(|_| !self.busy())),
                );
            }
            body = body.push(scrollable(choices).height(Length::Fill));
        } else {
            body = body.push(space::vertical());
        }
        body.push(
            row![
                dialog_design::secondary_action("Cancel")
                    .on_press_maybe((!self.busy()).then_some(Message::Back)),
                button(text("Review file").size(13))
                    .padding([6, 10])
                    .on_press_maybe((absolute && self.ready()).then_some(Message::Preview)),
            ]
            .spacing(8),
        )
        .height(Length::Fill)
        .into()
    }

    fn report<'a>(
        &'a self,
        report: &'a ImportReport,
        preview: Option<bool>,
    ) -> Element<'a, Message> {
        let title = if preview.is_some() {
            "Review the OpenSSH import"
        } else {
            "OpenSSH import complete"
        };
        let summary = format!(
            "{} {} · {} already trusted · {} conflicts · {} alternative keys",
            report.added.len(),
            if preview.is_some() {
                "new keys"
            } else {
                "added"
            },
            report.already_trusted,
            report.conflicts.len(),
            report.additional_keys
        );
        let skipped = &report.skipped;
        let detail = format!(
            "Skipped · {} hashed · {} CA · {} host patterns · {} unsupported · {} malformed · {} revoked markers · {} revoked candidates",
            skipped.hashed,
            skipped.authorities,
            skipped.patterns,
            skipped.unsupported,
            skipped.malformed,
            skipped.revoked,
            skipped.revoked_candidates,
        );
        let mut header =
            column![text(title).size(20), text(summary), text(detail).size(13)].spacing(6);
        if !skipped.malformed_lines.is_empty() {
            let lines = skipped
                .malformed_lines
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            let remaining = skipped
                .malformed
                .saturating_sub(skipped.malformed_lines.len());
            let suffix = if remaining == 0 {
                String::new()
            } else {
                format!(" and {remaining} more")
            };
            header = header.push(text(format!("Malformed lines {lines}{suffix}")).size(12));
        }
        if report.needs_review != 0 {
            header = header.push(text(format!("{} endpoints became available after review. Review the file again to import them.", report.needs_review)).size(13));
        }
        if preview.is_some() && !report.added.is_empty() {
            header = header.push(
                text("Confirm only keys whose fingerprints you verified through a trusted source.")
                    .size(13),
            );
        }
        let revoked = report.trusted_but_revoked.iter().map(|host| {
            format!(
                "Still trusted and marked revoked in the file · {}  {}",
                host.endpoint,
                host.key.fingerprint(),
            )
        });
        let details = column(
            report
                .added
                .iter()
                .map(review_key_label)
                .chain(
                    report
                        .conflicts
                        .iter()
                        .map(|conflict| review_conflict_label(conflict, true)),
                )
                .chain(revoked)
                .skip(self.page * PAGE_SIZE)
                .take(PAGE_SIZE)
                .map(|line| text(line).font(Font::MONOSPACE).size(13).into()),
        )
        .spacing(8);
        let mut controls = row![
            dialog_design::secondary_action(if preview.is_some() { "Cancel" } else { "Back" })
                .on_press_maybe((!self.busy()).then_some(Message::Back))
        ]
        .spacing(8);
        if let Some(can_import) = preview {
            controls = controls.push(
                button(text("Import verified keys").size(13))
                    .padding([6, 10])
                    .on_press_maybe(
                        (can_import && self.ready() && !report.added.is_empty())
                            .then_some(Message::ApplyImport),
                    ),
            );
        }
        controls = controls.push(space::horizontal()).push(self.pagination());
        column![
            header,
            scrollable(details).height(Length::Fill).width(Length::Fill),
            controls
        ]
        .spacing(8)
        .height(Length::Fill)
        .into()
    }

    fn pagination(&self) -> Element<'_, Message> {
        let pages = self.visible_count().div_ceil(PAGE_SIZE);
        if pages < 2 {
            return space::horizontal().width(0).into();
        }
        row![
            dialog_design::secondary_action("‹")
                .on_press_maybe((!self.busy() && self.page > 0).then_some(Message::Page(false))),
            text(format!("{} / {pages}", self.page + 1)).size(13),
            dialog_design::secondary_action("›").on_press_maybe(
                (!self.busy() && self.page + 1 < pages).then_some(Message::Page(true))
            ),
        ]
        .spacing(5)
        .align_y(Alignment::Center)
        .into()
    }
}

pub(in crate::workspace) fn review_key_label(host: &TrustedHost) -> String {
    format!(
        "{}  {}  {}",
        host.endpoint,
        host.key.algorithm(),
        host.key.fingerprint()
    )
}

pub(in crate::workspace) fn review_conflict_label(
    conflict: &ImportConflict,
    show_line: bool,
) -> String {
    let origin = if show_line {
        format!(" · source line {}", conflict.line)
    } else {
        String::new()
    };
    format!(
        "Conflict at {}{origin}\n    Trusted {}\n    In file {}",
        conflict.endpoint,
        conflict.trusted.fingerprint(),
        conflict.offered.fingerprint(),
    )
}

fn table_row<'a>(
    host: text::Text<'a>,
    port: text::Text<'a>,
    algorithm: text::Text<'a>,
    fingerprint: text::Text<'a>,
    date: text::Text<'a>,
) -> Element<'a, Message> {
    row![
        host.width(HOST_WIDTH),
        port.width(PORT_WIDTH),
        algorithm.width(ALGORITHM_WIDTH),
        fingerprint.width(Length::Fill),
        date.width(DATE_WIDTH),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}
