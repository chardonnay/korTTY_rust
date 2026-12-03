use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use iced::font::Weight;
use iced::widget::image;
use iced::widget::{button, checkbox, column, container, responsive, row, scrollable, space, text};
use iced::{Alignment, Color, ContentFit, Element, Font, Length, Task, Theme};
use kortty_terminal::CursorShape;

use crate::connection_window::color_picker::ThemeColor;
use crate::profile::{MAX_TERMINAL_FONT, MIN_TERMINAL_FONT};
use crate::terminal_theme::{
    AgentPanelColors, Appearance, CursorStyle, FontFamily, Id, Rgb, Scheme, Themes,
};
use crate::terminal_view::background_image::{AssetId, Images, Prepared};
use crate::workspace::dialog_design::{self, keyboard_table};

pub(super) mod background;
pub(super) mod exchange;
pub(super) mod form_window;

#[derive(Clone, Debug)]
pub enum Edit {
    Select(Option<Id>),
    ApplyFont(bool),
    New,
    Modify,
    Duplicate,
    Delete,
    ConfirmDelete,
    Cancel,
    Name(String),
    Family(FontFamily),
    FontSize(String),
    Cursor(CursorStyle),
    Apply,
    Background(background::Action),
    Java(exchange::Action),
}

#[derive(Default)]
pub(super) struct Editor {
    form: Option<Form>,
    deletion: Option<Id>,
    problem: Option<&'static str>,
    exchange: exchange::Editor,
    background_revision: u64,
    staged_backgrounds: BTreeMap<AssetId, Arc<Prepared>>,
}

struct Form {
    id: Option<Id>,
    name: String,
    scheme: Scheme,
    font_size: String,
    agent_colors: AgentPanelColors,
    background: background::Draft,
}

impl Form {
    fn new(id: Option<Id>, name: String, scheme: Scheme) -> Self {
        Self {
            id,
            name,
            scheme,
            font_size: scheme.font_size.to_string(),
            agent_colors: Default::default(),
            background: background::Draft::default(),
        }
    }

    fn from_theme(
        id: Option<Id>,
        name: String,
        theme: crate::terminal_theme::Theme<'_>,
        themes: &Themes,
    ) -> Self {
        let mut form = Self::new(id, name, theme.scheme);
        form.agent_colors = themes.agent_panel_colors(theme.id).unwrap_or_default();
        form.background = background::Draft::new(
            themes.background_asset(theme.id),
            id.and_then(|id| themes.java_background_path(id)),
        );
        form
    }

    fn parsed_size(&self) -> Option<u8> {
        self.font_size
            .trim()
            .parse::<u8>()
            .ok()
            .filter(|size| (MIN_TERMINAL_FONT..=MAX_TERMINAL_FONT).contains(size))
    }

    fn color(&self, channel: ThemeColor) -> (Option<Rgb>, Rgb) {
        let terminal_color = match channel {
            ThemeColor::Text => self.scheme.foreground,
            ThemeColor::Background => self.scheme.background,
            ThemeColor::Cursor => self.scheme.cursor,
            _ => {
                let index = channel.agent_index().expect("Agent color");
                let resolved = crate::terminal_theme::panel_colors::resolved_panel_colors(
                    self.scheme,
                    self.agent_colors,
                );
                return (self.agent_colors[index], resolved[index]);
            }
        };
        (Some(terminal_color), terminal_color)
    }

    fn select_color(&mut self, channel: ThemeColor, color: Option<Rgb>) {
        match (channel, color) {
            (ThemeColor::Text, Some(color)) => self.scheme.foreground = color,
            (ThemeColor::Background, Some(color)) => self.scheme.background = color,
            (ThemeColor::Cursor, Some(color)) => self.scheme.cursor = color,
            _ => {
                if let Some(index) = channel.agent_index() {
                    self.agent_colors[index] = color;
                }
            }
        }
    }
}

impl Editor {
    pub(super) fn form_color(&self, channel: ThemeColor) -> Option<Rgb> {
        Some(self.form.as_ref()?.color(channel).1)
    }

    pub(super) fn select_form_color(&mut self, channel: ThemeColor, color: Option<Rgb>) {
        if let Some(form) = &mut self.form {
            form.select_color(channel, color);
        }
    }

