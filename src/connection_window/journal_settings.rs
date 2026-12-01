use std::ops::RangeInclusive;

use iced::widget::{Id, checkbox, column, row, rule, text, text_input};
use iced::{Alignment, Element, Length};
use iced_runtime::accessibility::{NodeId, Role, control};

use crate::session_journal::{
    ConnectionConfig, DEFAULT_PART_LIMIT, MAX_CONNECTION_JOURNAL_PARTS, MAX_PART_MIB,
    MAX_SUMMARY_MINUTES,
};
use crate::workspace::dialog_design::{accessibility, keyboard_table, number_input};

const LABEL_WIDTH: f32 = 260.0;
const INPUT_WIDTH: f32 = 96.0;

#[derive(Clone, Debug)]
pub enum Edit {
    Auto(bool),
    Input(bool),
    Summaries(bool),
    Interval(String),
    PartSize(String),
    Parts(String),
}

#[derive(Clone, Copy)]
pub(crate) struct Policy {
    pub(crate) allowed: bool,
    pub(crate) required: bool,
    pub(crate) summaries_allowed: bool,
    pub(crate) max_parts: Option<u32>,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            allowed: true,
            required: false,
            summaries_allowed: true,
            max_parts: None,
        }
    }
}

pub(super) struct Draft {
    settings: ConnectionConfig,
    interval: String,
    part_size: String,
    parts: String,
    focus: [Id; Field::Parts as usize + 1],
}

#[derive(Clone, Copy)]
enum Field {
    Auto,
    Input,
    Summaries,
    Interval,
    PartSize,
    Parts,
}

impl Field {
    fn node(self) -> u64 {
        270 + self as u64
    }

    fn label(self) -> &'static str {
        match self {
            Self::Auto => "Enable session journal for this connection",
            Self::Input => "Capture typed commands at recognized shell prompts",
            Self::Summaries => "Generate AI summaries",
            Self::Interval => "Summary interval (min, 0 = global default)",
            Self::PartSize => "Maximum size per log part (MiB)",
            Self::Parts => "Maximum rotated log parts",
        }
    }
}

impl Draft {
    pub(super) fn new(settings: ConnectionConfig) -> Self {
        Self {
            interval: settings.summary_interval_minutes.to_string(),
            part_size: settings.max_log_size_mib.to_string(),
            parts: settings.max_log_parts.to_string(),
            settings,
            focus: std::array::from_fn(|_| Id::unique()),
        }
    }

    pub(super) fn update(&mut self, edit: Edit) {
        match edit {
            Edit::Auto(enabled) => {
                self.settings.auto_start = enabled;
                if !enabled {
                    for (input, saved, min, max) in [
                        (
                            &mut self.interval,
                            u32::from(self.settings.summary_interval_minutes),
                            0,
                            u32::from(MAX_SUMMARY_MINUTES),
                        ),
                        (
                            &mut self.part_size,
                            u32::from(self.settings.max_log_size_mib),
                            1,
                            u32::from(MAX_PART_MIB),
                        ),
                        (
                            &mut self.parts,
                            self.settings.max_log_parts,
                            1,
                            MAX_CONNECTION_JOURNAL_PARTS,
                        ),
                    ] {
                        if bounded(input, min, max).is_none() {
                            *input = saved.to_string();
                        }
                    }
                }
            }
            Edit::Input(enabled) => self.settings.capture_input = enabled,
            Edit::Summaries(enabled) => self.settings.ai_summaries = enabled,
            Edit::Interval(value) => self.interval = value.chars().take(4).collect(),
            Edit::PartSize(value) => self.part_size = value.chars().take(4).collect(),
            Edit::Parts(value) => self.parts = value.chars().take(11).collect(),
        }
    }

    pub(super) fn value(&self) -> Result<ConnectionConfig, String> {
        let number = |raw: &str, min: u32, max: u32, label: &str| {
            bounded(raw, min, max).ok_or_else(|| format!("Enter {label} from {min} to {max}."))
        };
        Ok(ConnectionConfig {
            summary_interval_minutes: number(
                &self.interval,
                0,
                u32::from(MAX_SUMMARY_MINUTES),
                "summary interval minutes",
            )? as u16,
            max_log_size_mib: number(
                &self.part_size,
                1,
                u32::from(MAX_PART_MIB),
                "journal part size in MiB",
            )? as u16,
            max_log_parts: number(
                &self.parts,
                1,
                MAX_CONNECTION_JOURNAL_PARTS,
                "maximum journal parts",
            )?,
            ..self.settings
        })
    }

