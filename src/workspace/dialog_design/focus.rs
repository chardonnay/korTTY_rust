//! Keyboard focus that stays inside one dialog and wraps at both ends.

use iced::advanced::widget::operation::{Operation, Outcome, focusable, scope};
use iced::widget::Id;
use iced::{Element, Task};

pub(crate) fn cycle<Message>(root: Id, backwards: bool) -> Task<Message> {
    iced_runtime::task::effect(iced_runtime::Action::widget(cycle_operation(
        root, backwards,
    )))
}

/// Move and reveal focus before later keys in the same native event batch.
pub(crate) fn on_tab_cycle<'a, Message: 'a>(
    content: Element<'a, Message>,
    root: Id,
    page: Id,
    viewport: Id,
) -> Element<'a, Message> {
    use iced::keyboard::{Key, Modifiers, key::Named};

    let reveal = {
        let page = page.clone();
        let viewport = viewport.clone();
        iced_runtime::accessibility::FocusReveal::new(move || {
            super::scroll::focused_operation(page.clone(), viewport.clone())
        })
    };
    super::on_key_operations(content, reveal, move |key, modifiers| {
        (*key == Key::Named(Named::Tab) && (modifiers - Modifiers::SHIFT).is_empty()).then(|| {
            vec![
                cycle_operation(root.clone(), modifiers.shift()),
                super::scroll::focused_operation(page.clone(), viewport.clone()),
            ]
        })
    })
}

pub(crate) fn reveal_native_focus<'a, Message: 'a>(
    content: Element<'a, Message>,
    scope: Id,
    viewport: Id,
) -> Element<'a, Message> {
    let reveal = iced_runtime::accessibility::FocusReveal::new(move || {
        super::scroll::focused_operation(scope.clone(), viewport.clone())
    });
    super::on_key_operations(content, reveal, |_, _| None)
}

fn cycle_operation(root: Id, backwards: bool) -> Box<dyn Operation> {
    struct FocusAt {
        target: Option<usize>,
        current: usize,
    }
    impl Operation for FocusAt {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }

        fn focusable(
            &mut self,
            _id: Option<&Id>,
            _bounds: iced::Rectangle,
            state: &mut dyn focusable::Focusable,
        ) {
            if self.target == Some(self.current) {
                state.focus();
            } else {
                state.unfocus();
            }
            self.current += 1;
        }
    }
    struct FocusCycle {
        total: usize,
        focused: Option<usize>,
        backwards: bool,
    }
    impl Operation for FocusCycle {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }

        fn focusable(
            &mut self,
            _id: Option<&Id>,
            _bounds: iced::Rectangle,
            state: &mut dyn focusable::Focusable,
        ) {
            if state.is_focused() {
                self.focused = Some(self.total);
            }
            self.total += 1;
        }

        fn finish(&self) -> Outcome<()> {
            let target = (self.total > 0).then(|| match (self.focused, self.backwards) {
                (Some(0) | None, true) => self.total - 1,
                (Some(index), true) => index - 1,
                (Some(index), false) => (index + 1) % self.total,
                (None, false) => 0,
            });
            Outcome::Chain(Box::new(FocusAt { target, current: 0 }))
        }
    }
    Box::new(scope(
        root,
        FocusCycle {
            total: 0,
            focused: None,
            backwards,
        },
    ))
}

/// Restore a completed action's focus only while its one-use intent is valid and focus is vacant.
/// This deliberately preserves the user's current scroll position.
pub(crate) fn restore_if_vacant<Message>(
    root: Id,
    target: Id,
    valid: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> Task<Message> {
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    struct Restore {
        target: Id,
        valid: Arc<AtomicBool>,
        present: bool,
        occupied: bool,
    }
    impl Operation for Restore {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }
        fn focusable(
            &mut self,
            id: Option<&Id>,
            _: iced::Rectangle,
            state: &mut dyn focusable::Focusable,
        ) {
            self.present |= id == Some(&self.target);
            self.occupied |= state.is_focused();
        }
        fn finish(&self) -> Outcome<()> {
            if self.valid.swap(false, Ordering::AcqRel) && self.present && !self.occupied {
                Outcome::Chain(Box::new(focusable::focus(self.target.clone())))
            } else {
                Outcome::None
            }
        }
    }
    iced_runtime::task::effect(iced_runtime::Action::widget(scope(
        root,
        Restore {
            target,
            valid,
            present: false,
            occupied: false,
        },
    )))
}

/// Transfer a current search intent and reveal its target in one widget operation.
pub(crate) fn transfer_from<Message>(
    root: Id,
    source: Id,
    target: Id,
    valid: std::sync::Arc<std::sync::atomic::AtomicBool>,
    content: Id,
    viewport: Id,
) -> Task<Message> {
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    struct Transfer {
        source: Id,
        target: Id,
        valid: Arc<AtomicBool>,
        content: Id,
        viewport: Id,
        present: bool,
        source_focused: bool,
        another_focused: bool,
    }
    struct Apply {
        target: Id,
        content: Id,
        viewport: Id,
    }
    impl Operation for Apply {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }
        fn focusable(
            &mut self,
            id: Option<&Id>,
            _: iced::Rectangle,
            state: &mut dyn focusable::Focusable,
        ) {
            if id == Some(&self.target) {
                state.focus();
            } else {
                state.unfocus();
            }
        }
        fn finish(&self) -> Outcome<()> {
            Outcome::Chain(super::scroll::focused_operation(
                self.content.clone(),
                self.viewport.clone(),
            ))
        }
    }
    impl Operation for Transfer {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }
        fn focusable(
            &mut self,
            id: Option<&Id>,
            _: iced::Rectangle,
            state: &mut dyn focusable::Focusable,
        ) {
            self.present |= id == Some(&self.target);
            if state.is_focused() {
                self.source_focused |= id == Some(&self.source);
                self.another_focused |= id != Some(&self.source);
            }
        }
        fn finish(&self) -> Outcome<()> {
            if self.valid.swap(false, Ordering::AcqRel)
                && self.present
                && self.source_focused
                && !self.another_focused
            {
                Outcome::Chain(Box::new(Apply {
                    target: self.target.clone(),
                    content: self.content.clone(),
                    viewport: self.viewport.clone(),
                }))
            } else {
                Outcome::None
            }
        }
    }
    iced_runtime::task::effect(iced_runtime::Action::widget(scope(
        root,
        Transfer {
            source,
            target,
            valid,
            content,
            viewport,
            present: false,
            source_focused: false,
            another_focused: false,
        },
    )))
}
