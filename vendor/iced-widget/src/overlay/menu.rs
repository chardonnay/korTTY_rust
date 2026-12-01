//! Build and show dropdown menus.
use crate::core::alignment;
use crate::core::border::{self, Border};
use crate::core::keyboard::{self, Key, Modifiers, key::Named};
use crate::core::layout::{self, Layout};
use crate::core::mouse;
use crate::core::overlay;
use crate::core::renderer;
use crate::core::text::{self, Text};
use crate::core::touch;
use crate::core::widget::operation::{self, Operation, scrollable::AbsoluteOffset};
use crate::core::widget::tree::{self, Tree};
use crate::core::widget::Id;
use crate::core::window;
use crate::core::{
    Background, Clipboard, Color, Event, Length, Padding, Pixels, Point,
    Rectangle, Shadow, Size, Theme, Vector,
};
use crate::core::{Element, Shell, Widget};
use crate::scrollable::{self, Scrollable};
use iced_runtime::accessibility::{
    AccessibleNode, Action, MENU_OPTION_ROLE, Node, NodeId, Role,
};
use std::cell::Cell;

/// A list of selectable options.
pub struct Menu<
    'a,
    'b,
    T,
    Message,
    Theme = crate::Theme,
    Renderer = crate::Renderer,
> where
    Theme: Catalog,
    Renderer: text::Renderer,
    'b: 'a,
{
    state: &'a mut State,
    options: &'a [T],
    hovered_option: &'a mut Option<usize>,
    on_selected: Box<dyn FnMut(T) -> Message + 'a>,
    option_enabled: fn(&T) -> bool,
    on_option_hovered: Option<&'a dyn Fn(T) -> Message>,
    keyboard: Option<Keyboard<'a, Message>>,
    accessibility: Option<Accessibility>,
    width: f32,
    padding: Padding,
    text_size: Option<Pixels>,
    text_line_height: text::LineHeight,
    text_shaping: text::Shaping,
    font: Option<Renderer::Font>,
    class: &'a <Theme as Catalog>::Class<'b>,
}

impl<'a, 'b, T, Message, Theme, Renderer>
    Menu<'a, 'b, T, Message, Theme, Renderer>
where
    T: ToString + Clone,
    Message: 'a,
    Theme: Catalog + 'a,
    Renderer: text::Renderer + 'a,
    'b: 'a,
{
    /// Creates a new [`Menu`] with the given [`State`], a list of options,
    /// the message to produced when an option is selected, and its [`Style`].
    pub fn new(
        state: &'a mut State,
        options: &'a [T],
        hovered_option: &'a mut Option<usize>,
        on_selected: impl FnMut(T) -> Message + 'a,
        on_option_hovered: Option<&'a dyn Fn(T) -> Message>,
        class: &'a <Theme as Catalog>::Class<'b>,
    ) -> Self {
        Menu {
            state,
            options,
            hovered_option,
            on_selected: Box::new(on_selected),
            option_enabled: |_| true,
            on_option_hovered,
            keyboard: None,
            accessibility: None,
            width: 0.0,
            padding: Padding::ZERO,
            text_size: None,
            text_line_height: text::LineHeight::default(),
            text_shaping: text::Shaping::default(),
            font: None,
            class,
        }
    }

    /// Sets which options can be selected. Disabled options remain visible.
    pub fn option_enabled(mut self, enabled: fn(&T) -> bool) -> Self {
        self.option_enabled = enabled;
        self
    }

    pub(crate) fn keyboard_navigation(
        mut self,
        is_open: &'a Cell<bool>,
        on_close: impl Fn() -> Option<Message> + 'a,
    ) -> Self {
        self.keyboard = Some(Keyboard { is_open, on_close: Box::new(on_close) });
        self
    }

    pub(crate) fn accessibility(
        mut self, parent: NodeId, popup: NodeId, first: NodeId, selected: Option<usize>,
    ) -> Self {
        self.accessibility = Some(Accessibility { parent, popup, first, selected });
        self
    }

    /// Sets the width of the [`Menu`].
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Sets the [`Padding`] of the [`Menu`].
    pub fn padding<P: Into<Padding>>(mut self, padding: P) -> Self {
        self.padding = padding.into();
        self
    }

    /// Sets the text size of the [`Menu`].
    pub fn text_size(mut self, text_size: impl Into<Pixels>) -> Self {
        self.text_size = Some(text_size.into());
        self
    }

    /// Sets the text [`text::LineHeight`] of the [`Menu`].
    pub fn text_line_height(
        mut self,
        line_height: impl Into<text::LineHeight>,
    ) -> Self {
        self.text_line_height = line_height.into();
        self
    }

    /// Sets the [`text::Shaping`] strategy of the [`Menu`].
    pub fn text_shaping(mut self, shaping: text::Shaping) -> Self {
        self.text_shaping = shaping;
        self
    }

    /// Sets the font of the [`Menu`].
    pub fn font(mut self, font: impl Into<Renderer::Font>) -> Self {
        self.font = Some(font.into());
        self
    }

    /// Turns the [`Menu`] into an overlay [`Element`] at the given target
    /// position.
    ///
    /// The `target_height` will be used to display the menu either on top
    /// of the target or under it, depending on the screen position and the
    /// dimensions of the [`Menu`].
    pub fn overlay(
        self,
        position: Point,
        viewport: Rectangle,
        target_height: f32,
        menu_height: Length,
    ) -> overlay::Element<'a, Message, Theme, Renderer> {
        overlay::Element::new(Box::new(Overlay::new(
            position,
            viewport,
            self,
            target_height,
            menu_height,
        )))
    }
}

