use std::fmt;

use iced::widget::{
    Id, button, checkbox, column, container, keyed_column, pick_list, row, text, text_input,
};
use iced::{Element, Length, Task};
use iced_runtime::accessibility::{NodeId, Role, control};
use kortty_terminal::TextEncoding;

use super::{HighlightChoices, journal_settings, view::ViewChoices};
use crate::ai_manager::{JavaProfileSource, ProfileRef};
use crate::connection_store::{ANSI_NAMES, TerminalOverrides, TerminalStyle, ThemeOverride};
use crate::terminal_agent::design::{Choice as AgentDesignChoice, valid_id as valid_design_id};
use crate::terminal_theme::{BoldTextMode, CursorStyle, Rgb, Scheme, Themes};
use crate::workspace::dialog_design::{self, accessibility, keyboard_table};

mod skills;
pub(super) mod ssh_style;

const MAX_ASSIGNED_SKILLS: usize = 32;

#[derive(Clone, Copy)]
enum AiControl {
    Search,
    AgentDisabled,
    Memory,
    Adopt,
    Dismiss,
}

impl AiControl {
    fn label(self) -> &'static str {
        match self {
            Self::Search => "Find skills",
            Self::AgentDisabled => "Disable terminal AI agent execution for this connection",
            Self::Memory => "Edit connection memory…",
            Self::Adopt => "Use imported profile",
            Self::Dismiss => "Dismiss imported AI profile",
        }
    }

    fn node(self) -> u64 {
        291 + self as u64
    }
}

#[derive(Clone, Debug)]
pub enum Edit {
    Show(bool),
    Reset,
    ResetTerminal,
    Theme(Option<ThemeOverride>),
    SshTheme(Option<ThemeOverride>, Option<Scheme>),
    FontFamily(String),
    FontSize(String),
    Color(usize, String),
    CursorStyle(Option<CursorStyle>),
    Bold(Option<BoldTextMode>),
    Colors(Option<bool>),
    Encoding(Option<TextEncoding>),
    Columns(String),
    Rows(String),
    ScrollbackLines(String),
    ScrollbackMemory(String),
    ScrollbackCompression(Option<bool>),
    ConfirmClose(Option<bool>),
    PasteLineDelay(String),
    OwnPasteLineDelay(String),
    UseOwnPasteLineDelay(bool, u16),
    StrictTerminalMode(Option<bool>),
    AiProfile(Option<ProfileRef>),
    AdoptJavaAiProfile(ProfileRef, JavaProfileSource),
    DismissJavaAiProfile,
    AiAgentDisabled(bool),
    AiAgentDesign(Option<String>),
    OpenMemory,
    AiSkillSearch(String),
    AiSkillNavigate(u64),
    AiSkill(u64, bool),
    HighlightSet(String),
    Journal(journal_settings::Edit),
}

impl Edit {
    pub(super) fn edits_style(&self) -> bool {
        matches!(
            self,
            Self::Theme(_)
                | Self::SshTheme(..)
                | Self::FontFamily(_)
                | Self::FontSize(_)
                | Self::Color(..)
                | Self::CursorStyle(_)
                | Self::Bold(_)
                | Self::Colors(_)
                | Self::ScrollbackLines(_)
                | Self::ScrollbackMemory(_)
                | Self::ScrollbackCompression(_)
                | Self::ConfirmClose(_)
        )
    }
}

pub(super) struct Draft {
    show: bool,
    options: TerminalOverrides,
    font: String,
    size: String,
    columns: String,
    rows: String,
    scrollback_lines: String,
    scrollback_memory: String,
    paste_line_delay: String,
    own_paste_line_delay: bool,
    retained_paste_line_delay: Option<String>,
    paste_delay_override: Id,
    paste_delay_input: Id,
    strict_mode_picker: Id,
    colors: [String; 20],
    journal: journal_settings::Draft,
    ai_profile_picker: Id,
    ai_design_picker: Id,
    ai_controls: [Id; AiControl::Dismiss as usize + 1],
    ai_skill_list: Id,
    ai_skill_nodes: skills::Nodes,
    ai_skill_search: String,
    ai_skill_search_revision: u64,
    ai_skill_cursor: Option<u64>,
    style_theme_picker: Id,
    style_font_picker: Id,
    style_cursor_picker: Id,
    style_bold_picker: Id,
    style_fields: Id,
}

impl Draft {
    pub(super) fn new(options: &TerminalOverrides) -> Self {
        let mut colors = [
            options.foreground,
            options.background,
            options.cursor,
            options.selection,
        ]
        .into_iter()
        .chain(options.ansi);
        Self {
            show: !options.is_default(),
            options: options.clone(),
            journal: journal_settings::Draft::new(options.journal),
            ai_profile_picker: Id::unique(),
            ai_design_picker: Id::unique(),
            ai_controls: std::array::from_fn(|_| Id::unique()),
            ai_skill_list: Id::unique(),
            ai_skill_nodes: skills::Nodes::default(),
            ai_skill_search: String::new(),
            ai_skill_search_revision: 0,
            ai_skill_cursor: None,
            style_theme_picker: Id::unique(),
            style_font_picker: Id::unique(),
            style_cursor_picker: Id::unique(),
            style_bold_picker: Id::unique(),
            style_fields: Id::unique(),
            font: options.font_family.clone().unwrap_or_default(),
            size: options
                .font_size
                .map_or_else(String::new, |size| size.to_string()),
            columns: options
                .terminal_columns
                .map_or_else(String::new, |value| value.to_string()),
            rows: options
                .terminal_rows
                .map_or_else(String::new, |value| value.to_string()),
            scrollback_lines: options
                .scrollback_lines
                .map_or_else(String::new, |value| value.to_string()),
            scrollback_memory: options
                .scrollback_memory_mib
                .map_or_else(String::new, |value| value.to_string()),
            paste_line_delay: options
                .paste_line_delay_ms
                .map_or_else(String::new, |value| value.to_string()),
            own_paste_line_delay: options.paste_line_delay_ms.is_some(),
            retained_paste_line_delay: None,
            paste_delay_override: Id::unique(),
            paste_delay_input: Id::unique(),
            strict_mode_picker: Id::unique(),
            colors: std::array::from_fn(|_| {
                colors
                    .next()
                    .flatten()
                    .map_or_else(String::new, |rgb| rgb.to_string())
            }),
        }
    }

