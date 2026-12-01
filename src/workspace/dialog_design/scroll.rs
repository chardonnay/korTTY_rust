use iced::advanced::widget::{Id, Operation, operation};
use iced::{Rectangle, Task, Vector};

pub(crate) fn reveal_row<Message>(list: Id, row: Id) -> Task<Message> {
    iced_runtime::task::effect(iced_runtime::Action::widget(Reveal::new(list, Some(row))))
}

pub(crate) fn reveal_row_with_margin<Message>(list: Id, row: Id, margin: f32) -> Task<Message> {
    let mut reveal = Reveal::new(list, Some(row));
    reveal.focus_margin = margin;
    iced_runtime::task::effect(iced_runtime::Action::widget(reveal))
}

pub(crate) fn reveal_row_above_horizontal_scrollbar<Message>(
    list: Id,
    row: Id,
    scrollbar_height: f32,
) -> Task<Message> {
    let mut reveal = Reveal::new(list, Some(row));
    reveal.horizontal_scrollbar_height = scrollbar_height;
    iced_runtime::task::effect(iced_runtime::Action::widget(reveal))
}

pub(crate) fn reveal_nested_row<Message>(list: Id, inner: Id, row: Id) -> Task<Message> {
    let mut reveal = Reveal::new(list, Some(row));
    reveal.inner = Some(inner);
    iced_runtime::task::effect(iced_runtime::Action::widget(reveal))
}

pub(crate) fn reveal_focused<Message>(scope: Id, list: Id) -> Task<Message> {
    iced_runtime::task::effect(iced_runtime::Action::widget(focused_operation(scope, list)))
}

/// Reveal a focused control in a table that can scroll along both axes.
pub(crate) fn reveal_focused_in_table<Message>(scope: Id, list: Id) -> Task<Message> {
    let mut reveal = Reveal::new(list, None);
    reveal.focus_margin = 2.0;
    reveal.both_axes = true;
    reveal.horizontal_scrollbar_height = 12.0;
    iced_runtime::task::effect(iced_runtime::Action::widget(operation::scope(
        scope, reveal,
    )))
}

pub(super) fn focused_operation(scope: Id, list: Id) -> Box<dyn Operation> {
    let mut reveal = Reveal::new(list, None);
    // Scroll offsets are rounded to pixels; keep the focused outline inside the clip.
    reveal.focus_margin = 2.0;
    Box::new(operation::scope(scope, reveal))
}

struct Reveal {
    list: Id,
    row: Option<Id>,
    viewport: Option<(Rectangle, Rectangle, Vector)>,
    row_bounds: Option<Rectangle>,
    inner: Option<Id>,
    inner_translation: Vector,
    horizontal_scrollbar_height: f32,
    focus_margin: f32,
    both_axes: bool,
}

impl Reveal {
    fn new(list: Id, row: Option<Id>) -> Self {
        Self {
            list,
            row,
            viewport: None,
            row_bounds: None,
            inner: None,
            inner_translation: Vector::ZERO,
            horizontal_scrollbar_height: 0.0,
            focus_margin: 0.0,
            both_axes: false,
        }
    }
}

impl Operation for Reveal {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id.is_some() && id == self.row.as_ref() {
            self.row_bounds = Some(bounds);
        }
    }

    fn focusable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        // Search targets may identify a control inside a larger highlighted row.
        if (self.row.is_none() && state.is_focused())
            || (self.row.is_some() && id == self.row.as_ref())
        {
            self.row_bounds = Some(bounds);
        }
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        translation: Vector,
        _state: &mut dyn operation::Scrollable,
    ) {
        if self.inner.is_some() && id == self.inner.as_ref() {
            self.inner_translation = translation;
        }
        if id == Some(&self.list) {
            self.viewport = Some((bounds, content, translation));
        }
    }

    fn finish(&self) -> operation::Outcome<()> {
        let (Some((viewport, content, translation)), Some(mut row)) =
            (self.viewport, self.row_bounds)
        else {
            return operation::Outcome::None;
        };
        // Widget operations report row bounds before the inner scroll offset.
        row.y -= self.inner_translation.y;
        // The horizontal scrollbar overlays the bottom of an overflowing viewport.
        let visible_height = if content.width > viewport.width {
            (viewport.height - self.horizontal_scrollbar_height).max(0.0)
        } else {
            viewport.height
        };
        let margin = self
            .focus_margin
            .min(((visible_height - row.height) / 2.0).max(0.0));
        let top = viewport.y + translation.y;
        let offset = if row.y < top + margin || row.height > visible_height {
            Some(row.y - margin)
        } else if row.y + row.height > top + visible_height - margin {
            Some(row.y + row.height + margin - visible_height)
        } else {
            None
        };
        let horizontal = self
            .both_axes
            .then(|| {
                let width = (viewport.width
                    - if content.height > viewport.height {
                        12.0
                    } else {
                        0.0
                    })
                .max(0.0);
                let margin = self.focus_margin.min(((width - row.width) / 2.0).max(0.0));
                let left = viewport.x + translation.x;
                if row.x < left + margin || row.width > width {
                    Some((row.x - margin - content.x).max(0.0))
                } else if row.x + row.width > left + width - margin {
                    Some((row.x + row.width + margin - width - content.x).max(0.0))
                } else {
                    None
                }
            })
            .flatten();
        if offset.is_none() && horizontal.is_none() {
            return operation::Outcome::None;
        }
        operation::Outcome::Chain(Box::new(operation::scrollable::scroll_to(
            self.list.clone(),
            operation::scrollable::AbsoluteOffset {
                x: horizontal,
                y: offset.map(|offset| (offset - content.y).max(0.0)),
            },
        )))
    }
}
