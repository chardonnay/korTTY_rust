use std::ops::RangeInclusive;

use iced::Element;
use iced::widget::Id;
use iced_runtime::accessibility::{self, Action, ActionData, Node, NodeId, Role, Toggled};

pub(crate) fn named(role: Role, label: &str) -> Node {
    let mut node = Node::new(role);
    node.set_label(label);
    if role == Role::Label {
        // Native adapters also read static text from its value.
        node.set_value(label);
    }
    node
}

pub(crate) fn checked(role: Role, label: &str, checked: bool) -> Node {
    let mut node = named(role, label);
    node.set_toggled(if checked {
        Toggled::True
    } else {
        Toggled::False
    });
    node
}

pub(crate) fn text_value<'a, Message: 'a>(
    content: Element<'a, Message>,
    id: u64,
    label: &str,
    focus: Id,
    value: &str,
    edit: Option<impl Fn(String) -> Message + 'a>,
) -> Element<'a, Message> {
    let mut node = named(Role::TextInput, label);
    node.set_value(value);
    if edit.is_some() {
        node.add_action(Action::Focus);
        node.add_action(Action::SetValue);
    } else {
        node.set_disabled();
    }
    accessibility::control(
        content,
        NodeId(id),
        node,
        Some(focus),
        move |request| match (request.action, request.data) {
            (Action::SetValue, Some(ActionData::Value(value))) => {
                let value = value.chars().filter(|value| !value.is_control()).collect();
                edit.as_ref().map(|edit| edit(value))
            }
            _ => None,
        },
    )
}

pub(crate) fn password<'a, Message: 'a>(
    content: Element<'a, Message>,
    id: u64,
    label: &str,
    focus: Id,
    enabled: bool,
) -> Element<'a, Message> {
    let mut node = named(Role::PasswordInput, label);
    if enabled {
        node.add_action(Action::Focus);
    } else {
        node.set_disabled();
    }
    accessibility::control(content, NodeId(id), node, Some(focus), |_| None)
}

pub(crate) struct SpinRange {
    pub(crate) bounds: RangeInclusive<i64>,
    pub(crate) step: i64,
    pub(crate) allow_empty: bool,
}

impl From<RangeInclusive<i64>> for SpinRange {
    fn from(bounds: RangeInclusive<i64>) -> Self {
        Self {
            bounds,
            step: 1,
            allow_empty: false,
        }
    }
}

impl SpinRange {
    pub(crate) fn optional(bounds: RangeInclusive<i64>) -> Self {
        Self {
            allow_empty: true,
            ..bounds.into()
        }
    }
}

pub(crate) fn spin<'a, Message: 'a>(
    content: Element<'a, Message>,
    id: u64,
    label: &str,
    focus: Id,
    value: &str,
    range: impl Into<SpinRange>,
    edit: Option<impl Fn(String) -> Message + 'a>,
) -> Element<'a, Message> {
    let SpinRange {
        bounds,
        step,
        allow_empty,
    } = range.into();
    let mut node = named(Role::SpinButton, label);
    node.set_min_numeric_value(*bounds.start() as f64);
    node.set_max_numeric_value(*bounds.end() as f64);
    node.set_numeric_value_step(step as f64);
    let current = value
        .parse::<i64>()
        .ok()
        .filter(|value| bounds.contains(value));
    if let Some(value) = current {
        node.set_numeric_value(value as f64);
        // VoiceOver reads numeric steppers as a percentage of their range.
        #[cfg(target_os = "macos")]
        node.set_value(value.to_string());
    } else {
        node.set_value(value);
    }
    if edit.is_some() {
        node.add_action(Action::Focus);
        node.add_action(Action::SetValue);
        if current.is_some_and(|value| value < *bounds.end()) {
            node.add_action(Action::Increment);
        }
        if current.is_some_and(|value| value > *bounds.start()) {
            node.add_action(Action::Decrement);
        }
    } else {
        node.set_disabled();
    }
    accessibility::control(content, NodeId(id), node, Some(focus), move |request| {
        let value = match (request.action, request.data) {
            (Action::Increment, _) => current?.saturating_add(step).min(*bounds.end()),
            (Action::Decrement, _) => current?.saturating_sub(step).max(*bounds.start()),
            (Action::SetValue, Some(ActionData::Value(value)))
                if allow_empty && value.is_empty() =>
            {
                return edit.as_ref().map(|edit| edit(value.into()));
            }
            (Action::SetValue, Some(ActionData::Value(value))) => value.parse().ok()?,
            (Action::SetValue, Some(ActionData::NumericValue(value)))
                if value.fract() == 0.0
                    && value >= *bounds.start() as f64
                    && value <= *bounds.end() as f64 =>
            {
                value as i64
            }
            _ => return None,
        };
        let edit = edit.as_ref()?;
        bounds.contains(&value).then(|| edit(value.to_string()))
    })
}

pub(crate) fn keyboard_press<'a, Message: Clone + 'a>(
    content: Element<'a, Message>,
    id: u64,
    node: Node,
    focus: Id,
    message: Option<Message>,
    accept_enter: bool,
) -> Element<'a, Message> {
    let content = super::keyboard_table::action_with_id(
        content,
        message.clone(),
        accept_enter,
        Some(focus.clone()),
    );
    press(content, id, node, Some(focus), message)
}

pub(crate) fn press<'a, Message: Clone + 'a>(
    content: Element<'a, Message>,
    id: u64,
    node: Node,
    focus: Option<Id>,
    message: Option<Message>,
) -> Element<'a, Message> {
    press_in(content, id, node, focus, message, None)
}

pub(crate) fn press_in<'a, Message: Clone + 'a>(
    content: Element<'a, Message>,
    id: u64,
    mut node: Node,
    focus: Option<Id>,
    message: Option<Message>,
    parent: Option<NodeId>,
) -> Element<'a, Message> {
    if message.is_some() {
        node.add_action(Action::Click);
        if let Some(expanded) = node.is_expanded() {
            node.add_action(if expanded {
                Action::Collapse
            } else {
                Action::Expand
            });
        }
        if focus.is_some() {
            node.add_action(Action::Focus);
        }
    } else {
        node.set_disabled();
    }
    let mut control = accessibility::AccessibleNode::new(NodeId(id), node, focus);
    if let Some(parent) = parent {
        control = control.with_parent(parent);
    }
    control.wrap(content, move |request| {
        if matches!(
            request.action,
            Action::Click | Action::Expand | Action::Collapse
        ) {
            message.clone()
        } else {
            None
        }
    })
}