    pub(super) fn view(&self, policy: Policy) -> Element<'_, Edit> {
        let part_limit = policy.max_parts.unwrap_or(DEFAULT_PART_LIMIT);
        let clamp = move |value: String| match value.trim().parse::<u32>() {
            Ok(parts) if parts > part_limit => part_limit.to_string(),
            _ => value,
        };
        let parts = clamp(self.parts.clone());
        let enabled = policy.allowed && (policy.required || self.settings.auto_start);
        let summary_editable = enabled && policy.summaries_allowed;
        let interval_editable = summary_editable && self.settings.ai_summaries;
        let interval_edit = interval_editable.then_some(Edit::Interval as fn(String) -> Edit);
        let size_edit = enabled.then_some(Edit::PartSize as fn(String) -> Edit);
        let parts_edit = enabled.then_some(move |value| Edit::Parts(clamp(value)));
        column![
            self.checkbox(Field::Auto, enabled, (policy.allowed && !policy.required).then_some(Edit::Auto)),
            rule::horizontal(1),
            column![
                self.checkbox(Field::Input, self.settings.capture_input, enabled.then_some(Edit::Input)),
                self.checkbox(Field::Summaries, policy.summaries_allowed && self.settings.ai_summaries, summary_editable.then_some(Edit::Summaries)),
                self.quantity(Field::Interval, "0", &self.interval, 0..=i64::from(MAX_SUMMARY_MINUTES), interval_edit),
                self.quantity(Field::PartSize, "25", &self.part_size, 1..=i64::from(MAX_PART_MIB), size_edit),
                self.quantity(Field::Parts, "20", &parts, 1..=i64::from(part_limit), parts_edit),
                notice(276, "At the part limit, output capture stops. Typed input, screenshots and notes can still be recorded.", true),
            ]
            .spacing(10),
            notice(277, "Typed command capture starts at the next recognized shell-integration prompt.", true),
            (policy.allowed && policy.required)
                .then(|| notice(278, "Session journaling is required by managed policy.", false)),
            policy.max_parts.filter(|_| policy.allowed)
                .map(|cap| notice(279, format!("Managed limit of {cap} rotated log parts."), false)),
            (!policy.allowed).then(|| notice(280, "Journal capture is disabled by policy.", false)),
            (policy.allowed && !policy.summaries_allowed)
                .then(|| notice(281, "Journal AI summaries are disabled by policy.", false)),
        ]
        .spacing(15)
        .width(Length::Fill)
        .into()
    }

    fn checkbox(
        &self,
        field: Field,
        checked: bool,
        edit: Option<fn(bool) -> Edit>,
    ) -> Element<'static, Edit> {
        let id = self.focus[field as usize].clone();
        let action = edit.map(|edit| edit(!checked));
        let toggle = checkbox(checked)
            .label(field.label())
            .text_size(13)
            .on_toggle_maybe(edit);
        accessibility::press(
            keyboard_table::action_with_id(toggle.into(), action.clone(), false, Some(id.clone())),
            field.node(),
            accessibility::checked(Role::CheckBox, field.label(), checked),
            Some(id),
            action,
        )
    }

    fn quantity<'a>(
        &self,
        field: Field,
        placeholder: &'static str,
        value: &str,
        bounds: RangeInclusive<i64>,
        edit: Option<impl Fn(String) -> Edit + Clone + 'a>,
    ) -> Element<'a, Edit> {
        let id = self.focus[field as usize].clone();
        let label = text(field.label()).size(13).width(LABEL_WIDTH);
        let label = if edit.is_some() {
            label
        } else {
            label.style(text::secondary)
        };
        let input = accessibility::spin(
            number_input(
                text_input(placeholder, value)
                    .id(id.clone())
                    .on_input_maybe(edit.clone()),
                value,
                bounds.clone(),
                1,
                edit.clone(),
                INPUT_WIDTH,
            ),
            field.node(),
            field.label(),
            id,
            value,
            bounds,
            edit,
        );
        row![label, input]
            .spacing(10)
            .align_y(Alignment::Center)
            .into()
    }
}

fn notice(id: u64, label: impl Into<String>, secondary: bool) -> Element<'static, Edit> {
    let label = label.into();
    let node = accessibility::named(Role::Label, &label);
    let content = text(label).size(13);
    let content = if secondary {
        content.style(text::secondary)
    } else {
        content
    };
    control(content.into(), NodeId(id), node, None, |_| None)
}