    pub(super) fn form_open(&self) -> bool {
        self.form.is_some()
    }

    pub(super) fn editing(&self) -> bool {
        self.form.is_some() || self.deletion.is_some() || self.exchange.open()
    }

    pub(super) fn cancel_message(&self) -> Option<Edit> {
        if self.exchange.open() {
            Some(Edit::Java(exchange::Action::Cancel))
        } else {
            self.editing().then_some(Edit::Cancel)
        }
    }

    pub(super) fn exchanging(&self) -> Option<&'static str> {
        self.exchange.working()
    }

    pub(super) fn leave(&mut self) {
        self.exchange.close();
        if let Some(form) = &mut self.form {
            form.background.cancel_read();
        }
    }

    pub(super) fn publish_backgrounds(&self, themes: &Themes, root: &Path) -> std::io::Result<()> {
        for (&id, asset) in &self.staged_backgrounds {
            if themes.background_assets().any(|reference| reference == id) {
                asset.publish(root)?;
            }
        }
        Ok(())
    }

    pub(super) fn has_staged_backgrounds(&self) -> bool {
        !self.staged_backgrounds.is_empty()
    }

    fn background_handle<'a>(
        &'a self,
        images: &'a Images,
        asset: Option<AssetId>,
    ) -> Option<&'a image::Handle> {
        let id = asset?;
        self.staged_backgrounds
            .get(&id)
            .map(|image| image.handle())
            .or_else(|| images.get(id).map(|image| image.handle()))
    }

    pub(super) fn update(&mut self, themes: &mut Themes, message: Edit) -> Task<Edit> {
        if let Edit::Java(action) = message {
            return if self.form.is_none() && self.deletion.is_none() {
                self.exchange.update(themes, action).map(Edit::Java)
            } else {
                Task::none()
            };
        }
        if self.exchange.open() {
            return Task::none();
        }
        self.problem = None;
        if let Some(form) = &mut self.form {
            match message {
                Edit::Name(mut name) => {
                    name.truncate(name.floor_char_boundary(72));
                    form.name = name;
                }
                Edit::Family(family) => form.scheme.family = family,
                Edit::FontSize(mut size) => {
                    size.truncate(size.floor_char_boundary(8));
                    form.font_size = size;
                    if let Some(size) = form.parsed_size() {
                        form.scheme.font_size = size;
                    }
                }
                Edit::Cursor(style) => form.scheme.cursor_style = style,
                Edit::Background(action) => {
                    return form
                        .background
                        .update(action, &mut self.background_revision)
                        .map(Edit::Background);
                }
                Edit::Cancel => self.form = None,
                Edit::Apply if !form.background.working() => {
                    let result = form
                        .parsed_size()
                        .ok_or("Enter a font size between 8 and 72.")
                        .and_then(|_| themes.store(form.id, &form.name, form.scheme));
                    match result {
                        Ok(id) => {
                            themes.set_background_asset(id, form.background.asset);
                            themes.set_agent_panel_colors(id, form.agent_colors);
                            if let Some(prepared) = form.background.prepared.take() {
                                self.staged_backgrounds.insert(prepared.id(), prepared);
                            }
                            self.staged_backgrounds.retain(|id, _| {
                                themes.background_assets().any(|current| current == *id)
                            });
                            self.form = None;
                        }
                        Err(problem) => self.problem = Some(problem),
                    }
                }
                _ => {}
            }
            return Task::none();
        }
        if let Some(id) = self.deletion {
            match message {
                Edit::ConfirmDelete => {
                    themes.remove(id);
                    self.staged_backgrounds
                        .retain(|id, _| themes.background_assets().any(|current| current == *id));
                    self.deletion = None;
                }
                Edit::Cancel => self.deletion = None,
                _ => {}
            }
            return Task::none();
        }
        let selected = themes.selected().and_then(|id| themes.find(id));
        match message {
            Edit::Select(id) => themes.select(id),
            Edit::ApplyFont(value) => themes.apply_font = value,
            Edit::New if themes.can_add() => {
                self.form = Some(Form::new(None, String::new(), Scheme::default()))
            }
            Edit::Modify => {
                if let Some(theme) = selected {
                    self.form = Some(Form::from_theme(
                        Some(theme.id),
                        theme.name.into(),
                        theme,
                        themes,
                    ));
                }
            }
            Edit::Duplicate if themes.can_add() => {
                if let Some(theme) = selected {
                    let prefix = &theme.name[..theme.name.floor_char_boundary(67)];
                    self.form = Some(Form::from_theme(
                        None,
                        format!("{prefix} Copy"),
                        theme,
                        themes,
                    ));
                }
            }
            Edit::Delete => {
                self.deletion = selected
                    .filter(|theme| !theme.id.built_in())
                    .map(|theme| theme.id)
            }
            _ => {}
        }
        Task::none()
    }

    pub(super) fn view<'a>(
        &'a self,
        preferences: &'a super::WindowSettings,
        images: &'a Images,
        target: Option<&iced::widget::Id>,
        viewport_height: f32,
    ) -> Element<'a, Edit> {
        let themes = &preferences.themes;
        if let Some(page) = self.exchange.view(themes, target) {
            return page.map(Edit::Java);
        }
        if let Some(theme) = self.deletion.and_then(|id| themes.find(id)) {
            return column![
                text("Delete Theme").size(19),
                text(format!("Delete theme ‘{}’?", theme.name)),
                row![
                    button("Cancel").on_press(Edit::Cancel),
                    button("Delete")
                        .style(button::danger)
                        .on_press(Edit::ConfirmDelete)
                ]
                .spacing(8),
            ]
            .spacing(10)
            .into();
        }
        let selected = themes.selected().and_then(|id| themes.find(id));
        let primer_light = preferences.appearance.design()
            == crate::workspace::appearance::Design::AtlantaFxPrimerLight;
        let mut choices = column![choice(
            "Custom (no profile)",
            None,
            themes.selected(),
            primer_light
        )];
        for theme in themes.iter() {
            let label = if theme.id.built_in() {
                format!("{} (built-in)", theme.name)
            } else {
                theme.name.into()
            };
            choices = choices.push(choice(
                label,
                Some(theme.id),
                themes.selected(),
                primer_light,
            ));
        }
        let list = column![
            container(scrollable(choices).height(Length::Fill))
                .height(Length::Fill)
                .style(move |theme: &Theme| {
                    let mut style = dialog_design::page(theme);
                    if primer_light {
                        style.border =
                            iced::border::width(1).color(Color::from_rgb8(208, 215, 222));
                    }
                    style
                }),
            keyboard_table::action_with_id(
                inventory_action("Add")
                    .width(Length::Fill)
                    .on_press_maybe(themes.can_add().then_some(Edit::New))
                    .into(),
                themes.can_add().then_some(Edit::New),
                true,
                Some(action_id(&Edit::New, target, themes.can_add())),
            ),
            keyboard_table::action_with_id(
                inventory_action("Edit")
                    .width(Length::Fill)
                    .on_press_maybe(selected.is_some().then_some(Edit::Modify))
                    .into(),
                selected.is_some().then_some(Edit::Modify),
                true,
                Some(action_id(&Edit::Modify, target, themes.can_add())),
            ),
            keyboard_table::action_with_id(
                inventory_action("Duplicate")
                    .width(Length::Fill)
                    .on_press_maybe(
                        (selected.is_some() && themes.can_add()).then_some(Edit::Duplicate)
                    )
                    .into(),
                (selected.is_some() && themes.can_add()).then_some(Edit::Duplicate),
                true,
                Some(action_id(&Edit::Duplicate, target, themes.can_add())),
            ),
            inventory_action("Delete")
                .width(Length::Fill)
                .on_press_maybe(
                    selected
                        .is_some_and(|theme| !theme.id.built_in())
                        .then_some(Edit::Delete)
                ),
        ]
        .width(240)
        .height(Length::Fill)
        .spacing(6);
        let scheme = selected.map(|theme| theme.scheme);
        let name = selected.map_or("kortty", |theme| theme.name);
        let size = scheme
            .filter(|_| themes.apply_font)
            .map_or(preferences.terminal_font, |scheme| scheme.font_size);
        let font = preferences.terminal_font_face(scheme);
        let mut preview_pane = column![
            heading("Theme Preview", 13.0),
            preview(
                name,
                preferences.terminal_appearance(),
                font,
                size,
                Length::Fill
            )
        ]
        .spacing(8)
        .width(Length::Fill)
        .height(Length::Fill);
        if let Some(theme) = selected {
            let colors = themes.agent_panel_colors(theme.id).unwrap_or_default();
            preview_pane = preview_pane.push(agent_preview(theme.scheme, colors));
        }
        let asset = selected.and_then(|theme| themes.background_asset(theme.id));
        if let Some(handle) = self.background_handle(images, asset) {
            preview_pane = preview_pane.push(
                image(handle.clone())
                    .width(180)
                    .height(100)
                    .content_fit(ContentFit::Contain),
            );
        } else if asset.is_some() {
            preview_pane = preview_pane.push(text("Background image unavailable.").size(12));
        }
        let mut page = column![
            heading("Terminal Themes", 14.0),
            text("Create and manage color themes. Select a theme in the connection settings or Quick Connect dialog.")
                .size(11)
                .style(text::secondary),
            checkbox(themes.apply_font)
                .label("When enabled, applying a theme also changes font family and size.")
                .size(18)
                .text_size(13)
                .style(dialog_design::form_checkbox)
                .on_toggle(Edit::ApplyFont),
            row![list, preview_pane].spacing(16).height(Length::Fill),
            row![
                dialog_design::secondary_action("Import Java Themes…")
                    .on_press(Edit::Java(exchange::Action::Open(exchange::Mode::Import))),
                dialog_design::secondary_action("Export Java Themes…").on_press_maybe(
                    themes
                        .iter()
                        .any(|theme| !theme.id.built_in())
                        .then_some(Edit::Java(exchange::Action::Open(exchange::Mode::Export)))
                ),
            ]
            .spacing(8)
            .wrap(),
        ]
        .spacing(12)
        .height((viewport_height - 40.0).max(500.0));
        if let Some(notice) = self.exchange.notice() {
            page = page.push(text(notice).size(13));
        }
        page.into()
    }
}