/// The local state of a [`Menu`].
#[derive(Debug)]
pub struct State {
    tree: Tree,
    reveal_option: Cell<Option<usize>>,
    accessible_options: Vec<AccessibleNode>,
}

impl State {
    /// Creates a new [`State`] for a [`Menu`].
    pub fn new() -> Self {
        Self {
            tree: Tree::empty(),
            reveal_option: Cell::default(),
            accessible_options: Vec::new(),
        }
    }

    pub(crate) fn reveal(&self, index: Option<usize>) {
        self.reveal_option.set(index);
    }

    pub(crate) fn clear_accessible_options(&mut self) {
        self.accessible_options.clear();
    }
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

struct Overlay<'a, 'b, Message, Theme, Renderer>
where
    Theme: Catalog,
    Renderer: text::Renderer,
{
    position: Point,
    viewport: Rectangle,
    tree: &'a mut Tree,
    list: Scrollable<'a, Message, Theme, Renderer>,
    reveal_option: &'a Cell<Option<usize>>,
    option_count: usize,
    width: f32,
    target_height: f32,
    class: &'a <Theme as Catalog>::Class<'b>,
}

impl<'a, 'b, Message, Theme, Renderer> Overlay<'a, 'b, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: Catalog + scrollable::Catalog + 'a,
    Renderer: text::Renderer + 'a,
    'b: 'a,
{
    pub fn new<T>(
        position: Point,
        viewport: Rectangle,
        menu: Menu<'a, 'b, T, Message, Theme, Renderer>,
        target_height: f32,
        menu_height: Length,
    ) -> Self
    where
        T: Clone + ToString,
    {
        let Menu {
            state,
            options,
            hovered_option,
            on_selected,
            option_enabled,
            on_option_hovered,
            keyboard,
            accessibility,
            width,
            padding,
            font,
            text_size,
            text_line_height,
            text_shaping,
            class,
        } = menu;

        let list = Scrollable::new(List {
            options,
            hovered_option,
            on_selected,
            option_enabled,
            on_option_hovered,
            keyboard,
            accessibility,
            accessible_options: &mut state.accessible_options,
            reveal_option: &state.reveal_option,
            font,
            text_size,
            text_line_height,
            text_shaping,
            padding,
            class,
        })
        .height(menu_height);

        state.tree.diff(&list as &dyn Widget<_, _, _>);

        Self {
            position,
            viewport,
            tree: &mut state.tree,
            list,
            reveal_option: &state.reveal_option,
            option_count: options.len(),
            width,
            target_height,
            class,
        }
    }

    fn reveal_pending(&mut self, layout: Layout<'_>, renderer: &Renderer) {
        if let Some(index) = self.reveal_option.take() {
            self.list.operate(
                self.tree,
                layout,
                renderer,
                &mut RevealOption { index, count: self.option_count },
            );
        }
    }
}

struct RevealOption {
    index: usize,
    count: usize,
}

impl Operation for RevealOption {
    fn traverse(&mut self, _operate: &mut dyn FnMut(&mut dyn Operation)) {}

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        viewport: Rectangle,
        content: Rectangle,
        translation: Vector,
        state: &mut dyn operation::Scrollable,
    ) {
        if content.height > viewport.height {
            let row_height = content.height / self.count as f32;
            let top = self.index as f32 * row_height;
            let min = (top + row_height - viewport.height).min(top);
            state.scroll_to(AbsoluteOffset {
                x: None,
                y: Some(translation.y.clamp(min, top).max(0.0)),
            });
        }
    }
}

