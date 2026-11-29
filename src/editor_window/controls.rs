//! Keep Editor control state when Find moves across the responsive toolbar.

use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, overlay, renderer};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector, mouse, widget};

use super::Message;

pub(super) struct Controls<'a> {
    keys: Vec<&'static str>,
    column: widget::Column<'a, Message>,
}

impl<'a> Controls<'a> {
    pub(super) fn new() -> Self {
        Self {
            keys: Vec::new(),
            column: widget::Column::new(),
        }
    }

    pub(super) fn push(
        mut self,
        key: &'static str,
        child: impl Into<Element<'a, Message>>,
    ) -> Self {
        let child = child.into();
        if child.as_widget().size_hint().is_void() {
            return self;
        }
        self.keys.push(key);
        self.column = self.column.push(child);
        self
    }

    pub(super) fn spacing(mut self, spacing: f32) -> Self {
        self.column = self.column.spacing(spacing);
        self
    }

    pub(super) fn view(self) -> Element<'a, Message> {
        Element::new(self)
    }
}

struct Keys(Vec<&'static str>);

impl Widget<Message, Theme, Renderer> for Controls<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Keys>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Keys(self.keys.clone()))
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(
            &self.column as &dyn Widget<Message, Theme, Renderer>,
        )]
    }

    fn diff(&self, tree: &mut Tree) {
        let keys = &mut tree.state.downcast_mut::<Keys>().0;
        let column = &mut tree.children[0];
        if *keys != self.keys {
            // There are at most five controls. Match by identity, including moves
            // between the beginning and end, rather than only insertions/removals.
            let mut old: Vec<_> = std::mem::take(&mut column.children)
                .into_iter()
                .map(Some)
                .collect();
            let mut fresh: Vec<_> = self.column.children().into_iter().map(Some).collect();
            column.children = self
                .keys
                .iter()
                .enumerate()
                .map(|(index, key)| {
                    keys.iter()
                        .position(|old_key| old_key == key)
                        .and_then(|index| old[index].take())
                        .unwrap_or_else(|| fresh[index].take().expect("new control state"))
                })
                .collect();
            keys.clone_from(&self.keys);
        }
        self.column.diff(column);
    }

    fn size(&self) -> Size<Length> {
        self.column.size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.column.size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.column.layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.column
            .operate(&mut tree.children[0], layout, renderer, operation);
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
        self.column.update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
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
        self.column.draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.column
            .mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn overlay<'a>(
        &'a mut self,
        tree: &'a mut Tree,
        layout: Layout<'a>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'a, Message, Theme, Renderer>> {
        self.column.overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}
