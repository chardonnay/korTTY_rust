use iced::widget::{
    button, checkbox, column, container, responsive, row, scrollable, space, text, text_input,
};
use iced::{Alignment, Element, Length};

use crate::workspace::dialog_design;

pub(super) const NAME_INPUT: &str = "environment-name";

use super::catalog::{Catalog, Entry, MAX_NAME, Rgb};

#[derive(Clone, Debug)]
pub enum Message {
    Select(String),
    Add,
    Rename,
    Name(String),
    ApplyName,
    Delete,
    ConfirmDelete(String),
    CancelEdit,
    UseColor(bool),
    Color(String),
    Save,
    Cancel,
}

pub(super) struct Dialog {
    pub(super) draft: Catalog,
    pub(super) error: Option<String>,
    pub(super) read_only: bool,
    selection: Option<String>,
    color_text: String,
    prompt: Option<Prompt>,
    pub(super) prompt_scope: iced::widget::Id,
}

enum Prompt {
    Add(String),
    Rename(String),
    Delete(String),
}

impl Dialog {
    pub(super) fn new(draft: Catalog, error: Option<String>) -> Self {
        Self {
            read_only: error.is_some(),
            draft,
            error,
            selection: None,
            color_text: String::new(),
            prompt: None,
            prompt_scope: iced::widget::Id::unique(),
        }
    }