    /// A visibility toggle leaves the edited values intact.
    pub(super) fn update(&mut self, edit: Edit) -> bool {
        match edit {
            Edit::Show(show) => {
                self.show = show;
                return false;
            }
            Edit::Reset => {
                self.options.dismiss_java_ai_profile();
                let dismissed = self.options.java_ai_profile_dismissed;
                *self = Self::new(&TerminalOverrides::default());
                self.options.java_ai_profile_dismissed = dismissed;
                self.show = true;
            }
            Edit::ResetTerminal => {
                let options = &self.options;
                let mut reset = Self::new(&TerminalOverrides {
                    ai_profile: options.ai_profile.clone(),
                    java_ai_profile: options.java_ai_profile.clone(),
                    java_ai_profile_dismissed: options.java_ai_profile_dismissed,
                    ai_agent_disabled: options.ai_agent_disabled,
                    ai_agent_design: options.ai_agent_design.clone(),
                    ai_skills: options.ai_skills.clone(),
                    ..TerminalOverrides::default()
                });
                std::mem::swap(&mut reset.journal, &mut self.journal);
                std::mem::swap(&mut reset.ai_skill_search, &mut self.ai_skill_search);
                reset.show = true;
                *self = reset;
            }
            Edit::Theme(value) => self.options.theme = value,
            Edit::SshTheme(value, scheme) => {
                self.options.theme = value;
                if let Some(scheme) = scheme {
                    self.font = scheme.family.label().to_owned();
                    self.size = scheme.font_size.to_string();
                    self.colors[0] = scheme.foreground.to_string();
                    self.colors[1] = scheme.background.to_string();
                }
            }
            Edit::FontFamily(value) => self.font = value.chars().take(160).collect(),
            Edit::FontSize(value) => self.size = value.chars().take(3).collect(),
            Edit::Color(index, value) => {
                let Some(field) = self.colors.get_mut(index) else {
                    return false;
                };
                let color = value.chars().take(7).collect();
                if *field == color {
                    return false;
                }
                *field = color;
            }
            Edit::CursorStyle(value) => self.options.cursor_style = value,
            Edit::Bold(value) => self.options.bold = value,
            Edit::Colors(value) => self.options.sgr_enabled = value,
            Edit::Encoding(value) => self.options.encoding = value,
            Edit::Columns(value) => self.columns = value.chars().take(7).collect(),
            Edit::Rows(value) => self.rows = value.chars().take(7).collect(),
            Edit::ScrollbackLines(value) => self.scrollback_lines = value.chars().take(7).collect(),
            Edit::ScrollbackMemory(value) => {
                self.scrollback_memory = value.chars().take(3).collect()
            }
            Edit::ScrollbackCompression(value) => self.options.scrollback_compression = value,
            Edit::ConfirmClose(value) => self.options.confirm_close = value,
            Edit::PasteLineDelay(value) => {
                self.paste_line_delay = value.chars().take(8).collect();
                self.own_paste_line_delay = !self.paste_line_delay.trim().is_empty();
            }
            Edit::OwnPasteLineDelay(value) if self.own_paste_line_delay => {
                self.paste_line_delay = value.chars().take(8).collect();
            }
            Edit::OwnPasteLineDelay(_) => return false,
            Edit::UseOwnPasteLineDelay(own, default) => {
                if own == self.own_paste_line_delay {
                    return false;
                }
                if own {
                    self.paste_line_delay =
                        self.retained_paste_line_delay.take().unwrap_or_else(|| {
                            default
                                .min(crate::connection_store::MAX_PASTE_LINE_DELAY_MS)
                                .to_string()
                        });
                } else {
                    self.retained_paste_line_delay =
                        Some(std::mem::take(&mut self.paste_line_delay));
                }
                self.own_paste_line_delay = own;
            }
            Edit::StrictTerminalMode(value) => self.options.strict_terminal_mode = value,
            Edit::AiProfile(value) => {
                self.options.ai_profile = value;
                self.options.dismiss_java_ai_profile();
            }
            Edit::AdoptJavaAiProfile(reference, source) => {
                if self
                    .options
                    .java_ai_profile
                    .as_ref()
                    .and_then(|hint| hint.source())
                    != Some(&source)
                {
                    return false;
                }
                self.options.ai_profile = Some(reference);
                self.options.dismiss_java_ai_profile();
            }
            Edit::DismissJavaAiProfile => {
                if self.options.java_ai_profile.is_none() {
                    return false;
                }
                self.options.dismiss_java_ai_profile();
            }
            Edit::AiAgentDisabled(value) => self.options.ai_agent_disabled = value,
            Edit::AiAgentDesign(value) => {
                if !value.as_deref().is_none_or(valid_design_id) {
                    return false;
                }
                self.options.ai_agent_design = value;
            }
            Edit::OpenMemory => return false,
            Edit::AiSkillSearch(value) => {
                self.ai_skill_search = value.chars().take(160).collect();
                self.ai_skill_search_revision = self.ai_skill_search_revision.wrapping_add(1);
                self.ai_skill_cursor = None;
                return false;
            }
            Edit::AiSkillNavigate(id) => {
                self.ai_skill_cursor = Some(id);
                return false;
            }
            Edit::AiSkill(id, enabled) => {
                self.ai_skill_cursor = Some(id);
                self.options.ai_skills.retain(|value| *value != id);
                if enabled && self.options.ai_skills.len() < MAX_ASSIGNED_SKILLS {
                    self.options.ai_skills.push(id);
                }
            }
            Edit::HighlightSet(value) => {
                self.options.highlight_set =
                    (!value.trim().is_empty()).then(|| value.trim().to_owned())
            }
            Edit::Journal(edit) => self.journal.update(edit),
        }
        true
    }

    pub(super) fn value(&self) -> Result<TerminalOverrides, String> {
        self.value_with_style(true)
    }

    pub(super) fn seed_style(&mut self, style: &TerminalStyle) {
        style.write_terminal(&mut self.options);
        self.font = style.appearance.font_family.clone().unwrap_or_default();
        self.size = style
            .appearance
            .font_size
            .map_or_else(String::new, |size| size.to_string());
        self.scrollback_lines = style
            .scrollback_lines
            .map_or_else(String::new, |lines| lines.to_string());
        self.scrollback_memory = style
            .scrollback_memory_mib
            .map_or_else(String::new, |memory| memory.to_string());
        let colors = [
            style.appearance.foreground,
            style.appearance.background,
            style.cursor,
            style.selection,
        ]
        .into_iter()
        .chain(style.ansi);
        for (input, color) in self.colors.iter_mut().zip(colors) {
            *input = color.map_or_else(String::new, |rgb| rgb.to_string());
        }
    }

