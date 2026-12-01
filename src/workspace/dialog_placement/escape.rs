//! Dialog key routing that preserves Iced overlay precedence.

use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, overlay, renderer};
use iced::keyboard::{self, Key, Modifiers, key::Named};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector, mouse};

pub(in crate::workspace) fn on_escape<'a, Message: Clone + 'a>(
    content: Element<'a, Message>,
    action: Message,
) -> Element<'a, Message> {
    on_key_press(content, move |key, _| {
        (*key == Key::Named(Named::Escape)).then(|| action.clone())
    })
}

pub(crate) fn on_key_press<'a, Message: 'a>(
    content: Element<'a, Message>,
    action: impl Fn(&Key, Modifiers) -> Option<Message> + 'a,
) -> Element<'a, Message> {
    Element::new(KeyPress {
        content,
        action: move |key: &Key, modifiers| action(key, modifiers).map(KeyAction::Publish),
        after_children: false,
        focus_reveal: None,
    })
}

/// A dialog default action must yield to focused controls and open overlays.
pub(crate) fn on_unhandled_key_press<'a, Message: 'a>(
    content: Element<'a, Message>,
    action: impl Fn(&Key, Modifiers) -> Option<Message> + 'a,
) -> Element<'a, Message> {
    Element::new(KeyPress {
        content,
        action: move |key: &Key, modifiers| action(key, modifiers).map(KeyAction::Publish),
        after_children: true,
        focus_reveal: None,
    })
}

/// Apply focus operations before another key in the same input batch is handled.
pub(crate) fn on_key_operations<'a, Message: 'a>(
    content: Element<'a, Message>,
    focus_reveal: iced_runtime::accessibility::FocusReveal,
    action: impl Fn(&Key, Modifiers) -> Option<Vec<Box<dyn Operation>>> + 'a,
) -> Element<'a, Message> {
    Element::new(KeyPress {
        content,
        action: move |key: &Key, modifiers| action(key, modifiers).map(KeyAction::Operations),
        after_children: false,
        focus_reveal: Some(focus_reveal),
    })
}

enum KeyAction<Message> {
    Publish(Message),
    Operations(Vec<Box<dyn Operation>>),
}

/// Handle a key before or after the focused child control.
/// Iced dispatches to the forwarded overlays before updating the base view.
struct KeyPress<'a, Message, Action> {
    content: Element<'a, Message>,
    action: Action,
    after_children: bool,
    focus_reveal: Option<iced_runtime::accessibility::FocusReveal>,
}

impl<Message, Action: Fn(&Key, Modifiers) -> Option<KeyAction<Message>>>
    Widget<Message, Theme, Renderer> for KeyPress<'_, Message, Action>
{
    fn tag(&self) -> tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.content.as_widget().diff(tree);
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content.as_widget_mut().layout(tree, renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let mut visit = |operation: &mut dyn Operation| {
            self.content
                .as_widget_mut()
                .operate(tree, layout, renderer, operation);
        };
        if let Some(reveal) = &self.focus_reveal {
            reveal.operate(operation, layout.bounds(), &mut visit);
        } else {
            visit(operation);
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if self.after_children {
            self.content.as_widget_mut().update(
                tree, event, layout, cursor, renderer, clipboard, shell, viewport,
            );
        }
        if !shell.is_event_captured()
            && let Event::Keyboard(keyboard::Event::KeyPressed {
                key,
                modifiers,
                repeat,
                ..
            }) = event
            && (!self.after_children || !repeat)
            && let Some(action) = (self.action)(key, *modifiers)
        {
            match action {
                KeyAction::Publish(message) => shell.publish(message),
                KeyAction::Operations(operations) => {
                    for mut operation in operations {
                        loop {
                            self.content.as_widget_mut().operate(
                                tree,
                                layout,
                                renderer,
                                operation.as_mut(),
                            );
                            let iced::advanced::widget::operation::Outcome::Chain(next) =
                                operation.finish()
                            else {
                                break;
                            };
                            operation = next;
                        }
                    }
                    shell.request_redraw();
                }
            }
            shell.capture_event();
            return;
        }
        if !self.after_children {
            self.content.as_widget_mut().update(
                tree, event, layout, cursor, renderer, clipboard, shell, viewport,
            );
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content
            .as_widget()
            .draw(tree, renderer, theme, style, layout, cursor, viewport);
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content
            .as_widget()
            .mouse_interaction(tree, layout, cursor, viewport, renderer)
    }

    fn overlay<'a>(
        &'a mut self,
        tree: &'a mut Tree,
        layout: Layout<'a>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'a, Message, Theme, Renderer>> {
        self.content
            .as_widget_mut()
            .overlay(tree, layout, renderer, viewport, translation)
    }
}
