use iced::keyboard::{Key, key::Named};
use iced::widget::{
    self, Id, column, container, pick_list, row, rule, scrollable, space, text, text_input,
};
use iced::{Alignment, Element, Font, Length, Size, Task, window};

use crate::connection_window::color_picker::{self, Target, ThemeColor};
use crate::terminal_view::background_image::Images;
use crate::workspace::dialog_placement::escape::{on_key_press, on_unhandled_key_press};

use super::super::{Desktop, DialogKind, Message, Section, Setting, WindowSettings, Workspace};
use super::{
    CursorStyle, Edit, Editor, FontFamily, MAX_TERMINAL_FONT, MIN_TERMINAL_FONT, action_id,
    agent_preview, dialog_design, keyboard_table, preview,
};

fn label_font() -> Font {
    dialog_design::ui_font(iced::font::Weight::Normal)
}

#[derive(Clone, Debug)]
pub(crate) enum Action {
    Focus,
    Edit(Edit),
    Palette(color_picker::Edit),
}

pub(in super::super) struct Window {
    pub(in super::super) id: window::Id,
    source: Edit,
    trigger: Id,
    pub(in super::super) name: Id,
    pub(in super::super) scroll: Id,
    fields: Id,
    scope: Id,
    family: Id,
    cursor: Id,
    pub(in super::super) palette: color_picker::Picker,
}

impl Window {
    pub(in super::super) fn title(&self) -> &'static str {
        if matches!(self.source, Edit::Modify) {
            "Edit Theme"
        } else {
            "New Theme"
        }
    }

    fn focus(&self) -> Task<Desktop> {
        widget::operation::focus(self.name.clone())
            .chain(widget::operation::select_all(self.name.clone()))
    }
}