    pub(super) fn value_with_style(&self, own_style: bool) -> Result<TerminalOverrides, String> {
        let mut options = self.options.clone();
        if self.own_paste_line_delay && self.paste_line_delay.trim().is_empty() {
            return Err("Enter the connection's paste pause or turn off its override.".into());
        }
        options.paste_line_delay_ms = parse_paste_line_delay(&self.paste_line_delay)?;
        options.journal = self.journal.value()?;
        let columns = self.columns.trim();
        options.terminal_columns = (!columns.is_empty())
            .then(|| {
                columns
                    .parse()
                    .map_err(|_| "Enter 40 to 500 initial columns.")
            })
            .transpose()?;
        let rows = self.rows.trim();
        options.terminal_rows = (!rows.is_empty())
            .then(|| rows.parse().map_err(|_| "Enter 10 to 200 initial rows."))
            .transpose()?;
        if own_style {
            self.write_appearance_values(&mut options)?;
        } else {
            TerminalStyle::default().write_terminal(&mut options);
        }
        options.validate().map_err(|error| error.to_string())?;
        Ok(options)
    }

    fn write_appearance_values(&self, options: &mut TerminalOverrides) -> Result<(), String> {
        let font = self.font.trim();
        options.font_family = (!font.is_empty()).then(|| font.to_owned());
        let size = self.size.trim();
        options.font_size = (!size.is_empty())
            .then(|| {
                size.parse()
                    .map_err(|_| "Enter a terminal font size from 8 to 72.")
            })
            .transpose()?;
        let lines = self.scrollback_lines.trim();
        options.scrollback_lines = (!lines.is_empty())
            .then(|| {
                lines
                    .parse()
                    .map_err(|_| "Enter 100 to 100000 scrollback lines.")
            })
            .transpose()?;
        let memory = self.scrollback_memory.trim();
        options.scrollback_memory_mib = (!memory.is_empty())
            .then(|| {
                memory
                    .parse()
                    .map_err(|_| "Enter a scrollback memory limit from 1 to 50 MiB.")
            })
            .transpose()?;
        let mut colors = [None; 20];
        for (input, output) in self.colors.iter().zip(&mut colors) {
            if !input.trim().is_empty() {
                *output = Some(Rgb::parse(input).ok_or("Use #RRGGBB for terminal colors.")?);
            }
        }
        let [foreground, background, cursor, selection, ansi @ ..] = colors;
        options.foreground = foreground;
        options.background = background;
        options.cursor = cursor;
        options.selection = selection;
        options.ansi = ansi;
        Ok(())
    }