fn bounded(raw: &str, min: u32, max: u32) -> Option<u32> {
    raw.trim()
        .parse::<u32>()
        .ok()
        .filter(|value| (min..=max).contains(value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings_search::test_input;
    use iced::advanced::widget::operation::focusable;
    use iced::advanced::widget::{Operation, operation};
    use iced::keyboard::{Key, key::Named};
    use iced::{Font, Renderer, Size};
    use iced_runtime::{Action, UserInterface, task, user_interface::Cache};

    fn next(interface: &mut UserInterface<'_, Edit, iced::Theme, Renderer>, renderer: &Renderer) {
        test_input::apply(
            interface,
            renderer,
            task::effect(Action::widget(focusable::focus_next())),
        );
    }

    #[test]
    fn keyboard_reaches_enabled_journal_options_and_skips_disabled_options() {
        let mut draft = Draft::new(ConnectionConfig::default());
        let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
        {
            let mut interface = UserInterface::build(
                draft.view(Policy::default()),
                Size::new(820.0, 600.0),
                Cache::default(),
                &mut renderer,
            );
            next(&mut interface, &renderer);
            let messages = test_input::press(
                &mut interface,
                &mut renderer,
                Key::Named(Named::Space),
                None,
            );
            assert!(matches!(messages.as_slice(), [Edit::Auto(true)]));
            // Only the enable switch participates while the journal is off.
            let mut count = operation::map(focusable::count(), |count| {
                assert_eq!(count.total, 1);
            });
            interface.operate(&renderer, &mut count);
            assert!(matches!(count.finish(), operation::Outcome::Some(())));
        }
        draft.update(Edit::Auto(true));
        let mut interface = UserInterface::build(
            draft.view(Policy::default()),
            Size::new(820.0, 600.0),
            Cache::default(),
            &mut renderer,
        );
        next(&mut interface, &renderer);
        next(&mut interface, &renderer);
        assert!(matches!(
            test_input::press(
                &mut interface,
                &mut renderer,
                Key::Named(Named::Space),
                None
            )
            .as_slice(),
            [Edit::Input(true)]
        ));
        next(&mut interface, &renderer);
        assert!(matches!(
            test_input::press(
                &mut interface,
                &mut renderer,
                Key::Named(Named::Space),
                None
            )
            .as_slice(),
            [Edit::Summaries(false)]
        ));
        next(&mut interface, &renderer);
        assert!(
            matches!(test_input::press(&mut interface, &mut renderer, Key::Named(Named::ArrowUp), None).as_slice(), [Edit::Interval(value)] if value == "1")
        );
    }

    #[test]
    fn keyboard_skips_managed_switches_and_respects_the_rotation_limit() {
        let draft = Draft::new(ConnectionConfig::default());
        let policy = Policy {
            required: true,
            summaries_allowed: false,
            max_parts: Some(20),
            ..Policy::default()
        };
        let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
        let mut interface = UserInterface::build(
            draft.view(policy),
            Size::new(820.0, 600.0),
            Cache::default(),
            &mut renderer,
        );
        next(&mut interface, &renderer);
        assert!(matches!(
            test_input::press(
                &mut interface,
                &mut renderer,
                Key::Named(Named::Space),
                None
            )
            .as_slice(),
            [Edit::Input(true)]
        ));
        next(&mut interface, &renderer);
        assert!(
            matches!(test_input::press(&mut interface, &mut renderer, Key::Named(Named::ArrowUp), None).as_slice(), [Edit::PartSize(value)] if value == "26")
        );
        next(&mut interface, &renderer);
        assert!(
            test_input::press(
                &mut interface,
                &mut renderer,
                Key::Named(Named::ArrowUp),
                None
            )
            .is_empty()
        );
        assert!(
            matches!(test_input::press(&mut interface, &mut renderer, Key::Named(Named::ArrowDown), None).as_slice(), [Edit::Parts(value)] if value == "19")
        );
    }

    #[test]
    fn native_journal_actions_respect_effective_policy_and_part_cap() {
        use iced_runtime::accessibility::{
            Action as NativeAction, ActionData, ActionRequest, Dispatch, Snapshot, Toggled, TreeId,
        };

        let mut draft = Draft::new(ConnectionConfig::default());
        draft.update(Edit::Parts("45".into()));
        let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
        let mut probe = |policy, request: Option<ActionRequest>| {
            let mut interface = UserInterface::build(
                draft.view(policy),
                Size::new(820.0, 600.0),
                Cache::default(),
                &mut renderer,
            );
            let matched = request.is_some_and(|request| {
                let mut dispatch = Dispatch::new(request);
                interface.operate(&renderer, &mut dispatch);
                dispatch.finish().0
            });
            let mut messages = Vec::new();
            interface.update(
                &[iced::Event::Window(iced::window::Event::RedrawRequested(
                    std::time::Instant::now(),
                ))],
                iced::mouse::Cursor::Unavailable,
                &mut renderer,
                &mut iced::advanced::clipboard::Null,
                &mut messages,
            );
            let mut snapshot = Snapshot::default();
            interface.operate(&renderer, &mut snapshot);
            (snapshot.finish("Journal", 1.0), matched, messages)
        };
        let action = |field: Field, action, data| ActionRequest {
            target_tree: TreeId::ROOT,
            target_node: NodeId(field.node()),
            action,
            data,
        };
        let get = |tree: &iced_runtime::accessibility::TreeUpdate, field: Field| {
            tree.nodes
                .iter()
                .find(|(id, _)| *id == NodeId(field.node()))
                .unwrap()
                .1
                .clone()
        };

        let managed = Policy {
            required: true,
            summaries_allowed: false,
            max_parts: Some(30),
            ..Policy::default()
        };
        let (tree, matched, messages) = probe(
            managed,
            Some(action(Field::Auto, NativeAction::Click, None)),
        );
        assert!(!matched && messages.is_empty());
        assert_eq!(get(&tree, Field::Auto).toggled(), Some(Toggled::True));
        assert!(get(&tree, Field::Auto).is_disabled());
        assert!(get(&tree, Field::Input).supports_action(NativeAction::Click));
        assert!(get(&tree, Field::Summaries).is_disabled());
        assert!(get(&tree, Field::Interval).is_disabled());
        let parts = get(&tree, Field::Parts);
        assert_eq!(parts.numeric_value(), Some(30.0));
        assert_eq!(parts.max_numeric_value(), Some(30.0));
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Managed limit of 30 rotated log parts."))
        );
        let (_, _, rejected) = probe(
            managed,
            Some(action(
                Field::Parts,
                NativeAction::SetValue,
                Some(ActionData::NumericValue(31.0)),
            )),
        );
        assert!(rejected.is_empty());
        let (_, _, accepted) = probe(
            managed,
            Some(action(Field::Parts, NativeAction::Decrement, None)),
        );
        assert!(matches!(accepted.as_slice(), [Edit::Parts(value)] if value == "29"));

        let denied = Policy {
            allowed: false,
            ..managed
        };
        let (tree, matched, messages) = probe(
            denied,
            Some(action(Field::Input, NativeAction::Click, None)),
        );
        assert!(!matched && messages.is_empty());
        assert_eq!(get(&tree, Field::Auto).toggled(), Some(Toggled::False));
        assert!(get(&tree, Field::Parts).is_disabled());
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Journal capture is disabled by policy."))
        );
        assert_eq!(draft.value().unwrap().max_log_parts, 45);
    }

    #[test]
    fn journal_rotation_editor_keeps_java_sized_values() {
        let mut draft = Draft::new(ConnectionConfig::default());
        draft.update(Edit::PartSize("1000".into()));
        draft.update(Edit::Parts("2147483647".into()));
        let config = draft.value().unwrap();
        assert_eq!(config.max_log_size_mib, 1000);
        assert_eq!(config.max_log_parts, MAX_CONNECTION_JOURNAL_PARTS);
        draft.update(Edit::Parts("2147483648".into()));
        assert!(draft.value().is_err());
        draft.update(Edit::Parts("500".into()));
        draft.update(Edit::PartSize("1001".into()));
        assert!(draft.value().is_err());
    }

    #[test]
    fn disabling_journal_restores_invalid_fields_and_keeps_valid_edits() {
        let mut draft = Draft::new(ConnectionConfig::default());
        draft.update(Edit::Auto(true));
        draft.update(Edit::Interval(String::new()));
        draft.update(Edit::PartSize("50".into()));
        draft.update(Edit::Parts("2147483648".into()));
        assert!(draft.value().is_err());
        draft.update(Edit::Auto(false));
        let config = draft.value().unwrap();
        assert!(!config.auto_start);
        assert_eq!(config.summary_interval_minutes, 0);
        assert_eq!(config.max_log_size_mib, 50);
        assert_eq!(config.max_log_parts, 20);
    }
}