impl Editor {
    pub(in super::super) fn window_view<'a>(
        &'a self,
        prompt: &'a Window,
        preferences: &'a WindowSettings,
        images: &'a Images,
    ) -> Option<Element<'a, Desktop>> {
        let form = self.form.as_ref()?;
        let can_save = !form.name.trim().is_empty()
            && form.parsed_size().is_some()
            && !form.background.working();
        let name = text_input("Theme name", &form.name)
            .id(prompt.name.clone())
            .font(label_font())
            .size(13)
            .padding([7, 10])
            .style(dialog_design::form_input)
            .width(250)
            .on_input(Edit::Name);
        let size = dialog_design::number_input(
            text_input("", &form.font_size)
                .font(label_font())
                .on_input(Edit::FontSize),
            &form.font_size,
            i64::from(MIN_TERMINAL_FONT)..=i64::from(MAX_TERMINAL_FONT),
            1,
            Some(Edit::FontSize),
            54.0,
        );
        let fields = Element::from(
            column![
                field("Name", name),
                field(
                    "Font Family",
                    selector(
                        pick_list(FontFamily::ALL, Some(form.scheme.family), Edit::Family),
                        200,
                        prompt.family.clone(),
                    )
                ),
                field("Font Size", size),
            ]
            .spacing(10),
        )
        .map(Action::Edit);
        let [
            foreground,
            background,
            cursor,
            agent_background,
            agent_border,
            agent_text,
            agent_muted,
            agent_accent,
            agent_error,
        ] = ThemeColor::ALL;
        let swatch = |channel: ThemeColor| {
            let (explicit, inherited) = form.color(channel);
            field(
                channel.label(),
                prompt.palette.view_with_inheritance(
                    Target::Theme(channel),
                    explicit,
                    Some(inherited),
                    true,
                ),
            )
            .map(Action::Palette)
        };
        let cursor_style = field(
            "Cursor Style",
            selector(
                pick_list(
                    CursorStyle::ALL,
                    Some(form.scheme.cursor_style),
                    Edit::Cursor,
                ),
                180,
                prompt.cursor.clone(),
            ),
        )
        .map(Action::Edit);
        let background_controls = form
            .background
            .view(self.background_handle(images, form.background.asset));
        let sample = Element::from(
            column![
                text("Theme Preview").size(13).font(label_font()),
                preview(
                    &form.name,
                    preferences.colors.appearance(Some(form.scheme)),
                    form.scheme.family.font(),
                    form.scheme.font_size,
                    252.into()
                ),
                agent_preview(form.scheme, form.agent_colors),
            ]
            .spacing(8),
        )
        .map(Action::Edit);
        let body = column![
            fields,
            separator(),
            column![
                swatch(foreground),
                swatch(background),
                swatch(cursor),
                cursor_style
            ]
            .spacing(10),
            separator(),
            column![
                text("Terminal AI agent panel").size(13).font(Font {
                    weight: iced::font::Weight::Bold,
                    ..label_font()
                }),
                swatch(agent_background),
                swatch(agent_border),
                swatch(agent_text),
                swatch(agent_muted),
                swatch(agent_accent),
                swatch(agent_error),
            ]
            .spacing(10),
            separator(),
            sample,
            background_controls.map(|edit| Action::Edit(Edit::Background(edit))),
        ]
        .padding([32, 32])
        .spacing(20)
        .width(Length::Fill);
        let cancel = Action::Edit(Edit::Cancel);
        let save = Action::Edit(Edit::Apply);
        let footer_button = |label, action: Option<Action>, primary| {
            let button = widget::button(text(label).font(label_font()).size(13).center())
                .width(70)
                .padding([7, 8])
                .on_press_maybe(action.clone());
            keyboard_table::action_with_id(
                if primary {
                    button.into()
                } else {
                    button.style(dialog_design::form_button).into()
                },
                action,
                true,
                None,
            )
        };
        let problem = self.problem.or_else(|| {
            form.parsed_size()
                .is_none()
                .then_some("Enter a font size between 8 and 72.")
        });
        let footer = column![
            problem.map(|problem| text(problem)
                .font(label_font())
                .size(13)
                .style(text::danger)),
            row![
                space::horizontal(),
                footer_button("Cancel", Some(cancel), false),
                footer_button("Save", can_save.then_some(save), true)
            ]
            .spacing(10),
        ]
        .spacing(8)
        .padding([12, 13]);
        let content = container(column![
            container(
                scrollable(body)
                    .id(prompt.scroll.clone())
                    .translate_cursor_moves(true)
                    .height(Length::Fill)
            )
            .id(prompt.fields.clone())
            .height(Length::Fill),
            footer,
        ])
        .id(prompt.scope.clone())
        .width(Length::Fill)
        .height(Length::Fill);
        let content = dialog_design::focus::on_tab_cycle(
            content.into(),
            prompt.scope.clone(),
            prompt.fields.clone(),
            prompt.scroll.clone(),
        );
        let content = on_key_press(content, |key, modifiers| match key {
            Key::Named(Named::Escape) if modifiers.is_empty() => Some(Action::Edit(Edit::Cancel)),
            _ => None,
        });
        let content = on_unhandled_key_press(content, move |key, modifiers| {
            (can_save && *key == Key::Named(Named::Enter) && modifiers.is_empty())
                .then_some(Action::Edit(Edit::Apply))
        });
        let id = prompt.id;
        Some(content.map(move |action| Desktop::Settings(Message::ThemeForm(id, action))))
    }
}

fn field<'a, M: 'a>(label: &'static str, control: impl Into<Element<'a, M>>) -> Element<'a, M> {
    row![
        text(label)
            .font(label_font())
            .size(13)
            .width(118)
            .wrapping(text::Wrapping::None),
        control.into()
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .into()
}

fn selector<'a, T, L, V>(
    picker: widget::PickList<'a, T, L, V, Edit>,
    width: u32,
    id: Id,
) -> Element<'a, Edit>
where
    T: Clone + ToString + PartialEq + 'a,
    L: std::borrow::Borrow<[T]> + 'a,
    V: std::borrow::Borrow<T> + 'a,
{
    picker
        .keyboard_navigation(id)
        .font(label_font())
        .text_size(13)
        .style(dialog_design::form_select)
        .padding([6, 10])
        .width(width)
        .into()
}

