//! Accessible semantics supplied by widgets and consumed by a native adapter.

pub use accesskit::*;

use std::{collections::{HashMap, HashSet}, sync::Arc};

use crate::core::widget::{Id, Operation, Tree, operation, tree};
use crate::core::{
    Clipboard, Element, Event, Layout, Length, Rectangle, Shell, Size, Vector, Widget, layout,
    mouse, overlay, renderer, window,
};

const ROOT: NodeId = NodeId(0);

/// Role for an option in a pop-up menu.
///
/// The macOS adapter exposes MenuItem labels as titles, as AppKit does.
/// It exposes MenuListOption labels only as values.
pub const MENU_OPTION_ROLE: Role = if cfg!(target_os = "macos") {
    Role::MenuItem
} else {
    Role::MenuListOption
};

/// The dialog operation that reveals a focused control in its viewport.
#[derive(Clone)]
pub struct FocusReveal(Arc<dyn Fn() -> Box<dyn Operation> + Send + Sync>);

impl FocusReveal {
    /// Register an operation factory for native focus requests to this subtree.
    pub fn new(reveal: impl Fn() -> Box<dyn Operation> + Send + Sync + 'static) -> Self {
        Self(Arc::new(reveal))
    }

    /// Visit the subtree with its current reveal operation available to native focus.
    pub fn operate(
        &self,
        operation: &mut dyn Operation,
        bounds: Rectangle,
        visit: &mut dyn FnMut(&mut dyn Operation),
    ) {
        operation.custom(None, bounds, &mut self.clone());
        operation.traverse(visit);
    }
}

/// Focus a widget and run the reveal operation defined by its enclosing dialog.
pub struct NativeFocus {
    target: Id,
    next_scope: Option<FocusReveal>,
    scope: Option<FocusReveal>,
    reveal: Option<FocusReveal>,
}

impl NativeFocus {
    /// Create the operation for an accepted native focus request.
    pub fn new(target: Id) -> Self {
        Self {
            target,
            next_scope: None,
            scope: None,
            reveal: None,
        }
    }
}

impl Operation for NativeFocus {
    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
        let previous = self.scope.clone();
        if let Some(scope) = self.next_scope.take() {
            self.scope = Some(scope);
        }
        visit(self);
        self.scope = previous;
    }

    fn focusable(&mut self, id: Option<&Id>, _: Rectangle, state: &mut dyn operation::Focusable) {
        if id == Some(&self.target) {
            state.focus();
            self.reveal.clone_from(&self.scope);
        } else {
            state.unfocus();
        }
    }

    fn custom(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn std::any::Any) {
        if let Some(scope) = state.downcast_ref::<FocusReveal>() {
            self.next_scope = Some(scope.clone());
        }
    }

    fn finish(&self) -> operation::Outcome<()> {
        self.reveal.as_ref().map_or(operation::Outcome::None, |reveal| {
            operation::Outcome::Chain((reveal.0)())
        })
    }
}

/// Attach a named native control to the same widget that renders and handles it.
///
/// Identifiers are stable and unique within a window. The optional widget ID
/// links the node's keyboard focus to Iced. Actions produce ordinary messages
/// so that element mappings and application validation continue to apply.
pub fn control<'a, Message: 'a, Theme: 'a, Renderer: renderer::Renderer + 'a>(
    content: Element<'a, Message, Theme, Renderer>,
    id: NodeId,
    node: Node,
    focus: Option<Id>,
    action: impl Fn(ActionRequest) -> Option<Message> + 'a,
) -> Element<'a, Message, Theme, Renderer> {
    AccessibleNode::new(id, node, focus).wrap(content, action)
}

struct Control<'a, Message, Theme, Renderer, OnAction> {
    content: Element<'a, Message, Theme, Renderer>,
    semantics: AccessibleNode,
    action: OnAction,
}

/// Persistent state for a semantic node implemented by a widget or overlay.
#[derive(Clone, Debug)]
pub struct AccessibleNode {
    id: NodeId,
    node: Node,
    focus: Option<Id>,
    parent: Option<NodeId>,
    focus_on_open: bool,
    pending: Option<ActionRequest>,
}

impl AccessibleNode {
    /// Create a node with an optional link to an Iced focusable widget.
    pub fn new(id: NodeId, node: Node, focus: Option<Id>) -> Self {
        Self { id, node, focus, parent: None, focus_on_open: false, pending: None }
    }

    /// Put this node under a semantic parent in the same window.
    pub fn with_parent(mut self, parent: NodeId) -> Self {
        self.parent = Some(parent);
        self
    }