impl<'a, 'b, Message, Theme, Renderer> crate::core::Overlay<Message, Theme, Renderer>
    for Overlay<'a, 'b, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: Catalog + 'a,
    Renderer: text::Renderer + 'a,
    'b: 'a,
{
    fn operate(
        &mut self,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.list.operate(self.tree, layout, renderer, operation);
    }

    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        let space_below =
            bounds.height - (self.position.y + self.target_height);
        let space_above = self.position.y;

        let limits = layout::Limits::new(
            Size::ZERO,
            Size::new(
                bounds.width - self.position.x,
                if space_below > space_above {
                    space_below
                } else {
                    space_above
                },
            ),
        )
        .width(self.width);

        let node = self.list.layout(self.tree, renderer, &limits);
        let size = node.size();

        let node = node.move_to(if space_below > space_above {
            self.position + Vector::new(0.0, self.target_height)
        } else {
            self.position - Vector::new(0.0, size.height)
        });
        self.reveal_pending(Layout::new(&node), renderer);
        node
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        let bounds = layout.bounds();

        self.list.update(
            self.tree, event, layout, cursor, renderer, clipboard, shell,
            &bounds,
        );
        self.reveal_pending(layout, renderer);
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.list.mouse_interaction(
            self.tree,
            layout,
            cursor,
            &self.viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        defaults: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        let bounds = layout.bounds();

        let style = Catalog::style(theme, self.class);

        renderer.fill_quad(
            renderer::Quad {
                bounds,
                border: style.border,
                shadow: style.shadow,
                ..renderer::Quad::default()
            },
            style.background,
        );

        self.list.draw(
            self.tree, renderer, theme, defaults, layout, cursor, &bounds,
        );
    }
}

struct Keyboard<'a, Message> {
    is_open: &'a Cell<bool>,
    on_close: Box<dyn Fn() -> Option<Message> + 'a>,
}

struct Accessibility {
    parent: NodeId,
    popup: NodeId,
    first: NodeId,
    selected: Option<usize>,
}

struct List<'a, 'b, T, Message, Theme, Renderer>
where
    Theme: Catalog,
    Renderer: text::Renderer,
{
    options: &'a [T],
    hovered_option: &'a mut Option<usize>,
    on_selected: Box<dyn FnMut(T) -> Message + 'a>,
    option_enabled: fn(&T) -> bool,
    on_option_hovered: Option<&'a dyn Fn(T) -> Message>,
    keyboard: Option<Keyboard<'a, Message>>,
    accessibility: Option<Accessibility>,
    accessible_options: &'a mut Vec<AccessibleNode>,
    reveal_option: &'a Cell<Option<usize>>,
    padding: Padding,
    text_size: Option<Pixels>,
    text_line_height: text::LineHeight,
    text_shaping: text::Shaping,
    font: Option<Renderer::Font>,
    class: &'a <Theme as Catalog>::Class<'b>,
}

struct ListState {
    is_hovered: Option<bool>,
}