fn action_id(edit: &Edit, target: Option<&iced::widget::Id>, can_add: bool) -> iced::widget::Id {
    match (edit, can_add, target) {
        (Edit::New, true, Some(target)) | (Edit::Modify, false, Some(target)) => target.clone(),
        (Edit::New, _, _) => "settings-theme-add".into(),
        (Edit::Modify, _, _) => "settings-theme-edit".into(),
        _ => "settings-theme-duplicate".into(),
    }
}

fn heading(label: &'static str, size: f32) -> text::Text<'static> {
    text(label)
        .size(size)
        .font(dialog_design::ui_font(Weight::Bold))
}

fn agent_preview(scheme: Scheme, colors: AgentPanelColors) -> Element<'static, Edit> {
    let [background, border, foreground, _, accent, error] =
        crate::workspace::terminal_agent::palette::resolved_panel_colors(scheme, colors);
    let sample = |label, foreground: Rgb, background: Rgb, outline: Option<Rgb>| {
        container(text(label).size(12).color(foreground.color()))
            .padding([2, 8])
            .style(move |_| {
                let mut border = iced::border::rounded(4);
                if let Some(outline) = outline {
                    border = border.width(1).color(outline.color());
                }
                container::Style::default()
                    .background(background.color())
                    .border(border)
            })
    };
    row![
        sample("AI BG", foreground, background, Some(border)),
        sample("AI RUN", background, accent, None),
        sample("AI ERR", foreground, error, None),
    ]
    .spacing(6)
    .wrap()
    .into()
}

