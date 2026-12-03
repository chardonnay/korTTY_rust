use std::{cell::Cell, collections::BTreeSet, io, path::Path};

use iced::keyboard::{Key, key::Named};
use iced::widget::{Id, checkbox, column, container, pick_list, row, scrollable, text, text_input};
use iced::{Element, Length};

use crate::ai_manager::{Configuration, ConnectionSkillChoice, ProfileRef};
use crate::connection_store::{AiAssignments, MAX_ASSIGNED_AI_SKILLS, Search};
use crate::connection_window::ai_profile_choices;
use crate::workspace::dialog_design::{
    self, accessibility,
    keyboard_table::{self, TableKey},
};

use super::view::{Control, action};
use super::{Dialog, Message, Protocol, Workspace};
use crate::workspace::backup_data::quick_connect_skills::Reference;
use crate::workspace::tab_titles::WindowSettings;

pub(super) fn profile_available(config: &Configuration, reference: &ProfileRef) -> bool {
    config
        .resolve_profile_reference(reference)
        .is_some_and(|id| {
            config
                .interactive_chat_profiles()
                .any(|(candidate, ..)| candidate == id)
        })
}

pub(super) fn available_skill_assignments(config: &Configuration, requested: &[u64]) -> Vec<u64> {
    let available: BTreeSet<_> = config
        .connection_skill_choices()
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let mut seen = BTreeSet::new();
    requested
        .iter()
        .copied()
        .filter(|id| available.contains(id) && seen.insert(*id))
        .take(MAX_ASSIGNED_AI_SKILLS)
        .collect()
}

pub(super) fn save_skill_defaults(
    settings: &mut WindowSettings,
    path: &Path,
    skills: Vec<u64>,
    finish_review: bool,
) -> io::Result<()> {
    let previous = std::mem::replace(&mut settings.quick_connect_ai_skills, skills);
    let imported = finish_review.then(|| {
        settings
            .java_quick_connect_ai_skills
            .replace(Default::default())
    });
    if let Err(error) = settings.save(path) {
        settings.quick_connect_ai_skills = previous;
        if let Some(imported) = imported {
            settings.java_quick_connect_ai_skills = imported;
        }
        return Err(error);
    }
    Ok(())
}

impl Dialog {
    pub(super) fn reset_ai_draft(&mut self) {
        self.ai = match self.protocol {
            Protocol::Ssh => self
                .selected()
                .map(|profile| AiAssignments::from_terminal(&profile.terminal)),
            Protocol::Local => self
                .selected_local()
                .map(|profile| AiAssignments::from_terminal(&profile.terminal)),
            Protocol::Serial => self
                .selected_serial()
                .map(|profile| profile.terminal_ai.clone()),
            _ => None,
        }
        .unwrap_or_else(|| AiAssignments {
            skills: self.ai_skill_defaults.clone(),
            ..Default::default()
        });
        self.ai_edited = false;
        self.ai_skill_search.clear();
        self.ai_skill_focus = None;
        self.review_java_ai_skills = false;
    }

    pub(super) fn update_skill_selection(&mut self, config: &Configuration, select: bool) {
        let choices = config.connection_editor_skill_choices();
        let available: BTreeSet<_> = choices
            .iter()
            .filter(|choice| choice.available_to_quick_connect())
            .map(|choice| choice.id)
            .collect();
        if select {
            for choice in choices {
                if self.ai.skills.len() >= MAX_ASSIGNED_AI_SKILLS {
                    break;
                }
                if choice.available_to_quick_connect() && !self.ai.skills.contains(&choice.id) {
                    self.ai.skills.push(choice.id);
                }
            }
        } else {
            self.ai.skills.retain(|id| !available.contains(id));
        }
        self.ai_edited = true;
    }