    pub(super) fn strict_mode_view(&self) -> Element<'_, Edit> {
        isolation_row(
            "Strict terminal mode",
            strict_terminal_mode(
                self.options.strict_terminal_mode,
                Edit::StrictTerminalMode,
                Some(self.strict_mode_picker.clone()),
            ),
        )
    }

    pub(super) fn ssh_highlight_picker(
        &self,
        catalog: &HighlightChoices<'_>,
        id: Id,
    ) -> Element<'static, Edit> {
        highlight_picker_with_keyboard(
            catalog,
            self.options.highlight_set.as_deref(),
            Edit::HighlightSet,
            Some(id),
        )
    }

    pub(super) fn ssh_paste_delay_view(&self, default: u16) -> Element<'_, Edit> {
        const DELAY_STEP: i64 = 10;
        let own = self.own_paste_line_delay;
        let displayed = if own {
            self.paste_line_delay.clone()
        } else {
            default.to_string()
        };
        let toggle = Edit::UseOwnPasteLineDelay(!own, default);
        let edit = own.then_some(Edit::OwnPasteLineDelay as fn(String) -> Edit);
        let toggle_label = format!("Own pause instead of the default ({default} ms)");
        let bounds = 0..=i64::from(crate::connection_store::MAX_PASTE_LINE_DELAY_MS);
        let delay_id = self.paste_delay_input.clone();
        let input = dialog_design::number_input(
            text_input("0", &displayed)
                .id(delay_id.clone())
                .on_input_maybe(edit),
            &displayed,
            bounds.clone(),
            DELAY_STEP,
            edit,
            100.0,
        );
        row![
            text("Pause after each pasted line").size(13).width(160),
            row![
                accessibility::keyboard_press(
                    checkbox(own)
                        .label(toggle_label.clone())
                        .text_size(13)
                        .on_toggle(move |own| Edit::UseOwnPasteLineDelay(own, default))
                        .into(),
                    321,
                    accessibility::checked(Role::CheckBox, &toggle_label, own),
                    self.paste_delay_override.clone(),
                    Some(toggle),
                    false,
                ),
                row![
                    accessibility::spin(
                        input,
                        322,
                        "Pause after each pasted line (ms)",
                        delay_id,
                        &displayed,
                        accessibility::SpinRange {
                            bounds,
                            step: DELAY_STEP,
                            allow_empty: false,
                        },
                        edit,
                    ),
                    text("ms (0 = off)").size(13),
                ]
                .spacing(8)
                .align_y(iced::Alignment::Center),
            ]
            .spacing(10)
            .align_y(iced::Alignment::Center)
            .width(Length::Fill)
            .wrap(),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center)
        .into()
    }

    pub(super) fn journal_view(&self, view: &ViewChoices<'_>) -> Element<'_, Edit> {
        self.journal.view(view.journal_policy).map(Edit::Journal)
    }

    pub(super) fn encoding_picker(&self, keyboard: Option<Id>) -> Element<'static, Edit> {
        let choices: Vec<_> = [Choice(None)]
            .into_iter()
            .chain(TextEncoding::ALL.map(|value| Choice(Some(value))))
            .collect();
        let picker = pick_list(choices, Some(Choice(self.options.encoding)), |choice| {
            Edit::Encoding(choice.0)
        })
        .width(Length::Fill);
        if let Some(id) = keyboard {
            super::form::PickerControl::Encoding
                .bind(picker.keyboard_navigation(id))
                .into()
        } else {
            picker.into()
        }
    }

    pub(super) fn ai_view(
        &self,
        view: &ViewChoices<'_>,
        ssh_profile: Option<u64>,
    ) -> Element<'_, Edit> {
        use super::form::PickerControl;

        let ssh = ssh_profile.is_some();
        let (mut ai_choices, mut selected) =
            ai_profile_choices(view.ai_profiles, self.options.ai_profile.as_ref());
        if ssh {
            ai_choices[0].1 = "Use default profile".into();
            ai_choices[1..].sort_by_cached_key(|item| item.1.to_lowercase());
            if selected.0.is_none() {
                selected = ai_choices[0].clone();
            } else if !ai_choices.contains(&selected) {
                ai_choices.push(selected.clone());
            }
        }
        let java_ai_profile = self.options.java_ai_profile.as_ref().map(|hint| {
            let target = hint.source().and_then(|source| {
                view.java_ai_profiles
                    .iter()
                    .find(|(candidate, _, _)| candidate == source)
            });
            let (label, adopt) = match target {
                Some((source, reference, name)) => (
                    format!("Imported Java AI profile · {name}"),
                    Some(Edit::AdoptJavaAiProfile(reference.clone(), source.clone())),
                ),
                None if hint.source().is_some() => (
                    format!(
                        "Imported Java AI profile · {} · Review the profile in AI Manager",
                        hint.id()
                    ),
                    None,
                ),
                None => (
                    format!(
                        "Imported Java AI profile · {} · Profile unavailable from this backup",
                        hint.id()
                    ),
                    None,
                ),
            };
            let use_profile = button("Use imported profile").on_press_maybe(adopt.clone());
            let dismiss = button("Dismiss").on_press(Edit::DismissJavaAiProfile);
            let (label, use_profile, dismiss) = if ssh {
                let node = accessibility::named(Role::Label, &label);
                (
                    control(
                        text(label).width(Length::Fill).into(),
                        NodeId(296),
                        node,
                        None,
                        |_| None,
                    ),
                    self.ai_button(AiControl::Adopt, use_profile.into(), adopt),
                    self.ai_button(
                        AiControl::Dismiss,
                        dismiss.into(),
                        Some(Edit::DismissJavaAiProfile),
                    ),
                )
            } else {
                (
                    text(label).width(Length::Fill).into(),
                    use_profile.into(),
                    dismiss.into(),
                )
            };
            row![label, use_profile, dismiss].spacing(8)
        });
        let mut designs = view.ai_agent_designs.to_vec();
        let design_id = self.options.ai_agent_design.as_deref().unwrap_or_default();
        let selected_design = designs
            .iter()
            .find(|choice| choice.id == design_id)
            .cloned()
            .or_else(|| {
                if design_id.is_empty() {
                    return None;
                }
                let unavailable = AgentDesignChoice {
                    id: design_id.to_owned(),
                    name: "Stored design (currently unavailable)".into(),
                };
                designs.push(unavailable.clone());
                Some(unavailable)
            });
        let design: Element<'_, Edit> = if ssh && self.options.ai_agent_disabled {
            let value = selected_design.map_or_else(|| "Use default".into(), |choice| choice.name);
            let display = container(row![
                text(value.clone())
                    .width(Length::Fill)
                    .size(13)
                    .style(text::secondary),
                text("▾").size(13).style(text::secondary),
            ])
            .padding(6)
            .width(Length::Fill)
            .style(container::bordered_box)
            .into();
            PickerControl::AiDesign.disabled(display, &value)
        } else {
            let picker = pick_list(designs, selected_design, |choice| {
                Edit::AiAgentDesign((!choice.id.is_empty()).then_some(choice.id))
            })
            .width(Length::Fill)
            .text_size(13);
            if ssh {
                PickerControl::AiDesign
                    .bind(
                        picker
                            .keyboard_navigation(self.ai_design_picker.clone())
                            .accessibility_key(|choice| choice.id.clone()),
                    )
                    .into()
            } else {
                picker.into()
            }
        };
        let profile = pick_list(ai_choices, Some(selected), |choice| {
            Edit::AiProfile(choice.0)
        })
        .width(Length::Fill);
        let agent_disabled = checkbox(self.options.ai_agent_disabled)
            .label(AiControl::AgentDisabled.label())
            .on_toggle(Edit::AiAgentDisabled);
        let choices = if let Some(id) = ssh_profile {
            let memory_action = (id != 0).then_some(Edit::OpenMemory);
            let memory = dialog_design::secondary_action(AiControl::Memory.label())
                .on_press_maybe(memory_action.clone());
            let focus = self.ai_controls[AiControl::AgentDisabled as usize].clone();
            let agent_action = Some(Edit::AiAgentDisabled(!self.options.ai_agent_disabled));
            column![
                text("AI profile").size(13),
                PickerControl::AiProfile.bind(profile.text_size(13).keyboard_navigation(self.ai_profile_picker.clone())
                    .accessibility_key(|choice| match &choice.0 {
                        Some(ProfileRef::Numeric(id)) => id.to_string(),
                        Some(ProfileRef::Policy(id)) => id.clone(),
                        None => String::new(),
                    })),
                java_ai_profile,
                ai_hint(297, "A stored profile assignment is kept if the profile becomes unavailable."),
                accessibility::press(
                    keyboard_table::action_with_id(agent_disabled.text_size(13).into(), agent_action.clone(), false, Some(focus.clone())),
                    AiControl::AgentDisabled.node(), accessibility::checked(Role::CheckBox, AiControl::AgentDisabled.label(), self.options.ai_agent_disabled),
                    Some(focus), agent_action,
                ),
                ai_hint(298, "Ask and other AI chat features remain available when agent execution is disabled."),
                self.ai_button(AiControl::Memory, memory.into(), memory_action),
                if id == 0 {
                    ai_hint(299, "Save the connection to open its memory.")
                } else {
                    ai_hint(299, "Connection memory provides rules for AI requests on this connection.")
                },
                text("AI agent design").size(13),
                design,
                ai_hint(300, "Choose a design for this connection. Manage combinations in AI Manager → AI Agent Design."),
                text("Connection skills").size(13),
                ai_hint(301, "Assign skills to this connection. Skills scoped to connections only apply where assigned."),
            ]
            .spacing(8)
        } else {
            column![
                labeled("AI chat profile", profile),
                java_ai_profile,
                agent_disabled,
                labeled("AI agent design", design),
                text("Assigned AI skills").size(14),
            ]
            .spacing(8)
        };
        self.ai_skill_list(choices, view.ai_skills, ssh)
    }

    fn ai_button<'a>(
        &self,
        field: AiControl,
        content: Element<'a, Edit>,
        action: Option<Edit>,
    ) -> Element<'a, Edit> {
        let focus = self.ai_controls[field as usize].clone();
        accessibility::press(
            keyboard_table::action_with_id(content, action.clone(), true, Some(focus.clone())),
            field.node(),
            accessibility::named(Role::Button, field.label()),
            Some(focus),
            action,
        )
    }

    fn ai_skill_list<'a>(
        &'a self,
        choices: iced::widget::Column<'a, Edit>,
        skills: &[crate::ai_manager::ConnectionSkillChoice<'_>],
        ssh: bool,
    ) -> Element<'a, Edit> {
        let skills = skills
            .iter()
            .filter(|choice| ssh || choice.available_to_quick_connect());
        if skills.clone().next().is_none() && self.options.ai_skills.is_empty() {
            return choices.push(ai_hint(302, "No skills available")).into();
        }
        let query = self.ai_skill_search.trim().to_lowercase();
        let matches = |name: &str| name.to_lowercase().contains(&query);
        let search = text_input(AiControl::Search.label(), &self.ai_skill_search)
            .on_input(Edit::AiSkillSearch)
            .width(Length::Fill);
        let choices = choices.push(if ssh {
            let focus = self.ai_controls[AiControl::Search as usize].clone();
            accessibility::text_value(
                search.id(focus.clone()).into(),
                AiControl::Search.node(),
                AiControl::Search.label(),
                focus,
                &self.ai_skill_search,
                Some(Edit::AiSkillSearch),
            )
        } else {
            search.into()
        });
        let mut visible = Vec::new();
        let can_assign = self.options.ai_skills.len() < MAX_ASSIGNED_SKILLS;
        for choice in skills.clone().filter(|choice| {
            if ssh {
                choice.matches(&query)
            } else {
                matches(choice.name())
            }
        }) {
            let name = if ssh {
                choice.label()
            } else {
                choice.name().to_owned()
            };
            let checked = self.options.ai_skills.contains(&choice.id);
            visible.push(skills::Row {
                id: choice.id,
                name,
                checked,
                enabled: checked || can_assign,
            });
        }
        for &id in &self.options.ai_skills {
            if !skills.clone().any(|choice| choice.id == id) {
                let label = format!("Unavailable skill {id}");
                if matches(&label) {
                    visible.push(skills::Row {
                        id,
                        name: label,
                        checked: true,
                        enabled: true,
                    });
                }
            }
        }
        if ssh {
            let list = skills::ssh(
                self.ai_skill_list.clone(),
                &self.ai_skill_nodes,
                visible,
                self.ai_skill_cursor,
            );
            choices
                .push(keyed_column![(self.ai_skill_search_revision, list)])
                .into()
        } else {
            choices.push(skills::local(visible)).into()
        }
    }

    pub(super) fn reveal_ai_skill<Message: 'static>(&self, page: Id, id: u64) -> Task<Message> {
        skills::reveal(page, self.ai_skill_list.clone(), id)
    }

    pub(super) fn view(&self, view: &ViewChoices<'_>, combined: bool) -> Element<'_, Edit> {
        let heading = checkbox(self.show)
            .label("Show terminal overrides")
            .on_toggle(Edit::Show);
        if !self.show {
            return heading.into();
        }
        let highlighting = highlight_picker(
            &view.highlighting,
            self.options.highlight_set.as_deref(),
            Edit::HighlightSet,
        );
        let (themes, selected_theme) = theme_choices(view.themes, self.options.theme.as_ref());
        let mut choices = column![
            combined.then(
                || column![text("Session journal").size(16), self.journal_view(view)].spacing(8)
            ),
            labeled("Keyword highlighting", highlighting),
            labeled(
                "Theme",
                pick_list(themes, Some(selected_theme), |choice| Edit::Theme(
                    choice.value
                ))
                .width(Length::Fill)
            ),
            labeled(
                "Font family",
                text_input("Inherit", &self.font).on_input(Edit::FontFamily)
            ),
            labeled(
                "Font size",
                text_input("Inherit", &self.size).on_input(Edit::FontSize)
            ),
            labeled(
                "Cursor shape",
                pick(
                    CursorStyle::ALL,
                    self.options.cursor_style,
                    Edit::CursorStyle
                )
            ),
            labeled(
                "Bold text",
                pick(BoldTextMode::ALL, self.options.bold, Edit::Bold)
            ),
            labeled(
                "Terminal colors",
                toggle(self.options.sgr_enabled, Edit::Colors)
            ),
            combined.then(|| labeled("Text encoding", self.encoding_picker(None))),
            labeled(
                "Initial columns",
                text_input("Inherit", &self.columns).on_input(Edit::Columns)
            ),
            labeled(
                "Initial rows",
                text_input("Inherit", &self.rows).on_input(Edit::Rows)
            ),
            labeled(
                "Maximum scrollback lines",
                text_input("Inherit", &self.scrollback_lines).on_input(Edit::ScrollbackLines)
            ),
            labeled(
                "Scrollback memory limit (MiB)",
                text_input("Inherit", &self.scrollback_memory).on_input(Edit::ScrollbackMemory)
            ),
            labeled(
                "Scrollback compression",
                toggle(
                    self.options.scrollback_compression,
                    Edit::ScrollbackCompression
                )
            ),
            labeled(
                "Confirm closing",
                toggle(self.options.confirm_close, Edit::ConfirmClose)
            ),
            labeled(
                "Paste line delay (ms)",
                text_input("Inherit", &self.paste_line_delay).on_input(Edit::PasteLineDelay)
            ),
        ]
        .spacing(6);
        if combined {
            choices = choices.push(self.ai_view(view, None));
        }
        let labels = ["Foreground", "Background", "Cursor", "Selection"]
            .into_iter()
            .chain(ANSI_NAMES);
        let fields = labels
            .enumerate()
            .fold(column![].spacing(6), |fields, (index, label)| {
                fields.push(labeled(
                    label,
                    text_input("Inherit", &self.colors[index])
                        .on_input(move |value| Edit::Color(index, value)),
                ))
            });
        let reset = if combined {
            button("Use global defaults").on_press(Edit::Reset)
        } else {
            button("Use global terminal defaults").on_press(Edit::ResetTerminal)
        };
        let header = row![heading, reset]
            .spacing(8)
            .align_y(iced::Alignment::Center);
        let hint = if combined {
            "Clear a field or select Inherit to follow the current default. Initial size applies when opening a terminal. Text encoding applies to new sessions and reconnects."
        } else {
            "Clear a field or select Inherit to follow the current default. Initial size applies when opening a terminal."
        };
        column![header, text(hint).size(12), choices, fields]
            .spacing(8)
            .into()
    }
}