impl<T, Message, Theme, Renderer> List<'_, '_, T, Message, Theme, Renderer>
where
    T: Clone,
    Theme: Catalog,
    Renderer: text::Renderer,
{
    fn key_pressed(
        &mut self,
        key: &Key,
        modifiers: Modifiers,
        repeat: bool,
        shell: &mut Shell<'_, Message>,
    ) -> bool {
        let Some(keyboard) = &self.keyboard else {
            return false;
        };
        if !keyboard.is_open.get() {
            return false;
        }
        let escape = *key == Key::Named(Named::Escape);
        let tab = *key == Key::Named(Named::Tab)
            && (modifiers.is_empty() || modifiers == Modifiers::SHIFT);
        if escape || tab {
            keyboard.is_open.set(false);
            if let Some(message) = (keyboard.on_close)() {
                shell.publish(message);
            }
            shell.request_redraw();
            return escape;
        }
        if !modifiers.is_empty() {
            return false;
        }
        let enabled = |&index: &usize| (self.option_enabled)(&self.options[index]);
        let mut all = 0..self.options.len();
        let index = match key {
            Key::Named(Named::ArrowDown) => {
                let start = self.hovered_option.map_or(0, |index| index + 1);
                (start..all.end).find(enabled).or_else(|| all.find(enabled))
            }
            Key::Named(Named::ArrowUp) => {
                let end = self.hovered_option.unwrap_or(all.end);
                (0..end).rev().find(enabled).or_else(|| all.rev().find(enabled))
            }
            Key::Named(Named::Home) => all.find(enabled),
            Key::Named(Named::End) => all.rev().find(enabled),
            Key::Named(Named::Enter | Named::Space) => {
                if !repeat
                    && let Some(option) = self.hovered_option.and_then(|index| self.options.get(index))
                    && (self.option_enabled)(option)
                {
                    shell.publish((self.on_selected)(option.clone()));
                }
                shell.request_redraw();
                return true;
            }
            _ => return false,
        };
        *self.hovered_option = index;
        self.reveal_option.set(index);
        shell.request_redraw();
        true
    }

    fn option_height(&self, renderer: &Renderer) -> f32 {
        let size = self.text_size.unwrap_or_else(|| renderer.default_size());
        f32::from(iced_tiny_skia::font_scale::line_height(self.text_line_height, size))
            + self.padding.y()
    }
}