fn choice<'a>(
    label: impl iced::widget::text::IntoFragment<'a>,
    id: Option<Id>,
    selected: Option<Id>,
    primer_light: bool,
) -> Element<'a, Edit> {
    let style = move |theme: &Theme, status| {
        let mut style = button::text(theme, status);
        if id == selected {
            style.background = if primer_light {
                Some(Color::from_rgb8(234, 238, 242).into())
            } else {
                dialog_design::header(theme).background
            };
        }
        style.border.radius = 0.0.into();
        style
    };
    button(
        text(label)
            .size(13)
            .font(dialog_design::ui_font(Weight::Normal)),
    )
    .width(Length::Fill)
    .padding(if primer_light { [11, 8] } else { [4, 8] })
    .style(style)
    .on_press(Edit::Select(id))
    .into()
}

fn inventory_action(label: &'static str) -> button::Button<'static, Edit> {
    button(
        text(label)
            .size(13)
            .font(dialog_design::ui_font(Weight::Normal))
            .width(Length::Fill)
            .center(),
    )
    .padding([6, 8])
    .style(dialog_design::form_button)
}

fn swatch(color: Color, width: f32, height: f32) -> Element<'static, Edit> {
    container(space::horizontal())
        .width(width)
        .height(height)
        .style(move |_| container::Style::default().background(color))
        .into()
}