#[derive(Clone, Eq, PartialEq)]
pub(crate) struct ThemeChoice {
    pub(crate) value: Option<ThemeOverride>,
    label: String,
}

impl fmt::Display for ThemeChoice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.label)
    }
}

pub(crate) fn theme_choices(
    themes: &Themes,
    stored: Option<&ThemeOverride>,
) -> (Vec<ThemeChoice>, ThemeChoice) {
    let inherit = ThemeChoice {
        value: None,
        label: "Inherit".into(),
    };
    let resolved = stored
        .and_then(|stored| stored.resolved_theme(themes))
        .map(|theme| theme.id);
    let mut choices = vec![inherit.clone()];
    choices.extend(themes.iter().map(|theme| ThemeChoice {
        value: if resolved == Some(theme.id) {
            stored.cloned()
        } else {
            Some(theme.id.into())
        },
        label: theme.name.into(),
    }));
    let selected = stored.map_or(inherit, |stored| {
        choices
            .iter()
            .find(|choice| choice.value.as_ref() == Some(stored))
            .cloned()
            .unwrap_or_else(|| {
                let label = match stored {
                    ThemeOverride::BuiltIn(preset) => format!("Unavailable theme ({preset})"),
                    ThemeOverride::Custom { custom } => {
                        format!("Unavailable custom theme ({custom})")
                    }
                    ThemeOverride::Java { java } => format!("Unavailable Java theme ({java})"),
                };
                let missing = ThemeChoice {
                    value: Some(stored.clone()),
                    label,
                };
                choices.push(missing.clone());
                missing
            })
    });
    (choices, selected)
}