impl<T, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for List<'_, '_, T, Message, Theme, Renderer>
where
    T: Clone + ToString,
    Theme: Catalog,
    Renderer: text::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<ListState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(ListState { is_hovered: None })
    }

    fn operate(
        &mut self,
        _tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let Some(accessibility) = &self.accessibility else {
            self.accessible_options.clear();
            return;
        };
        let bounds = layout.bounds();
        let height = self.option_height(renderer);
        AccessibleNode::new(accessibility.popup, Node::new(Role::MenuListPopup), None)
            .with_parent(accessibility.parent)
            .operate(operation, bounds);
        self.accessible_options.truncate(self.options.len());
        for (index, option) in self.options.iter().enumerate() {
            let mut node = Node::new(MENU_OPTION_ROLE);
            node.set_label(option.to_string());
            node.set_selected(accessibility.selected == Some(index));
            if (self.option_enabled)(option) {
                node.add_action(Action::Click);
                node.add_action(Action::Focus);
            } else {
                node.set_disabled();
            }
            let node = AccessibleNode::new(NodeId(accessibility.first.0 + index as u64), node, None)
                .with_parent(accessibility.popup);
            match self.accessible_options.get_mut(index) {
                Some(existing) => existing.update(node),
                None => self.accessible_options.push(node),
            }
            self.accessible_options[index].operate(operation, Rectangle {
                x: bounds.x,
                y: bounds.y + height * index as f32,
                width: bounds.width,
                height,
            });
        }
    }

    fn size(&self) -> Size<Length> {
        Size {
            width: Length::Fill,
            height: Length::Shrink,
        }
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        use std::f32;

        let text_size =
            self.text_size.unwrap_or_else(|| renderer.default_size());

        let text_line_height = iced_tiny_skia::font_scale::line_height(self.text_line_height, text_size);

        let size = {
            let intrinsic = Size::new(
                0.0,
                (f32::from(text_line_height) + self.padding.y())
                    * self.options.len() as f32,
            );

            limits.resolve(Length::Fill, Length::Shrink, intrinsic)
        };

        layout::Node::new(size)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        if matches!(event, Event::Window(window::Event::RedrawRequested(_)))
            && self.accessibility.is_some()
            && let Some((index, request)) = self.accessible_options
                .iter_mut().enumerate().find_map(|(index, node)| node.take_action().map(|request| (index, request)))
            && let Some(option) = self.options.get(index)
            && (self.option_enabled)(option)
        {
            match request.action {
                Action::Click => shell.publish((self.on_selected)(option.clone())),
                Action::Focus => {
                    *self.hovered_option = Some(index);
                    self.reveal_option.set(Some(index));
                }
                _ => {}
            }
            shell.request_redraw();
            shell.capture_event();
        }
        match event {
            Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, repeat, .. }) => {
                if self.key_pressed(key, *modifiers, *repeat, shell) {
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(position) = cursor.position_in(layout.bounds())
                    && let Some(index) = if self.keyboard.is_some() {
                        Some((position.y / self.option_height(renderer)) as usize)
                    } else {
                        *self.hovered_option
                    }
                    && let Some(option) = self.options.get(index)
                {
                    if (self.option_enabled)(option) {
                        shell.publish((self.on_selected)(option.clone()));
                    }
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(cursor_position) =
                    cursor.position_in(layout.bounds())
                {
                    let text_size = self
                        .text_size
                        .unwrap_or_else(|| renderer.default_size());

                    let option_height =
                        f32::from(iced_tiny_skia::font_scale::line_height(self.text_line_height, text_size))
                            + self.padding.y();

                    let new_hovered_option =
                        (cursor_position.y / option_height) as usize;

                    if *self.hovered_option != Some(new_hovered_option)
                        && let Some(option) =
                            self.options.get(new_hovered_option)
                    {
                        if (self.option_enabled)(option)
                            && let Some(on_option_hovered) = self.on_option_hovered
                        {
                            shell.publish(on_option_hovered(option.clone()));
                        }

                        shell.request_redraw();
                    }

                    *self.hovered_option = Some(new_hovered_option);
                }
            }
            Event::Touch(touch::Event::FingerPressed { .. }) => {
                if let Some(cursor_position) =
                    cursor.position_in(layout.bounds())
                {
                    let text_size = self
                        .text_size
                        .unwrap_or_else(|| renderer.default_size());

                    let option_height =
                        f32::from(iced_tiny_skia::font_scale::line_height(self.text_line_height, text_size))
                            + self.padding.y();

                    *self.hovered_option =
                        Some((cursor_position.y / option_height) as usize);

                    if let Some(index) = *self.hovered_option
                        && let Some(option) = self.options.get(index)
                    {
                        if (self.option_enabled)(option) {
                            shell.publish((self.on_selected)(option.clone()));
                        }
                        shell.capture_event();
                    }
                }
            }
            _ => {}
        }

        let state = tree.state.downcast_mut::<ListState>();

        if let Event::Window(window::Event::RedrawRequested(_now)) = event {
            state.is_hovered = Some(cursor.is_over(layout.bounds()));
        } else if state.is_hovered.is_some_and(|is_hovered| {
            is_hovered != cursor.is_over(layout.bounds())
        }) {
            shell.request_redraw();
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        let is_mouse_over = cursor.is_over(layout.bounds());

        if is_mouse_over
            && self
                .hovered_option
                .and_then(|index| self.options.get(index))
                .is_none_or(self.option_enabled)
        {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let style = Catalog::style(theme, self.class);
        let bounds = layout.bounds();

        let text_size =
            self.text_size.unwrap_or_else(|| renderer.default_size());
        let option_height =
            f32::from(iced_tiny_skia::font_scale::line_height(self.text_line_height, text_size))
                + self.padding.y();

        let offset = viewport.y - bounds.y;
        let start = (offset / option_height) as usize;
        let end = ((offset + viewport.height) / option_height).ceil() as usize;

        let visible_options = &self.options[start..end.min(self.options.len())];

        for (i, option) in visible_options.iter().enumerate() {
            let i = start + i;
            let enabled = (self.option_enabled)(option);
            let is_selected = enabled && *self.hovered_option == Some(i);

            let bounds = Rectangle {
                x: bounds.x,
                y: bounds.y + (option_height * i as f32),
                width: bounds.width,
                height: option_height,
            };

            if is_selected {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle {
                            x: bounds.x + style.border.width,
                            width: bounds.width - style.border.width * 2.0,
                            ..bounds
                        },
                        border: border::rounded(style.border.radius),
                        ..renderer::Quad::default()
                    },
                    style.selected_background,
                );
            }

            renderer.fill_text(
                Text {
                    content: option.to_string(),
                    bounds: Size::new(f32::INFINITY, bounds.height),
                    size: text_size,
                    line_height: self.text_line_height,
                    font: self.font.unwrap_or_else(|| renderer.default_font()),
                    align_x: text::Alignment::Default,
                    align_y: alignment::Vertical::Center,
                    shaping: self.text_shaping,
                    wrapping: text::Wrapping::default(),
                },
                Point::new(bounds.x + self.padding.left, bounds.center_y()),
                if !enabled {
                    style.text_color.scale_alpha(0.5)
                } else if is_selected {
                    style.selected_text_color
                } else {
                    style.text_color
                },
                *viewport,
            );
        }
    }
}