    pub(super) fn ai_view(&self, config: &Configuration) -> Option<Element<'_, Message>> {
        let profiles = config
            .interactive_chat_profiles()
            .filter_map(|(id, name, ..)| {
                Some((
                    config.legacy_policy_alias(id),
                    config.profile_reference(id)?,
                    name.to_owned(),
                ))
            })
            .collect::<Vec<_>>();
        let choices = config.connection_editor_skill_choices();
        let skills: Vec<_> = choices
            .iter()
            .filter(|choice| choice.available_to_quick_connect())
            .collect();
        if profiles.is_empty()
            && skills.is_empty()
            && self.ai.is_empty()
            && self.java_ai_skills.is_none()
        {
            return None;
        }
        let mut body = column![].spacing(6);
        if !profiles.is_empty() || self.ai.profile.is_some() {
            let (choices, selected) = ai_profile_choices(&profiles, self.ai.profile.as_ref());
            body = body.push(text("AI profile").size(13)).push(
                pick_list(choices, Some(selected), |choice| {
                    Message::AiProfile(choice.0)
                })
                .text_size(13)
                .width(Length::Fill),
            );
        }
        if self.java_ai_skills.is_some() {
            body = body.push(action(
                Control::SkillReviewJava,
                if self.review_java_ai_skills {
                    "Hide Java skill defaults"
                } else {
                    "Review Java skill defaults"
                },
                Some(Message::AiSkillReviewJavaDefaults),
                false,
            ));
            if self.review_java_ai_skills {
                body = body.push(self.java_skill_review(config));
            }
        }
        if !skills.is_empty() || !self.ai.skills.is_empty() || self.review_java_ai_skills {
            let search = Control::SkillSearch;
            let input = text_input("Search skills (supports *)", &self.ai_skill_search)
                .id(search.widget())
                .on_input(Message::AiSkillSearch)
                .size(13);
            body = body
                .push(text("Connection skills").size(13))
                .push(accessibility::text_value(
                    input.into(),
                    search.node(),
                    "Search skills",
                    search.widget(),
                    &self.ai_skill_search,
                    Some(Message::AiSkillSearch),
                ))
                .push(self.ai_skill_panel(&skills))
                .push(
                    row![
                        action(
                            Control::SkillAll,
                            "All",
                            (!skills.is_empty()).then_some(Message::AiSkillSelectAll),
                            false
                        ),
                        action(
                            Control::SkillClear,
                            "Clear",
                            (!skills.is_empty()).then_some(Message::AiSkillClear),
                            false
                        ),
                        action(
                            Control::SkillSave,
                            "Save as Default",
                            Some(Message::AiSkillSaveDefaults),
                            false
                        ),
                    ]
                    .spacing(8),
                );
        }
        Some(body.into())
    }

    fn java_skill_review(&self, config: &Configuration) -> Element<'_, Message> {
        let rows = self
            .java_ai_skills
            .iter()
            .flat_map(|defaults| defaults.entries())
            .map(|entry| {
                let source = entry.label();
                let label = match java_skill_match(config, entry) {
                    Some((_, name)) => format!("{source} → {name}"),
                    None => format!("{source} · choose a local skill"),
                };
                text(label).size(13).into()
            });
        column![
            scrollable(column(rows).spacing(4)).height(110),
            action(
                Control::SkillAddJava,
                "Add matches to selection",
                (!self.new_java_skill_matches(config).is_empty())
                    .then_some(Message::AiSkillAddJavaMatches),
                false
            ),
            text(
                "Choose any remaining local skills, then use Save as Default to finish the review."
            )
            .size(13),
        ]
        .spacing(6)
        .into()
    }

    pub(super) fn add_java_skill_matches(&mut self, config: &Configuration) {
        let matches = self.new_java_skill_matches(config);
        if !matches.is_empty() {
            self.ai.skills.extend(matches);
            self.ai_edited = true;
        }
    }

    fn new_java_skill_matches(&self, config: &Configuration) -> Vec<u64> {
        self.java_ai_skills
            .iter()
            .flat_map(|defaults| defaults.entries())
            .filter_map(|entry| java_skill_match(config, entry).map(|(id, _)| id))
            .filter(|id| !self.ai.skills.contains(id))
            .take(MAX_ASSIGNED_AI_SKILLS.saturating_sub(self.ai.skills.len()))
            .collect()
    }

    fn ai_skill_matches(&self, skills: &[&ConnectionSkillChoice<'_>]) -> Vec<(u64, String)> {
        let search = Search::new(&self.ai_skill_search);
        let available = skills.iter().filter_map(|choice| {
            let label = choice.label();
            (search.matches(&label)
                || search.matches(choice.name())
                || search.matches(&choice.id.to_string()))
            .then_some((choice.id, label))
        });
        let unavailable = self.ai.skills.iter().copied().filter_map(|id| {
            let label = format!("Unavailable skill {id}");
            (!skills.iter().any(|choice| choice.id == id)
                && (search.matches(&label) || search.matches(&id.to_string())))
            .then_some((id, label))
        });
        available.chain(unavailable).collect()
    }

    pub(super) fn ai_skill_row_id(id: u64) -> Id {
        Id::from(format!("quick-connect-skill-{id}"))
    }

    fn ai_skill_panel(&self, skills: &[&ConnectionSkillChoice<'_>]) -> Element<'static, Message> {
        let visible = self.ai_skill_matches(skills);
        let selected_row = self
            .ai_skill_focus
            .and_then(|id| visible.iter().position(|row| row.0 == id));
        let can_assign = self.ai.skills.len() < MAX_ASSIGNED_AI_SKILLS;
        let entries: Vec<_> = visible
            .iter()
            .map(|(id, _)| {
                let checked = self.ai.skills.contains(id);
                (*id, checked, checked || can_assign)
            })
            .collect();
        let list: Element<'static, Message> = if visible.is_empty() {
            text("No matching skills").size(13).into()
        } else {
            column(visible.into_iter().zip(&entries).enumerate().map(
                |(index, ((id, label), &(_, checked, enabled)))| {
                    let control = checkbox(checked)
                        .label(label)
                        .text_size(13)
                        .on_toggle_maybe(
                            enabled.then_some(move |checked| Message::AiSkill(id, checked)),
                        );
                    container(control)
                        .id(Self::ai_skill_row_id(id))
                        .padding([3, 4])
                        .width(Length::Fill)
                        .style(move |theme| {
                            dialog_design::table_row(
                                theme,
                                selected_row == Some(index),
                                index % 2 != 0,
                            )
                        })
                        .into()
                },
            ))
            .into()
        };
        let panel = container(
            scrollable(container(list).width(Length::Fill).padding(7))
                .id(self.ai_skill_list.clone())
                .height(180),
        )
        .style(container::bordered_box)
        .into();
        if entries.is_empty() {
            return panel;
        }
        let active = Cell::new(selected_row.unwrap_or(0));
        keyboard_table::view_with_id(
            panel,
            self.ai_skill_list.clone(),
            move |key, modifiers, repeat| {
                if !modifiers.is_empty() {
                    return TableKey::Ignored;
                }
                let current = active.get();
                let next = match key {
                    Key::Named(Named::ArrowDown) => (current + 1).min(entries.len() - 1),
                    Key::Named(Named::ArrowUp) => current.saturating_sub(1),
                    Key::Named(Named::Home) => 0,
                    Key::Named(Named::End) => entries.len() - 1,
                    Key::Named(Named::Space) => {
                        let (id, checked, enabled) = entries[current];
                        return TableKey::Handled(
                            (enabled && !repeat).then_some(Message::AiSkill(id, !checked)),
                        );
                    }
                    _ => return TableKey::Ignored,
                };
                active.set(next);
                TableKey::Handled(
                    (next != current).then_some(Message::AiSkillFocus(entries[next].0)),
                )
            },
        )
    }
}

fn java_skill_match<'a>(config: &'a Configuration, entry: &Reference) -> Option<(u64, &'a str)> {
    config.quick_connect_builtin_skill(entry.builtin.as_deref()?)
}