#[derive(Clone, Eq, PartialEq)]
struct HighlightChoice {
    id: String,
    label: String,
}

pub(super) fn highlight_picker<'a, Message: Clone + 'a>(
    catalog: &HighlightChoices<'_>,
    stored: Option<&str>,
    on_change: impl Fn(String) -> Message + 'a,
) -> Element<'a, Message> {
    highlight_picker_with_keyboard(catalog, stored, on_change, None)
}

fn highlight_picker_with_keyboard<'a, Message: Clone + 'a>(
    catalog: &HighlightChoices<'_>,
    stored: Option<&str>,
    on_change: impl Fn(String) -> Message + 'a,
    keyboard: Option<Id>,
) -> Element<'a, Message> {
    let (sets, selected) = highlight_choices(catalog, stored);
    let mut control = pick_list(sets, Some(selected), move |choice: HighlightChoice| {
        on_change(choice.id)
    })
    .text_size(13)
    .width(Length::Fill);
    if let Some(id) = keyboard {
        control = super::form::PickerControl::KeywordHighlighting.bind(
            control
                .keyboard_navigation(id)
                .accessibility_key(|choice| choice.id.clone()),
        );
    }
    let mut picker = column![control].spacing(4);
    if !catalog.enabled {
        picker = picker.push(text("Terminal highlighting is off globally.").size(12));
    }
    picker.into()
}

impl fmt::Display for HighlightChoice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.label)
    }
}

fn highlight_choices(
    catalog: &HighlightChoices<'_>,
    stored: Option<&str>,
) -> (Vec<HighlightChoice>, HighlightChoice) {
    let default_name = catalog
        .default_set
        .and_then(|default| catalog.sets.iter().find(|(id, _)| id == default))
        .map_or("None", |(_, name)| name.as_str());
    let inherit = HighlightChoice {
        id: String::new(),
        label: format!("Inherit ({default_name})"),
    };
    let mut choices = vec![
        inherit.clone(),
        HighlightChoice {
            id: "none".into(),
            label: "None".into(),
        },
    ];
    choices.extend(catalog.sets.iter().map(|(id, name)| HighlightChoice {
        id: id.clone(),
        label: name.clone(),
    }));
    let selected = stored.map_or(inherit, |stored| {
        choices
            .iter()
            .find(|choice| choice.id == stored)
            .cloned()
            .unwrap_or_else(|| {
                let missing = HighlightChoice {
                    id: stored.into(),
                    label: format!("Missing set ({stored})"),
                };
                choices.push(missing.clone());
                missing
            })
    });
    (choices, selected)
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct AiChoice(pub(crate) Option<ProfileRef>, String);

#[test]
fn imported_ai_profile_adoption_requires_matching_provenance_and_replaces_the_hint() {
    let source = |fingerprint: u8| -> JavaProfileSource {
        serde_json::from_value(serde_json::json!({
            "id": "java-chat",
            "fingerprint": vec![fingerprint; 32],
        }))
        .unwrap()
    };
    let mut hint = crate::ai_manager::JavaAiProfileHint::from_id("java-chat").unwrap();
    let exact = source(1);
    hint.associate_source(&[&exact]);
    let options = TerminalOverrides {
        java_ai_profile: Some(hint),
        ..TerminalOverrides::default()
    };
    let mut dismissed = Draft::new(&options);
    assert!(dismissed.update(Edit::DismissJavaAiProfile));
    let dismissed = dismissed.value().unwrap();
    assert!(dismissed.java_ai_profile.is_none() && dismissed.java_ai_profile_dismissed);
    let mut draft = Draft::new(&options);
    let reference = ProfileRef::Numeric(4);
    assert!(!draft.update(Edit::AdoptJavaAiProfile(reference.clone(), source(2))));
    assert!(draft.value().unwrap().ai_profile.is_none());
    assert!(draft.update(Edit::AdoptJavaAiProfile(reference.clone(), exact)));
    let saved = draft.value().unwrap();
    assert_eq!(saved.ai_profile, Some(reference));
    assert!(saved.java_ai_profile.is_none());
    assert!(saved.java_ai_profile_dismissed);
}

pub(crate) fn ai_profile_choices(
    profiles: &[(Option<u64>, ProfileRef, String)],
    saved: Option<&ProfileRef>,
) -> (Vec<AiChoice>, AiChoice) {
    let inherit = AiChoice(None, "Inherit".into());
    let mut choices = vec![inherit.clone()];
    let mut selected = saved.map_or(inherit, |reference| {
        AiChoice(Some(reference.clone()), "Unavailable profile".into())
    });
    for (legacy_alias, reference, name) in profiles {
        let choice = AiChoice(Some(reference.clone()), name.clone());
        if saved.is_some_and(|saved| {
            saved == reference
                || matches!(saved, ProfileRef::Numeric(previous) if Some(*previous) == *legacy_alias)
        }) {
            selected = choice.clone();
        }
        choices.push(choice);
    }
    (choices, selected)
}

#[cfg(test)]
#[test]
fn connection_ai_picker_preserves_an_unavailable_policy_reference() {
    use serde_json::json;

    let legacy_id = 1_u64 << 63;
    let policy = ProfileRef::Policy("policy-connection".into());
    let profiles = [(
        Some(legacy_id),
        policy.clone(),
        "Organization profile".into(),
    )];
    let (_, legacy_choice) = ai_profile_choices(&profiles, Some(&ProfileRef::Numeric(legacy_id)));
    assert_eq!(legacy_choice.0, Some(policy.clone()));

    for saved in [json!(legacy_id), json!("policy-connection")] {
        let options: TerminalOverrides =
            serde_json::from_value(json!({"ai_profile": saved})).unwrap();
        let mut draft = Draft::new(&options);
        let (_, unavailable) = ai_profile_choices(&[], options.ai_profile.as_ref());
        assert_eq!(unavailable.to_string(), "Unavailable profile");
        assert!(draft.update(Edit::FontSize("14".into())));
        assert_eq!(
            serde_json::to_value(draft.value().unwrap()).unwrap()["ai_profile"],
            saved
        );

        assert!(draft.update(Edit::AiProfile(legacy_choice.0.clone())));
        assert_eq!(draft.value().unwrap().ai_profile, Some(policy.clone()));
    }
}

#[cfg(test)]
#[test]
fn connection_ai_picker_does_not_infer_a_numeric_policy_alias() {
    let numeric = ProfileRef::Numeric(u64::MAX);
    let named = ProfileRef::Policy("policy-connection".into());
    let choices = [(None, named.clone(), "Organization profile".into())];
    let (_, unavailable) = ai_profile_choices(&choices, Some(&numeric));
    assert_eq!(unavailable.to_string(), "Unavailable profile");
    assert_eq!(unavailable.0, Some(numeric.clone()));
    let (_, selected) = ai_profile_choices(&choices, Some(&named));
    assert_eq!(selected.to_string(), "Organization profile");
    assert_eq!(selected.0, Some(named.clone()));

    let choices = [
        (None, numeric.clone(), "User profile".into()),
        (None, named, "Organization profile".into()),
    ];
    let (_, selected) = ai_profile_choices(&choices, Some(&numeric));
    assert_eq!(selected.to_string(), "User profile");
    assert_eq!(selected.0, Some(numeric));
}

impl fmt::Display for AiChoice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.1)
    }
}