fn separator() -> Element<'static, Action> {
    container(rule::horizontal(1)).width(364).into()
}

impl Workspace {
    pub(in super::super) fn theme_form_for(&self, owner: window::Id) -> Option<window::Id> {
        let settings = self
            .settings
            .0
            .as_ref()
            .filter(|dialog| dialog.id == owner)?;
        Some(settings.theme_window.as_ref()?.id)
    }

    pub(in super::super) fn open_theme_form(
        &mut self,
        owner: window::Id,
        edit: Edit,
    ) -> Task<Desktop> {
        let Some(dialog) = self
            .settings
            .dialog_mut(owner)
            .filter(|dialog| dialog.section == Section::Themes)
        else {
            return Task::none();
        };
        let themes = &mut dialog.draft.preferences.themes;
        let can_add = themes.can_add();
        let _ = dialog.themes.update(themes, edit.clone());
        if !dialog.themes.form_open() {
            return Task::none();
        }
        let trigger = action_id(&edit, dialog.input_target(Setting::Themes, true), can_add);
        let (id, opened) = self.open_owned_placed_dialog(
            owner,
            DialogKind::ThemeEditor,
            window::Settings {
                size: Size::new(520.0, 740.0),
                min_size: Some(Size::new(420.0, 340.0)),
                exit_on_close_request: false,
                ..window::Settings::default()
            },
            Some(|id| Desktop::Settings(Message::ThemeForm(id, Action::Focus))),
        );
        if let Some(dialog) = self.settings.dialog_mut(owner) {
            dialog.theme_window = Some(Window {
                id,
                source: edit,
                trigger,
                name: Id::unique(),
                scroll: Id::unique(),
                fields: Id::unique(),
                scope: Id::unique(),
                family: Id::unique(),
                cursor: Id::unique(),
                palette: color_picker::Picker::default(),
            });
        }
        opened
    }

    pub(in super::super) fn update_theme_form(
        &mut self,
        id: window::Id,
        action: Action,
    ) -> Task<Desktop> {
        let themed_child = self.settings_color_for(id);
        if let Some(child) = themed_child
            && !matches!(
                &action,
                Action::Edit(Edit::Background(super::background::Action::Loaded(..)))
            )
        {
            return window::gain_focus(child);
        }
        let Some(dialog) = self.settings.0.as_mut() else {
            return Task::none();
        };
        let Some(prompt) = dialog
            .theme_window
            .as_mut()
            .filter(|prompt| prompt.id == id)
        else {
            return Task::none();
        };
        match action {
            Action::Focus => prompt.focus(),
            Action::Palette(edit) => self.update_theme_palette(id, edit),
            Action::Edit(Edit::Cancel) if prompt.palette.is_open() => {
                let focus = prompt.palette.focus(&color_picker::Edit::Close);
                prompt.palette.close();
                focus
            }
            Action::Edit(edit) => {
                let selected = dialog.draft.preferences.themes.selected();
                let task = dialog
                    .themes
                    .update(&mut dialog.draft.preferences.themes, edit);
                if dialog.draft.preferences.themes.selected() != selected {
                    dialog.colors.profile_changed();
                }
                if dialog.themes.form_open() {
                    task.map(move |edit| {
                        Desktop::Settings(Message::ThemeForm(id, Action::Edit(edit)))
                    })
                } else {
                    self.close_theme_form(id).unwrap_or_else(Task::none)
                }
            }
        }
    }

    pub(in super::super) fn close_theme_form(&mut self, id: window::Id) -> Option<Task<Desktop>> {
        let dialog = self.settings.0.as_mut()?;
        if dialog.theme_window.as_ref()?.id != id {
            return None;
        }
        let prompt = dialog.theme_window.take()?;
        let _ = dialog
            .themes
            .update(&mut dialog.draft.preferences.themes, Edit::Cancel);
        let owner = dialog.id;
        Some(
            self.close_placed_dialog_and_focus(id, owner)
                .chain(widget::operation::focus(prompt.trigger)),
        )
    }
}
