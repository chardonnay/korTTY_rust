use std::ops::RangeInclusive;

use iced::widget::{Id, checkbox, column, container, row, rule, space, text, text_input};
use iced::{Alignment, Element, Padding};
use iced_runtime::accessibility::Role;

use crate::connection_store::WindowGeometry;
use crate::workspace::dialog_design::{self, accessibility, keyboard_table, number_input};

const LABEL_WIDTH: f32 = 94.0;
const GEOMETRY_CUSTOM: &str = "Use specific window geometry for this connection";
const GEOMETRY_MAXIMIZED: &str = "Open window maximized";

#[derive(Clone, Debug)]
pub enum Edit {
    Custom(bool),
    Value(Field, String),
    Maximized(bool),
}

#[derive(Clone, Copy, Debug)]
pub enum Field {
    Width,
    Height,
    X,
    Y,
}

impl Field {
    fn label(self) -> &'static str {
        match self {
            Self::Width => "Width",
            Self::Height => "Height",
            Self::X => "X position",
            Self::Y => "Y position",
        }
    }

    fn bounds(self) -> RangeInclusive<u16> {
        match self {
            Self::Width => WindowGeometry::WIDTH,
            Self::Height => WindowGeometry::HEIGHT,
            Self::X => WindowGeometry::X,
            Self::Y => WindowGeometry::Y,
        }
    }
}

pub(super) struct Draft {
    custom: bool,
    fields: [String; 4],
    maximized: bool,
    custom_id: Id,
    field_ids: [Id; 4],
    maximized_id: Id,
}

impl Draft {
    pub(super) fn new(saved: Option<WindowGeometry>) -> Self {
        let value = saved.unwrap_or_default();
        Self {
            custom: saved.is_some(),
            fields: [value.width, value.height, value.x, value.y].map(|value| value.to_string()),
            maximized: value.maximized,
            custom_id: Id::unique(),
            field_ids: std::array::from_fn(|_| Id::unique()),
            maximized_id: Id::unique(),
        }
    }

    pub(super) fn update(&mut self, edit: Edit) -> bool {
        match edit {
            Edit::Custom(custom) if custom != self.custom => self.custom = custom,
            Edit::Value(field, value)
                if self.custom
                    && value.len() <= 4
                    && value.bytes().all(|byte| byte.is_ascii_digit())
                    && self.fields[field as usize] != value =>
            {
                self.fields[field as usize] = value;
            }
            Edit::Maximized(value) if self.custom && self.maximized != value => {
                self.maximized = value;
            }
            _ => return false,
        }
        true
    }

    pub(super) fn value(&self) -> Result<Option<WindowGeometry>, String> {
        if !self.custom {
            return Ok(None);
        }
        let field = |field: Field| {
            let bounds = field.bounds();
            self.fields[field as usize]
                .parse::<u16>()
                .ok()
                .filter(|value| bounds.contains(value))
                .ok_or_else(|| {
                    format!(
                        "{} must be between {} and {}.",
                        field.label(),
                        bounds.start(),
                        bounds.end()
                    )
                })
        };
        Ok(Some(WindowGeometry {
            width: field(Field::Width)?,
            height: field(Field::Height)?,
            x: field(Field::X)?,
            y: field(Field::Y)?,
            maximized: self.maximized,
        }))
    }