pub(super) fn isolation_row<'a, Message: 'a>(
    label: &'static str,
    control: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    row![
        text(label).size(13).width(160),
        container(control).width(280)
    ]
    .align_y(iced::Alignment::Center)
    .spacing(8)
    .into()
}

fn labeled<'a>(label: &'static str, control: impl Into<Element<'a, Edit>>) -> Element<'a, Edit> {
    row![text(label).width(128), control.into()]
        .align_y(iced::Alignment::Center)
        .spacing(8)
        .into()
}

fn ai_hint(id: u64, label: &'static str) -> Element<'static, Edit> {
    control(
        text(label).size(13).style(text::secondary).into(),
        NodeId(id),
        accessibility::named(Role::Label, label),
        None,
        |_| None,
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Choice<T>(Option<T>);

impl<T: fmt::Display> fmt::Display for Choice<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Some(value) => value.fmt(formatter),
            None => formatter.write_str("Inherit"),
        }
    }
}

fn pick<T: Copy + Eq + fmt::Display + 'static, const N: usize>(
    options: [T; N],
    selected: Option<T>,
    edit: fn(Option<T>) -> Edit,
) -> Element<'static, Edit> {
    let choices: Vec<_> = [Choice(None)]
        .into_iter()
        .chain(options.map(|value| Choice(Some(value))))
        .collect();
    pick_list(choices, Some(Choice(selected)), move |choice| {
        edit(choice.0)
    })
    .width(Length::Fill)
    .into()
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Toggle(bool);

impl fmt::Display for Toggle {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(if self.0 { "On" } else { "Off" })
    }
}

fn toggle(selected: Option<bool>, edit: fn(Option<bool>) -> Edit) -> Element<'static, Edit> {
    let choices = [
        Choice(None),
        Choice(Some(Toggle(true))),
        Choice(Some(Toggle(false))),
    ];
    pick_list(choices, Some(Choice(selected.map(Toggle))), move |choice| {
        edit(choice.0.map(|value| value.0))
    })
    .width(Length::Fill)
    .into()
}

pub(super) fn parse_paste_line_delay(value: &str) -> Result<Option<u16>, String> {
    let value = value.trim();
    let delay = (!value.is_empty())
        .then(|| {
            value
                .parse()
                .map_err(|_| "Enter a paste line delay from 0 to 1000 ms.")
        })
        .transpose()?;
    crate::connection_store::validate_paste_line_delay(delay).map_err(|error| error.to_string())?;
    Ok(delay)
}

pub(super) fn strict_terminal_mode<'a, M: Clone + 'a>(
    selected: Option<bool>,
    edit: fn(Option<bool>) -> M,
    keyboard: Option<Id>,
) -> Element<'a, M> {
    #[derive(Clone, Copy, Eq, PartialEq)]
    struct Strict(Option<bool>);
    impl fmt::Display for Strict {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str(match self.0 {
                None => "Automatic (on in a sandbox)",
                Some(true) => "On",
                Some(false) => "Off",
            })
        }
    }
    let choices = [Strict(None), Strict(Some(true)), Strict(Some(false))];
    let picker = pick_list(choices, Some(Strict(selected)), move |choice| {
        edit(choice.0)
    })
    .width(Length::Fill)
    .text_size(13);
    if let Some(id) = keyboard {
        super::form::PickerControl::StrictTerminalMode
            .bind(picker.keyboard_navigation(id))
            .into()
    } else {
        picker.into()
    }
}

#[cfg(test)]
#[test]
fn connection_highlight_picker_preserves_inherit_none_and_missing_ids() {
    let catalog = HighlightChoices {
        sets: &[
            ("builtin.errors".into(), "Errors and warnings".into()),
            ("ops-errors".into(), "Operations errors".into()),
        ],
        default_set: Some("ops-errors"),
        enabled: false,
    };
    let (choices, selected) = highlight_choices(&catalog, Some("missing-shared-set"));
    assert_eq!(
        choices
            .iter()
            .map(|choice| (choice.id.as_str(), choice.label.as_str()))
            .collect::<Vec<_>>(),
        [
            ("", "Inherit (Operations errors)"),
            ("none", "None"),
            ("builtin.errors", "Errors and warnings"),
            ("ops-errors", "Operations errors"),
            ("missing-shared-set", "Missing set (missing-shared-set)"),
        ]
    );
    assert_eq!(selected.id, "missing-shared-set");
    for (stored, expected) in [
        (None, ""),
        (Some("none"), "none"),
        (Some("ops-errors"), "ops-errors"),
    ] {
        let (_, selected) = highlight_choices(&catalog, stored);
        assert_eq!(selected.id, expected);
    }
    let (_, selected) = highlight_choices(
        &HighlightChoices {
            default_set: Some("deleted-default"),
            ..catalog
        },
        None,
    );
    assert_eq!(selected.label, "Inherit (None)");
}