impl Workspace {
    pub(in crate::workspace) fn terminal_ai_assignments<'a>(
        &'a self,
        pane: &'a super::super::PaneSession,
    ) -> (Option<&'a ProfileRef>, &'a [u64]) {
        if let Some(assignment) = pane.quick_ai.as_ref().or_else(|| {
            pane.saved_serial
                .as_ref()
                .map(|profile| &profile.terminal_ai)
        }) {
            return (assignment.profile.as_ref(), &assignment.skills);
        }
        self.terminal_overrides(pane)
            .map_or((None, &[]), |settings| {
                (settings.ai_profile.as_ref(), &settings.ai_skills)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn configured_skills() -> Configuration {
        serde_json::from_value(serde_json::json!({"skills": {"last_id": 9, "skills": {
            "3": {"name": "Production runbook", "target": "CONNECTION", "enabled": true, "content": "Read the runbook."},
            "5": {"name": "Database notes", "target": "CONNECTION", "enabled": true, "content": "Read the notes."},
            "7": {"name": "Disabled skill", "target": "CONNECTION", "enabled": false, "content": "Disabled."},
            "9": {"name": "Hidden skill", "target": "CONNECTION", "enabled": true, "hidden": true, "content": "Hidden."}
        }}})).unwrap()
    }

    #[test]
    fn java_quick_connect_skill_review_adds_only_unique_eligible_builtins() {
        let config: Configuration = serde_json::from_value(serde_json::json!({"skills": {"last_id": 11, "skills": {
            "3": {"name":"Native Rust","builtin":"builtin.lang.rust","enabled":true,"content":"Native Rust instructions."},
            "4": {"name":"Native Python","builtin":"builtin.lang.python","enabled":false,"content":"Disabled."},
            "7": {"name":"Same numeric ID","enabled":true,"content":"Not the archived skill."},
            "11": {"name":"Existing default","enabled":true,"content":"Keep this skill."}
        }}})).unwrap();
        let settings = WindowSettings::decode(
            br#"{"quick_connect_ai_skills":[11],"java_quick_connect_ai_skills":[
            {"id":"java-rust","builtin":"builtin.lang.rust"},
            {"id":"java-python","builtin":"builtin.lang.python"},
            {"id":"7","name":"Same numeric ID"}
        ]}"#,
        )
        .unwrap();
        let mut workspace = Workspace {
            window_settings: settings,
            ..Workspace::default()
        };
        workspace.set_test_ai_configuration(config);
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.show_quick_connect(owner);
        let id = workspace.quick_connect_for_owner(owner).unwrap();
        let _ = workspace.update_quick_connect(id, Message::AiSkillAddJavaMatches);
        assert_eq!(workspace.quick_connect.as_ref().unwrap().ai.skills, [11]);
        let _ = workspace.update_quick_connect(id, Message::AiSkillReviewJavaDefaults);
        let _ = workspace.update_quick_connect(id, Message::AiSkillAddJavaMatches);
        let _ = workspace.update_quick_connect(id, Message::AiSkillAddJavaMatches);
        assert_eq!(workspace.quick_connect.as_ref().unwrap().ai.skills, [11, 3]);
        assert_eq!(workspace.window_settings.quick_connect_ai_skills, [11]);
        let _ = workspace.update_quick_connect(id, Message::Cancel);
        let _ = workspace.show_quick_connect(owner);
        let reopened = workspace.quick_connect.as_ref().unwrap();
        assert_eq!(reopened.ai.skills, [11]);
        assert_eq!(reopened.java_ai_skills.as_ref().unwrap().entries().len(), 3);

        let scratch = tempfile::tempdir().unwrap();
        assert!(
            save_skill_defaults(
                &mut workspace.window_settings,
                scratch.path(),
                vec![11, 3],
                true
            )
            .is_err()
        );
        assert_eq!(
            workspace
                .window_settings
                .java_quick_connect_ai_skills
                .as_ref()
                .unwrap()
                .entries()
                .len(),
            3
        );
        let path = scratch.path().join("window-settings.json");
        save_skill_defaults(&mut workspace.window_settings, &path, vec![11, 3], true).unwrap();
        let saved = WindowSettings::read(&path).unwrap();
        assert_eq!(saved.quick_connect_ai_skills, [11, 3]);
        assert!(
            saved
                .java_quick_connect_ai_skills
                .as_ref()
                .unwrap()
                .entries()
                .is_empty()
        );
    }

    #[test]
    fn quick_connect_skills_without_a_profile_leave_the_profile_picker_hidden() {
        use iced::advanced::widget::Operation;
        use iced_runtime::{UserInterface, user_interface::Cache};

        struct ProfileLabel(bool);
        impl Operation for ProfileLabel {
            fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
                visit(self);
            }

            fn text(&mut self, _: Option<&Id>, _: iced::Rectangle, value: &str) {
                self.0 |= value == "AI profile";
            }
        }

        let config = configured_skills();
        let mut workspace = Workspace::default();
        workspace.set_test_ai_configuration(config.clone());
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.show_quick_connect(owner);
        let dialog = workspace.quick_connect.as_mut().unwrap();
        let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, 13.0.into());
        for reference in [None, Some(ProfileRef::Numeric(99))] {
            let expected = reference.is_some();
            dialog.ai.profile = reference;
            let mut view = UserInterface::build(
                dialog.ai_view(&config).unwrap(),
                iced::Size::new(390.0, 340.0),
                Cache::default(),
                &mut renderer,
            );
            let mut label = ProfileLabel(false);
            view.operate(&renderer, &mut label);
            assert_eq!(label.0, expected);
        }
    }

    #[test]
    fn quick_connect_skill_search_and_bulk_actions_preserve_unavailable_assignments() {
        use crate::settings_search::test_input;
        use iced_runtime::{UserInterface, user_interface::Cache};

        let config = configured_skills();
        let mut workspace = Workspace::default();
        workspace.set_test_ai_configuration(config.clone());
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.show_quick_connect(owner);
        let id = workspace.quick_connect_for_owner(owner).unwrap();
        workspace.quick_connect.as_mut().unwrap().ai.skills = vec![3, 7, 42];
        let _ = workspace.update_quick_connect(id, Message::AiSkillSearch("*TaBaSe*".into()));
        let choices = config.connection_editor_skill_choices();
        let available: Vec<_> = choices
            .iter()
            .filter(|choice| choice.available_to_quick_connect())
            .collect();
        let dialog = workspace.quick_connect.as_ref().unwrap();
        assert_eq!(
            dialog.ai_skill_matches(&available),
            [(5, "Database notes (Connection)".into())]
        );
        assert_eq!(dialog.ai.skills, [3, 7, 42]);
        let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, 13.0.into());
        let mut ui = UserInterface::build(
            dialog.ai_skill_panel(&available),
            iced::Size::new(390.0, 180.0),
            Cache::default(),
            &mut renderer,
        );
        test_input::apply(
            &mut ui,
            &renderer,
            iced::widget::operation::focus(dialog.ai_skill_list.clone()),
        );
        assert!(matches!(
            test_input::press(&mut ui, &mut renderer, Key::Named(Named::Space), None).as_slice(),
            [Message::AiSkill(5, true)]
        ));
        let _ = workspace.update_quick_connect(id, Message::AiSkillSelectAll);
        assert_eq!(
            workspace.quick_connect.as_ref().unwrap().ai.skills,
            [3, 7, 42, 5]
        );
        let _ = workspace.update_quick_connect(id, Message::AiSkillClear);
        let _ = workspace.update_quick_connect(id, Message::AiSkill(9, true));
        assert_eq!(workspace.quick_connect.as_ref().unwrap().ai.skills, [7, 42]);
    }

    #[test]
    fn quick_connect_skill_defaults_round_trip_and_leave_saved_profiles_in_charge() {
        use crate::connection_store::{LocalProfile, Store};

        let config = configured_skills();
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join("window-settings.json");
        let mut settings = WindowSettings::default();
        let skills = available_skill_assignments(&config, &[9, 5, 5, 7, 42]);
        assert_eq!(skills, [5]);
        save_skill_defaults(&mut settings, &path, skills, false).unwrap();
        assert!(save_skill_defaults(&mut settings, scratch.path(), vec![3], false).is_err());
        assert_eq!(settings.quick_connect_ai_skills, [5]);

        let mut workspace = Workspace {
            window_settings: WindowSettings::read(&path).unwrap(),
            ..Workspace::default()
        };
        workspace.set_test_ai_configuration(config);
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.show_quick_connect(owner);
        let id = workspace.quick_connect_for_owner(owner).unwrap();
        assert_eq!(workspace.quick_connect.as_ref().unwrap().ai.skills, [5]);

        let mut store = Store::open(scratch.path().join("connections.json")).unwrap();
        let saved = store
            .save_local(LocalProfile {
                id: 0,
                name: "Saved shell".into(),
                shell: Default::default(),
                command: None,
                working_directory: None,
                isolation: Default::default(),
                shell_integration: false,
                emulation: "xterm-256color".into(),
                terminal_effect: None,
                terminal: crate::connection_store::TerminalOverrides {
                    ai_skills: vec![3],
                    ..Default::default()
                },
            })
            .unwrap();
        let _ = workspace.update_quick_connect(id, Message::Loaded(Ok(store)));
        let _ = workspace.update_quick_connect(id, Message::Select(saved));
        assert_eq!(workspace.quick_connect.as_ref().unwrap().ai.skills, [3]);
        let _ = workspace.update_quick_connect(id, Message::AiSkillClear);
        let dialog = workspace.quick_connect.as_ref().unwrap();
        assert!(dialog.ai.skills.is_empty());
        assert_eq!(dialog.selected_local().unwrap().terminal.ai_skills, [3]);
        let _ = workspace.update_quick_connect(id, Message::AdHocLocal);
        assert_eq!(workspace.quick_connect.as_ref().unwrap().ai.skills, [5]);
    }
}