fn preview(
    name: &str,
    appearance: Appearance,
    font: Font,
    size: u8,
    height: Length,
) -> Element<'static, Edit> {
    let host = preview_host(name);
    let terminal = responsive(move |bounds| {
        scrollable(sample_session(&host, appearance, font, size, bounds.width))
            .direction(scrollable::Direction::Both {
                horizontal: scrollable::Scrollbar::default(),
                vertical: scrollable::Scrollbar::default(),
            })
            .height(Length::Fill)
            .width(Length::Fill)
            .into()
    })
    .height(height);
    column![
        terminal,
        text("Sample session with the selected colors, font and cursor. The 16 ANSI colors come from the Colors tab.")
            .size(11)
            .style(text::secondary),
    ].spacing(6).width(Length::Fill).into()
}

fn sample_session(
    host: &str,
    appearance: Appearance,
    font: Font,
    size: u8,
    width: f32,
) -> Element<'static, Edit> {
    let bright = Font {
        weight: Weight::Bold,
        ..font
    };
    let size = f32::from(size);
    let fg = appearance.foreground.color();
    let bg = appearance.background.color();
    let ansi_color = |index| Rgb::from_bytes(appearance.palette.rgb(index)).color();
    let run = |value: String, color, bold| {
        text(value)
            .size(size)
            .color(color)
            .font(if bold { bright } else { font })
    };
    let prompt = |command: &str| {
        row![
            run(format!("user@{host}"), ansi_color(10), true),
            run(":".into(), fg, false),
            run("~/projects".into(), ansi_color(12), true),
            run(format!("$ {command}"), fg, false),
        ]
        .align_y(Alignment::Center)
    };
    let file = |attributes: &str, name: &str, color| {
        row![
            run(attributes.into(), fg, false),
            run(name.into(), color, true)
        ]
    };
    let colors =
        |start| row((start..start + 8).map(|index| swatch(ansi_color(index), size * 1.22, size)));
    let (cursor_width, cursor_height) = match appearance.cursor_shape {
        CursorShape::Block => (size * 0.61, size),
        CursorShape::Underline => (size * 0.61, 2.0),
        CursorShape::Bar => (2.0, size),
    };
    let cursor = container(swatch(
        appearance.cursor.color(),
        cursor_width,
        cursor_height,
    ))
    .height(size)
    .align_y(Alignment::End);
    let sample = column![
        prompt("ls --color -l"),
        file(
            "drwxr-xr-x  5 user staff   160 Oct 17 09:12 ",
            "docs/",
            ansi_color(12)
        ),
        file(
            "drwxr-xr-x 12 user staff   384 Oct 17 09:12 ",
            "src/",
            ansi_color(12)
        ),
        file(
            "-rwxr-xr-x  1 user staff  2048 Oct 16 18:40 ",
            "build.sh",
            ansi_color(10)
        ),
        row![
            run(
                "lrwxr-xr-x  1 user staff    11 Oct 15 11:03 ".into(),
                fg,
                false
            ),
            run("current".into(), ansi_color(14), true),
            run(" -> ".into(), fg, false),
            run("release-2/".into(), ansi_color(12), true)
        ],
        file(
            "-rw-r--r--  1 user staff 51200 Oct 14 07:55 ",
            "backup.tar.gz",
            ansi_color(1)
        ),
        run(
            "-rw-r--r--  1 user staff  1337 Oct 13 22:10 README.md".into(),
            fg,
            false
        ),
        prompt("git status --short"),
        row![
            run(" M ".into(), ansi_color(1), false),
            run("src/main.c".into(), fg, false)
        ],
        row![
            run("A  ".into(), ansi_color(2), false),
            run("src/net/tunnel.c".into(), fg, false)
        ],
        row![
            run("?? ".into(), ansi_color(1), false),
            run("notes.txt".into(), fg, false)
        ],
        prompt("make test"),
        row![
            run("warning:".into(), ansi_color(3), true),
            run(" tunnel.c:42: unused variable 'retries'".into(), fg, false)
        ],
        row![
            run("error:".into(), ansi_color(9), true),
            run(
                " main.c:108: expected ';' before 'return'".into(),
                fg,
                false
            )
        ],
        row![
            run("PASS".into(), ansi_color(2), true),
            run(" 24  ".into(), fg, false),
            run("FAIL".into(), ansi_color(1), true),
            run(" 1  ".into(), fg, false),
            run("SKIP".into(), ansi_color(5), true),
            run(" 3".into(), fg, false)
        ],
        row![colors(0), colors(8)].spacing(8),
        prompt("").push(cursor),
        space::horizontal().width((width - 28.0).max(0.0)),
    ]
    .spacing(2)
    .padding([12, 14]);
    container(sample)
        .style(move |_| {
            container::Style::default().background(bg).border(
                iced::border::rounded(6)
                    .width(1)
                    .color(Color { a: 0.25, ..fg }),
            )
        })
        .clip(true)
        .into()
}