    /// Focus the linked widget when assistive technology opens its popup.
    pub fn with_focus_on_open(mut self, focus_on_open: bool) -> Self {
        self.focus_on_open = focus_on_open;
        self
    }

    /// Attach this node's semantics and action handler to an existing widget.
    pub fn wrap<'a, Message: 'a, Theme: 'a, Renderer: renderer::Renderer + 'a>(
        self,
        content: Element<'a, Message, Theme, Renderer>,
        action: impl Fn(ActionRequest) -> Option<Message> + 'a,
    ) -> Element<'a, Message, Theme, Renderer> {
        Element::new(Control { content, semantics: self, action })
    }

    /// Refresh the semantics while preserving an action for the same live node.
    pub fn update(&mut self, mut node: Self) {
        if self.id == node.id && self.parent == node.parent && self.node.label() == node.node.label() {
            node.pending = self.pending.take();
        }
        *self = node;
    }

    /// Publish this node to the current widget operation.
    pub fn operate(&mut self, operation: &mut dyn Operation, bounds: Rectangle) {
        let focus = self.focus.clone();
        operation.custom(focus.as_ref(), bounds, self);
    }

    /// Take a request while its action remains supported by the live node.
    pub fn take_action(&mut self) -> Option<ActionRequest> {
        self.pending.take().filter(|request| {
            !self.node.is_disabled() && self.node.supports_action(request.action)
        })
    }
}

impl<Message, Theme, Renderer, OnAction> Widget<Message, Theme, Renderer>
    for Control<'_, Message, Theme, Renderer, OnAction>