    pub(super) fn selected(&self) -> Option<Entry<'_>> {
        self.draft.get(self.selection.as_deref()?)
    }

    pub(super) fn ready(&self) -> bool {
        !self.read_only && self.prompt.is_none() && !self.invalid_color()
    }

    fn invalid_color(&self) -> bool {
        self.selected().and_then(|entry| entry.color).is_some()
            && Rgb::parse(&self.color_text).is_none()
    }

    pub(super) fn update(&mut self, message: Message, usage: Option<usize>) {
        if let Message::Select(id) = message {
            if self.prompt.is_none() && self.draft.get(&id).is_some() {
                self.select(id);
            }
            return;
        }
        if self.read_only {
            return;
        }
        self.error = None;
        match message {
            Message::Add if self.prompt.is_none() => self.prompt = Some(Prompt::Add(String::new())),
            Message::Rename if self.prompt.is_none() => {
                if let Some(entry) = self.selected().filter(|entry| !entry.built_in) {
                    self.prompt = Some(Prompt::Rename(entry.label.to_owned()));
                }
            }
            Message::Name(mut value) => {
                value.truncate(value.floor_char_boundary(MAX_NAME));
                if let Some(Prompt::Add(name) | Prompt::Rename(name)) = &mut self.prompt {
                    *name = value;
                }
            }
            Message::ApplyName => self.apply_name(),
            Message::Delete if self.prompt.is_none() => {
                if let Some(entry) = self.selected().filter(|entry| !entry.built_in)
                    && usage == Some(0)
                {
                    self.prompt = Some(Prompt::Delete(entry.id.to_owned()));
                }
            }
            Message::ConfirmDelete(id) if matches!(&self.prompt, Some(Prompt::Delete(active)) if active == &id) =>
            {
                self.prompt = None;
                if usage == Some(0) {
                    if self.draft.remove(&id) {
                        self.selection = None;
                        self.color_text.clear();
                    }
                } else {
                    self.error = Some("A credential uses this environment.".into());
                }
            }
            Message::CancelEdit => self.prompt = None,
            Message::UseColor(enabled) if self.prompt.is_none() => {
                if let Some(id) = &self.selection {
                    let color =
                        enabled.then(|| Rgb::parse(&self.color_text).unwrap_or(Rgb::PRESETS[0].0));
                    self.draft.set_color(id, color);
                    self.color_text = color.map_or_else(String::new, |color| color.to_string());
                }
            }
            Message::Color(mut value) if self.prompt.is_none() => {
                if let Some(entry) = self.selected().filter(|entry| entry.color.is_some()) {
                    let id = entry.id.to_owned();
                    value.truncate(value.floor_char_boundary(16));
                    if let Some(color) = Rgb::parse(&value) {
                        self.draft.set_color(&id, Some(color));
                    }
                    self.color_text = value;
                }
            }
            _ => {}
        }
    }

    fn apply_name(&mut self) {
        let result = match self.prompt.as_ref() {
            Some(Prompt::Add(name)) => self.draft.add(name),
            Some(Prompt::Rename(name)) => {
                let Some(id) = &self.selection else {
                    return;
                };
                self.draft.rename(id, name).map(|()| id.clone())
            }
            _ => return,
        };
        match result {
            Ok(id) => {
                self.prompt = None;
                self.select(id);
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    fn select(&mut self, id: String) {
        self.color_text = self
            .draft
            .get(&id)
            .and_then(|entry| entry.color)
            .map_or_else(String::new, |color| color.to_string());
        self.selection = Some(id);
    }

    pub(super) fn prompt_title(&self) -> Option<&'static str> {
        match self.prompt.as_ref()? {
            Prompt::Add(_) => Some("Add environment"),
            Prompt::Rename(_) => Some("Rename environment"),
            Prompt::Delete(_) => Some("Delete environment"),
        }
    }

    pub(super) fn view(&self, usage: Option<usize>) -> Element<'_, Message> {
        column![
            container(text("Manage environments for credentials. Built-in environments cannot be renamed or deleted.").size(14))
                .width(Length::Fill)
                .padding([10, 14])
                .style(dialog_design::header),
            responsive(move |size| self.body(usage, size.height)),
            row![
                space::horizontal(),
                dialog_design::secondary_action("Cancel").on_press(Message::Cancel),
                button(text("OK").size(13))
                    .padding([6, 14])
                    .on_press_maybe(self.ready().then_some(Message::Save)),
            ]
            .spacing(8)
            .padding([9, 14]),
        ]
        .height(Length::Fill)
        .into()
    }

    fn body(&self, usage: Option<usize>, height: f32) -> Element<'_, Message> {
        let editable = !self.read_only && self.prompt.is_none();
        let selected = self.selected();
        let colored = selected.is_some_and(|entry| entry.color.is_some());
        let mut entries = column![].spacing(0).width(Length::Fill);
        for entry in self.draft.entries() {
            let selected = self.selection.as_deref() == Some(entry.id);
            let name = row![
                entry
                    .color
                    .map(|color| text("■").size(13).color(color.color())),
                text(entry.label).size(13),
                entry.built_in.then(|| text("(built-in)").size(13)),
            ]
            .align_y(Alignment::Center)
            .spacing(5);
            entries = entries.push(
                button(name)
                    .padding([4, 8])
                    .style(move |theme, status| {
                        dialog_design::table_button(theme, status, selected)
                    })
                    .width(Length::Fill)
                    .on_press_maybe(
                        self.prompt
                            .is_none()
                            .then(|| Message::Select(entry.id.to_owned())),
                    ),
            );
        }
        let presets = Rgb::PRESETS
            .into_iter()
            .fold(row![].spacing(4), |row, (color, label)| {
                row.push(
                    button(
                        row![
                            text("■").size(12).color(color.color()),
                            text(label).size(12)
                        ]
                        .spacing(4),
                    )
                    .padding([4, 6])
                    .style(dialog_design::secondary_button)
                    .on_press_maybe(editable.then(|| Message::Color(color.to_string()))),
                )
            });
        let actions = row![
            dialog_design::secondary_action("Add").on_press_maybe(editable.then_some(Message::Add)),
            dialog_design::secondary_action("Rename").on_press_maybe(
                (editable && selected.is_some_and(|entry| !entry.built_in))
                    .then_some(Message::Rename)
            ),
            dialog_design::secondary_action("Delete").on_press_maybe(
                (editable && usage == Some(0) && selected.is_some_and(|entry| !entry.built_in))
                    .then_some(Message::Delete)
            ),
        ]
        .spacing(8)
        .wrap();
        let color = row![
            text("Tab color:").size(13),
            checkbox(colored)
                .label("Mark this environment's tabs with a color")
                .size(15)
                .text_size(13)
                .on_toggle_maybe((editable && selected.is_some()).then_some(Message::UseColor)),
            text_input("#RRGGBB", &self.color_text)
                .size(13)
                .width(112)
                .style(dialog_design::form_input)
                .on_input_maybe((editable && colored).then_some(Message::Color)),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .wrap();
        let reserved = if colored { 244.0 } else { 185.0 };
        let content = column![
            text("Environments:").size(13),
            container(scrollable(entries).width(Length::Fill).height(Length::Fill))
                .width(Length::Fill)
                .height((height - reserved).max(116.0))
                .style(dialog_design::page),
            actions,
            color,
            colored.then(|| presets.wrap()),
            self.invalid_color().then(|| text("Enter #RGB or #RRGGBB.").size(12).style(text::danger)),
            text("A terminal tab signed in with a stored SSH credential in this environment shows the color unless its connection or folder defines a color.")
                .size(12)
                .style(text::secondary),
            text("Add custom environments or rename and delete your own. The first four are built-in.")
                .size(12)
                .style(text::secondary),
            usage.filter(|&count| count > 0).map(|count| text(format!("Used by {count} credential(s)")).size(12)),
            self.error.as_deref().filter(|_| self.prompt.is_none()).map(|error| text(error).size(12).style(text::danger)),
        ]
        .spacing(10)
        .padding([14, 20]);
        scrollable(container(content).padding([0, 5]))
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    pub(super) fn prompt_view(&self, usage: Option<usize>) -> Option<Element<'_, Message>> {
        let prompt = self.prompt.as_ref()?;
        let (heading, input, accept) = match prompt {
            Prompt::Add(value) | Prompt::Rename(value) => (
                if matches!(prompt, Prompt::Add(_)) {
                    "New environment name:".into()
                } else {
                    "Environment name:".into()
                },
                Some(
                    text_input("Environment name", value)
                        .id(NAME_INPUT)
                        .size(13)
                        .style(dialog_design::form_input)
                        .on_input(Message::Name)
                        .on_submit(Message::ApplyName),
                ),
                button(text("OK").size(13))
                    .padding([6, 14])
                    .on_press_maybe((!value.trim().is_empty()).then_some(Message::ApplyName)),
            ),
            Prompt::Delete(id) => (
                format!(
                    "Delete {}?",
                    self.selected()
                        .map_or("this environment", |entry| entry.label)
                ),
                None,
                button(text("Delete").size(13))
                    .style(button::danger)
                    .padding([6, 14])
                    .on_press_maybe((usage == Some(0)).then(|| Message::ConfirmDelete(id.clone()))),
            ),
        };
        Some(
            container(
                column![
                    container(text(heading).size(15))
                        .width(Length::Fill)
                        .padding([10, 14])
                        .style(dialog_design::header),
                    scrollable(
                        column![
                            input,
                            self.error
                                .as_deref()
                                .map(|error| text(error).size(12).style(text::danger)),
                        ]
                        .spacing(8)
                        .padding(14)
                    )
                    .height(Length::Fill),
                    row![
                        space::horizontal(),
                        dialog_design::secondary_action("Cancel").on_press(Message::CancelEdit),
                        accept,
                    ]
                    .spacing(8)
                    .padding([8, 14]),
                ]
                .height(Length::Fill),
            )
            .id(self.prompt_scope.clone())
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
        )
    }
}