fn preview_host(name: &str) -> String {
    let mut host = String::new();
    for segment in name
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|segment| !segment.is_empty())
    {
        if !host.is_empty() {
            host.push('-');
        }
        host.push_str(&segment.to_ascii_lowercase());
    }
    if host.is_empty() {
        "theme".into()
    } else {
        host
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::futures::{StreamExt, executor::block_on};
    use iced_runtime::{Action, task};

    #[test]
    fn theme_form_stages_image_and_panel_color_until_settings_save() {
        let profile = crate::snippets::tests::Profile::new();
        let root = profile.0.canonicalize().unwrap();
        let source = root.join("wallpaper.png");
        ::image::RgbaImage::from_pixel(3, 2, ::image::Rgba([80, 96, 112, 255]))
            .save(&source)
            .unwrap();
        let mut editor = Editor::default();
        let mut themes = Themes::default();
        let load = |editor: &mut Editor, themes: &mut Themes| {
            let _ = editor.update(
                themes,
                Edit::Background(background::Action::Path(source.to_str().unwrap().into())),
            );
            let task = editor.update(themes, Edit::Background(background::Action::Preview));
            let mut results = task::into_stream(task).unwrap();
            let Some(Action::Output(result)) = block_on(results.next()) else {
                panic!("expected the prepared image");
            };
            result
        };
        let _ = editor.update(&mut themes, Edit::New);
        let obsolete = load(&mut editor, &mut themes);
        let _ = editor.update(&mut themes, Edit::Cancel);
        let _ = editor.update(&mut themes, Edit::New);
        let _ = editor.update(&mut themes, obsolete);
        assert!(editor.form.as_ref().unwrap().background.asset.is_none());
        let loaded = load(&mut editor, &mut themes);
        let _ = editor.update(&mut themes, loaded);
        let _ = editor.update(&mut themes, Edit::Name("Preview".into()));
        editor
            .form
            .as_mut()
            .unwrap()
            .select_color(ThemeColor::AgentAccent, Some(Rgb::from_hex(0xAA88CC)));
        let _ = editor.update(&mut themes, Edit::Apply);
        let id = themes.selected().unwrap();
        let asset = themes.background_asset(id).unwrap();
        assert_eq!(
            themes.agent_panel_colors(id).unwrap()[4],
            Some(Rgb::from_hex(0xAA88CC))
        );
        assert!(!root.join(asset.relative_path()).exists());
        editor.publish_backgrounds(&themes, &root).unwrap();
        assert!(root.join(asset.relative_path()).is_file());
    }
}