where
    Renderer: renderer::Renderer,
    OnAction: Fn(ActionRequest) -> Option<Message>,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<AccessibleNode>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(self.semantics.clone())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.children[0].diff(&self.content);
        tree.state.downcast_mut::<AccessibleNode>().update(self.semantics.clone());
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
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        tree.state.downcast_mut::<AccessibleNode>().operate(operation, layout.bounds());
        self.content
            .as_widget_mut()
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
        if matches!(event, Event::Window(window::Event::RedrawRequested(_)))
            && let Some(request) = tree.state.downcast_mut::<AccessibleNode>().take_action()
            && let Some(message) = (self.action)(request)
        {
            shell.publish(message);
        }
        self.content.as_widget_mut().update(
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
        self.content.as_widget().draw(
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
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn overlay<'a>(
        &'a mut self,
        tree: &'a mut Tree,
        layout: Layout<'a>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'a, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

/// Collects semantic controls and keyboard focus from one live widget tree.
#[derive(Default)]
pub struct Snapshot {
    nodes: Vec<SnapshotNode>,
    focused: Option<Id>,
    offset: Vector,
    clip: Option<Rectangle>,
    scroll: Option<(Vector, Rectangle)>,
}

struct SnapshotNode {
    id: NodeId,
    node: Node,
    widget: Option<Id>,
    parent: Option<NodeId>,
}

impl Snapshot {
    /// Converts the current window into an AccessKit tree update.
    pub fn finish(self, title: &str, scale: f64) -> TreeUpdate {
        let mut window = Node::new(Role::Window);
        window.set_label(title);
        window.set_transform(Affine::scale(scale));
        let ids: HashSet<_> = self.nodes.iter().map(|entry| entry.id).collect();
        let mut children: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
        for entry in &self.nodes {
            let parent = entry.parent.filter(|id| *id != entry.id && ids.contains(id)).unwrap_or(ROOT);
            children.entry(parent).or_default().push(entry.id);
        }
        window.set_children(children.remove(&ROOT).unwrap_or_default());
        let focus = self
            .focused
            .as_ref()
            .and_then(|focused| {
                self.nodes
                    .iter()
                    .find(|entry| entry.widget.as_ref() == Some(focused))
            })
            .map_or(ROOT, |entry| entry.id);
        let mut nodes = vec![(ROOT, window)];
        nodes.extend(self.nodes.into_iter().map(|mut entry| {
            if let Some(children) = children.remove(&entry.id) {
                entry.node.set_children(children);
            }
            if entry.node.active_descendant().is_some_and(|id| !ids.contains(&id)) {
                entry.node.clear_active_descendant();
            }
            (entry.id, entry.node)
        }));
        TreeUpdate {
            nodes,
            tree: Some(TreeInfo::new(ROOT)),
            tree_id: TreeId::ROOT,
            focus,
        }
    }
}

impl Operation for Snapshot {
    fn traverse(&mut self, traverse: &mut dyn FnMut(&mut dyn Operation)) {
        let previous = (self.offset, self.clip);
        if let Some((translation, clip)) = self.scroll.take() {
            self.offset = self.offset + translation;
            self.clip = Some(clip);
        }
        traverse(self);
        (self.offset, self.clip) = previous;
    }

    fn scrollable(
        &mut self,
        _: Option<&Id>,
        mut bounds: Rectangle,
        _: Rectangle,
        translation: Vector,
        _: &mut dyn operation::Scrollable,
    ) {
        bounds.x -= self.offset.x;
        bounds.y -= self.offset.y;
        self.scroll = Some((
            translation,
            self.clip.map_or(bounds, |clip| {
                bounds.intersection(&clip).unwrap_or_default()
            }),
        ));
    }

    fn focusable(&mut self, id: Option<&Id>, _: Rectangle, state: &mut dyn operation::Focusable) {
        if state.is_focused() {
            self.focused = id.cloned();
        }
    }

    fn custom(&mut self, _: Option<&Id>, mut bounds: Rectangle, state: &mut dyn std::any::Any) {
        let Some(state) = state.downcast_ref::<AccessibleNode>() else {
            return;
        };
        if state.id == ROOT || self.nodes.iter().any(|entry| entry.id == state.id) {
            return;
        }
        bounds.x -= self.offset.x;
        bounds.y -= self.offset.y;
        let mut node = state.node.clone();
        // Keep clipped controls in the tree with explicit empty bounds so
        // native consumers can distinguish them from unmeasured nodes.
        let bounds = self
            .clip
            .map_or(Some(bounds), |clip| bounds.intersection(&clip))
            .unwrap_or_default();
        node.set_bounds(Rect::new(
            f64::from(bounds.x),
            f64::from(bounds.y),
            f64::from(bounds.x + bounds.width),
            f64::from(bounds.y + bounds.height),
        ));
        self.nodes.push(SnapshotNode { id: state.id, node, widget: state.focus.clone(), parent: state.parent });
    }
}

/// Withdraw native controls while another window owns the input.
pub struct Suppress<'a>(pub &'a mut dyn Operation);

impl Operation for Suppress<'_> {
    fn traverse(&mut self, traverse: &mut dyn FnMut(&mut dyn Operation)) {
        self.0
            .traverse(&mut |operation| traverse(&mut Suppress(operation)));
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        self.0.container(id, bounds);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        translation: Vector,
        state: &mut dyn operation::Scrollable,
    ) {
        self.0.scrollable(id, bounds, content, translation, state);
    }

    fn focusable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        self.0.focusable(id, bounds, state);
    }

    fn text_input(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        state: &mut dyn operation::TextInput,
    ) {
        self.0.text_input(id, bounds, state);
    }

    fn text(&mut self, id: Option<&Id>, bounds: Rectangle, text: &str) {
        self.0.text(id, bounds, text);
    }

    fn custom(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn std::any::Any) {
        if !state.is::<AccessibleNode>() {
            self.0.custom(id, bounds, state);
        }
    }
}

/// Matches a native request against the live widget, including its enabled state.
pub struct Dispatch {
    request: ActionRequest,
    matched: bool,
    focus: Option<Id>,
}

impl Dispatch {
    /// Create an operation for a request delivered by an assistive technology.
    pub fn new(request: ActionRequest) -> Self {
        Self {
            request,
            matched: false,
            focus: None,
        }
    }

    /// Indicate whether to redraw and which widget should receive keyboard focus.
    pub fn finish(self) -> (bool, Option<Id>) {
        (self.matched, self.focus)
    }
}

impl Operation for Dispatch {
    fn traverse(&mut self, traverse: &mut dyn FnMut(&mut dyn Operation)) {
        if !self.matched {
            traverse(self);
        }
    }

    fn custom(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn std::any::Any) {
        let Some(state) = state.downcast_mut::<AccessibleNode>() else {
            return;
        };
        if self.matched
            || self.request.target_tree != TreeId::ROOT
            || state.id != self.request.target_node
            || state.node.is_disabled()
            || !state.node.supports_action(self.request.action)
        {
            return;
        }
        self.matched = true;
        if self.request.action == Action::Focus && state.focus.is_some() {
            self.focus.clone_from(&state.focus);
        } else {
            if state.focus_on_open && matches!(self.request.action, Action::Click | Action::Expand) {
                self.focus.clone_from(&state.focus);
            }
            state.pending = Some(self.request.clone());
        }
    }
}