impl<'a, 'b, T, Message, Theme, Renderer>
    From<List<'a, 'b, T, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    T: ToString + Clone,
    Message: 'a,
    Theme: 'a + Catalog,
    Renderer: 'a + text::Renderer,
    'b: 'a,
{
    fn from(list: List<'a, 'b, T, Message, Theme, Renderer>) -> Self {
        Element::new(list)
    }
}

/// The appearance of a [`Menu`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The [`Background`] of the menu.
    pub background: Background,
    /// The [`Border`] of the menu.
    pub border: Border,
    /// The text [`Color`] of the menu.
    pub text_color: Color,
    /// The text [`Color`] of a selected option in the menu.
    pub selected_text_color: Color,
    /// The background [`Color`] of a selected option in the menu.
    pub selected_background: Background,
    /// The [`Shadow`] of the menu.
    pub shadow: Shadow,
}

/// The theme catalog of a [`Menu`].
pub trait Catalog: scrollable::Catalog {
    /// The item class of the [`Catalog`].
    type Class<'a>;

    /// The default class produced by the [`Catalog`].
    fn default<'a>() -> <Self as Catalog>::Class<'a>;

    /// The default class for the scrollable of the [`Menu`].
    fn default_scrollable<'a>() -> <Self as scrollable::Catalog>::Class<'a> {
        <Self as scrollable::Catalog>::default()
    }

    /// The [`Style`] of a class with the given status.
    fn style(&self, class: &<Self as Catalog>::Class<'_>) -> Style;
}

/// A styling function for a [`Menu`].
pub type StyleFn<'a, Theme> = Box<dyn Fn(&Theme) -> Style + 'a>;

impl Catalog for Theme {
    type Class<'a> = StyleFn<'a, Self>;

    fn default<'a>() -> StyleFn<'a, Self> {
        Box::new(default)
    }

    fn style(&self, class: &StyleFn<'_, Self>) -> Style {
        class(self)
    }
}

/// The default style of the list of a [`Menu`].
pub fn default(theme: &Theme) -> Style {
    let palette = theme.extended_palette();

    Style {
        background: palette.background.weak.color.into(),
        border: Border {
            width: 1.0,
            radius: 0.0.into(),
            color: palette.background.strong.color,
        },
        text_color: palette.background.weak.text,
        selected_text_color: palette.primary.strong.text,
        selected_background: palette.primary.strong.color.into(),
        shadow: Shadow::default(),
    }
}