    pub(super) fn view(&self, primer_light: bool) -> Element<'_, Edit> {
        let custom_edit = Some(Edit::Custom(!self.custom));
        let custom = checkbox(self.custom)
            .label(GEOMETRY_CUSTOM)
            .text_size(13)
            .style(dialog_design::form_checkbox)
            .on_toggle(Edit::Custom);
        let custom = accessibility::press(
            keyboard_table::action_with_id(
                custom.into(),
                custom_edit.clone(),
                false,
                Some(self.custom_id.clone()),
            ),
            1,
            accessibility::checked(Role::CheckBox, GEOMETRY_CUSTOM, self.custom),
            Some(self.custom_id.clone()),
            custom_edit,
        );
        let maximize = self.custom.then_some(Edit::Maximized(!self.maximized));
        let maximized = checkbox(self.maximized)
            .label(GEOMETRY_MAXIMIZED)
            .text_size(13)
            .style(dialog_design::form_checkbox)
            .on_toggle_maybe(self.custom.then_some(Edit::Maximized));
        let maximized = accessibility::press(
            keyboard_table::action_with_id(
                maximized.into(),
                maximize.clone(),
                false,
                Some(self.maximized_id.clone()),
            ),
            6,
            accessibility::checked(Role::CheckBox, GEOMETRY_MAXIMIZED, self.maximized),
            Some(self.maximized_id.clone()),
            maximize,
        );
        column![
            custom,
            text(
                "These settings apply when the connection opens in a separate terminal window.\nGlobal window settings apply when this option is off."
            )
            .size(11)
            .style(text::secondary),
            rule::horizontal(1),
            container(column![
            row![
                text("Window size:").size(13).width(LABEL_WIDTH),
                self.stepper(Field::Width, "Width:", ""),
                self.stepper(Field::Height, "Height:", "px"),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .wrap(),
            row![
                text("Window position:").size(13).width(LABEL_WIDTH),
                self.stepper(Field::X, "X:", ""),
                self.stepper(Field::Y, "Y:", "px"),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .wrap(),
            row![
                space::horizontal().width(LABEL_WIDTH),
                maximized,
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .wrap(),
            ].spacing(10)).padding(Padding { top: if primer_light { 22.0 } else { 10.0 }, ..Padding::new(10.0) }),
        ]
        .spacing(if primer_light { 18 } else { 15 })
        .into()
    }

    fn stepper(&self, field: Field, label: &'static str, unit: &'static str) -> Element<'_, Edit> {
        let value = &self.fields[field as usize];
        let bounds = field.bounds();
        let bounds = i64::from(*bounds.start())..=i64::from(*bounds.end());
        let edit = self
            .custom
            .then_some(move |value| Edit::Value(field, value));
        let id = self.field_ids[field as usize].clone();
        let input = number_input(
            text_input(field.label(), value)
                .id(id.clone())
                .on_input_maybe(edit),
            value,
            bounds.clone(),
            1,
            edit,
            74.0,
        );
        let input = accessibility::spin(
            input,
            2 + field as u64,
            field.label(),
            id,
            value,
            bounds,
            edit,
        );
        row![
            text(label).size(13),
            input,
            (!unit.is_empty()).then(|| text(unit).size(13)),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_geometry_semantics_follow_enabled_state_focus_and_bounds() {
        use iced::advanced::clipboard;
        use iced::advanced::widget::operation::focusable;
        use iced::{Event, Font, Renderer, Size, mouse, window};
        use iced_runtime::accessibility::{
            Action, ActionData, ActionRequest, Dispatch, NodeId, Snapshot, Toggled, TreeId,
        };
        use iced_runtime::{UserInterface, user_interface::Cache};

        let mut draft = Draft::new(None);
        let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
        let request = |action, id, data| ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node: NodeId(id),
            data,
        };
        let snapshot = |ui: &mut UserInterface<'_, Edit, iced::Theme, Renderer>,
                        renderer: &Renderer| {
            let mut probe = Snapshot::default();
            ui.operate(renderer, &mut probe);
            probe.finish("Edit connection", 1.0)
        };
        let size = Size::new(650.0, 350.0);
        let mut ui = UserInterface::build(draft.view(true), size, Cache::default(), &mut renderer);
        let initial = snapshot(&mut ui, &renderer);
        let node = |id, tree: &iced_runtime::accessibility::TreeUpdate| {
            tree.nodes
                .iter()
                .find(|(node, _)| *node == NodeId(id))
                .unwrap()
                .1
                .clone()
        };
        assert_eq!(node(1, &initial).toggled(), Some(Toggled::False));
        assert_eq!(node(2, &initial).role(), Role::SpinButton);
        assert_eq!(node(2, &initial).label(), Some("Width"));
        assert!(node(2, &initial).is_disabled());
        assert!(node(6, &initial).is_disabled());
        let mut stale_request = Dispatch::new(request(Action::Increment, 2, None));
        ui.operate(&renderer, &mut stale_request);
        assert_eq!(stale_request.finish(), (false, None));

        let mut click = Dispatch::new(request(Action::Click, 1, None));
        ui.operate(&renderer, &mut click);
        assert_eq!(click.finish(), (true, None));
        let deliver = |ui: &mut UserInterface<'_, Edit, iced::Theme, Renderer>,
                       renderer: &mut Renderer| {
            let mut messages = Vec::new();
            ui.update(
                &[Event::Window(window::Event::RedrawRequested(
                    std::time::Instant::now(),
                ))],
                mouse::Cursor::Unavailable,
                renderer,
                &mut clipboard::Null,
                &mut messages,
            );
            messages
        };
        let edit = deliver(&mut ui, &mut renderer);
        assert!(matches!(edit.as_slice(), [Edit::Custom(true)]));
        let cache = ui.into_cache();
        assert!(draft.update(edit.into_iter().next().unwrap()));
        let mut ui = UserInterface::build(draft.view(true), size, cache, &mut renderer);
        let mut focus = Dispatch::new(request(Action::Focus, 2, None));
        ui.operate(&renderer, &mut focus);
        let (matched, widget) = focus.finish();
        assert!(matched);
        ui.operate(&renderer, &mut focusable::focus(widget.unwrap()));
        let enabled = snapshot(&mut ui, &renderer);
        assert_eq!(enabled.focus, NodeId(2));
        assert_eq!(node(1, &enabled).toggled(), Some(Toggled::True));
        assert!(!node(2, &enabled).is_disabled());
        assert_eq!(node(2, &enabled).numeric_value(), Some(1200.0));
        #[cfg(target_os = "macos")]
        assert_eq!(node(2, &enabled).value(), Some("1200"));
        for (value, valid) in [(399.0, false), (1250.0, true)] {
            let mut set = Dispatch::new(request(
                Action::SetValue,
                2,
                Some(ActionData::NumericValue(value)),
            ));
            ui.operate(&renderer, &mut set);
            let messages = deliver(&mut ui, &mut renderer);
            if valid {
                assert!(
                    matches!(messages.as_slice(), [Edit::Value(Field::Width, value)] if value == "1250")
                );
            } else {
                assert!(messages.is_empty());
            }
        }
    }

    #[test]
    fn keyboard_steps_geometry_within_bounds_and_preserves_the_disabled_draft() {
        use iced::advanced::widget::operation::focusable;
        use iced::keyboard::{Key, key::Named};
        use iced::{Font, Renderer, Size};
        use iced_runtime::{Action, UserInterface, task, user_interface::Cache};

        use crate::settings_search::test_input;

        let mut draft = Draft::new(Some(WindowGeometry {
            width: 4000,
            height: 300,
            maximized: true,
            ..WindowGeometry::default()
        }));
        let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
        {
            let mut interface = UserInterface::build(
                draft.view(false),
                Size::new(720.0, 300.0),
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
            let press = |interface: &mut _, renderer: &mut _, key| {
                test_input::press(interface, renderer, Key::Named(key), None)
            };
            assert!(press(&mut interface, &mut renderer, Named::ArrowUp).is_empty());
            assert!(matches!(
                press(&mut interface, &mut renderer, Named::ArrowDown).as_slice(),
                [Edit::Value(Field::Width, width)] if width == "3999"
            ));
            test_input::apply(
                &mut interface,
                &renderer,
                task::effect(Action::widget(focusable::focus_next())),
            );
            assert!(press(&mut interface, &mut renderer, Named::ArrowDown).is_empty());
        }
        assert!(draft.update(Edit::Custom(false)));
        assert!(!draft.update(Edit::Value(Field::Width, "500".into())));
        assert!(!draft.update(Edit::Maximized(false)));
        assert_eq!(draft.value().unwrap(), None);
        assert!(draft.update(Edit::Custom(true)));
        let geometry = draft.value().unwrap().unwrap();
        assert_eq!(geometry.width, 4000);
        assert!(geometry.maximized);
    }
}