#[cfg(test)]
#[test]
fn connection_theme_picker_uses_custom_names_and_preserves_missing_ids() {
    use crate::terminal_theme::{Preset, Scheme};

    let mut themes = Themes::default();
    let mut draft = Draft::new(&TerminalOverrides::default());
    let id = themes.store(None, "Operations", Scheme::default()).unwrap();
    let custom = ThemeOverride::from(id);
    assert!(draft.update(Edit::Theme(Some(custom.clone()))));
    let saved = draft.value().unwrap();
    let (choices, selected) = theme_choices(&themes, saved.theme.as_ref());
    assert_eq!(choices.len(), 1 + Preset::ALL.len() + 1);
    assert_eq!(selected.value, Some(custom.clone()));
    assert_eq!(selected.label, "Operations");

    themes.remove(id);
    let mut reopened = Draft::new(&saved);
    let (choices, selected) = theme_choices(&themes, reopened.options.theme.as_ref());
    assert_eq!(choices.len(), 1 + Preset::ALL.len() + 1);
    assert_eq!(selected.value, Some(custom));
    assert!(selected.label.starts_with("Unavailable custom theme"));
    assert_eq!(reopened.value().unwrap(), saved);
    reopened.update(Edit::Theme(None));
    assert!(reopened.value().unwrap().theme.is_none());
}

#[cfg(test)]
#[test]
fn connection_theme_picker_displays_imported_name_without_rewriting_java_link() {
    use crate::terminal_theme::java;

    let scratch = crate::snippets::tests::Profile::new();
    let path = scratch.0.join("themes.xml");
    std::fs::write(
        &path,
        b"<themes><theme id=\"My-Java-Theme\"><name>Java Operations</name></theme></themes>",
    )
    .unwrap();
    let stored = ThemeOverride::from_java("My-Java-Theme".into()).unwrap();
    let mut themes = Themes::default();
    let (_, missing) = theme_choices(&themes, Some(&stored));
    assert!(missing.label.starts_with("Unavailable Java theme"));
    java::merge(&mut themes, java::read(&path).unwrap()).unwrap();
    let (choices, selected) = theme_choices(&themes, Some(&stored));
    assert_eq!(selected.label, "Java Operations");
    assert_eq!(selected.value, Some(stored));
    assert_eq!(
        choices
            .iter()
            .filter(|choice| choice.label == selected.label)
            .count(),
        1
    );
    assert!(choices.contains(&selected));
}

#[cfg(test)]
mod paste_delay_tests {
    use super::*;
    use crate::settings_search::test_input;
    use iced::advanced::widget::operation::focusable;
    use iced::keyboard::{Key, key::Named};
    use iced::{Font, Renderer, Size};
    use iced_runtime::{Action, UserInterface, task, user_interface::Cache};

    #[test]
    fn own_pause_is_independent_of_style_and_retains_its_draft_when_disabled() {
        let mut draft = Draft::new(&TerminalOverrides::default());
        assert_eq!(
            draft.value_with_style(false).unwrap().paste_line_delay_ms,
            None
        );
        draft.update(Edit::UseOwnPasteLineDelay(true, 125));
        assert_eq!(
            draft.value_with_style(false).unwrap().paste_line_delay_ms,
            Some(125)
        );
        draft.update(Edit::OwnPasteLineDelay("250".into()));
        draft.update(Edit::UseOwnPasteLineDelay(false, 125));
        assert_eq!(
            draft.value_with_style(false).unwrap().paste_line_delay_ms,
            None
        );
        assert!(!draft.update(Edit::OwnPasteLineDelay("999".into())));
        draft.update(Edit::UseOwnPasteLineDelay(true, 500));
        assert_eq!(
            draft.value_with_style(false).unwrap().paste_line_delay_ms,
            Some(250)
        );
        draft.update(Edit::OwnPasteLineDelay("0".into()));
        assert_eq!(draft.value().unwrap().paste_line_delay_ms, Some(0));
        draft.update(Edit::OwnPasteLineDelay(String::new()));
        assert!(draft.value().is_err());
        draft.update(Edit::UseOwnPasteLineDelay(false, 500));
        assert_eq!(draft.value().unwrap().paste_line_delay_ms, None);
    }

    #[test]
    fn existing_pause_and_legacy_text_fields_keep_their_semantics() {
        let mut draft = Draft::new(&TerminalOverrides {
            paste_line_delay_ms: Some(0),
            ..Default::default()
        });
        assert!(draft.own_paste_line_delay);
        draft.update(Edit::UseOwnPasteLineDelay(false, 125));
        draft.update(Edit::UseOwnPasteLineDelay(true, 125));
        assert_eq!(draft.value().unwrap().paste_line_delay_ms, Some(0));
        draft.update(Edit::PasteLineDelay("1000".into()));
        assert_eq!(draft.value().unwrap().paste_line_delay_ms, Some(1000));
        draft.update(Edit::PasteLineDelay("1001".into()));
        assert!(draft.value().is_err());
        draft.update(Edit::PasteLineDelay(String::new()));
        assert!(!draft.own_paste_line_delay);
        assert_eq!(draft.value().unwrap().paste_line_delay_ms, None);
    }

    #[test]
    fn keyboard_enables_the_pause_override_and_steps_its_value() {
        let mut draft = Draft::new(&TerminalOverrides::default());
        let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
        let mut interface = UserInterface::build(
            draft.ssh_paste_delay_view(125),
            Size::new(600.0, 100.0),
            Cache::default(),
            &mut renderer,
        );
        test_input::apply(
            &mut interface,
            &renderer,
            task::effect(Action::widget(focusable::focus_next())),
        );
        let messages = test_input::press(
            &mut interface,
            &mut renderer,
            Key::Named(Named::Space),
            None,
        );
        assert!(matches!(
            messages.as_slice(),
            [Edit::UseOwnPasteLineDelay(true, 125)]
        ));
        drop(interface);
        draft.update(Edit::UseOwnPasteLineDelay(true, 125));
        let mut interface = UserInterface::build(
            draft.ssh_paste_delay_view(125),
            Size::new(600.0, 100.0),
            Cache::default(),
            &mut renderer,
        );
        for _ in 0..2 {
            test_input::apply(
                &mut interface,
                &renderer,
                task::effect(Action::widget(focusable::focus_next())),
            );
        }
        assert!(
            matches!(test_input::press(&mut interface, &mut renderer, Key::Named(Named::ArrowUp), None).as_slice(), [Edit::OwnPasteLineDelay(value)] if value == "135")
        );
    }
}
