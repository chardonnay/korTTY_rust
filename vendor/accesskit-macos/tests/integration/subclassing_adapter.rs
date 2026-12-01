// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

use std::{
    cell::RefCell,
    ffi::c_void,
    panic::{self, AssertUnwindSafe},
    rc::Rc,
};

use accesskit::{
    Action, ActionHandler, ActionRequest, ActivationHandler, Node, NodeId, Role, TreeId, TreeInfo,
    TreeUpdate,
};
use accesskit_macos::SubclassingAdapter;
use objc2::rc::Id;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{msg_send, msg_send_id};
use objc2_app_kit::NSView;
use objc2_foundation::{NSArray, NSObject, NSPoint, NSRange, NSString};

use crate::harness::{Test, tests};
use crate::util::*;

pub const TESTS: &[Test] = tests![
    the_view_is_subclassed,
    querying_the_view_requests_the_tree,
    dropping_restores_the_view_class,
    dropping_releases_the_handlers,
    a_view_can_get_a_new_adapter,
    observers_can_be_removed_after_dropping,
    an_observed_view_can_get_a_new_adapter,
    a_view_observed_before_the_adapter_is_rejected,
    nested_outline_rows_support_native_multiple_selection,
];

fn adapter_for(view: &NSView) -> (SubclassingAdapter, Rc<HandlerEvents>) {
    let events = Rc::new(HandlerEvents::default());
    let adapter = unsafe {
        SubclassingAdapter::new(
            view as *const NSView as *mut c_void,
            NoTree(Rc::clone(&events)),
            NoActions,
        )
    };
    (adapter, events)
}

fn query_accessibility(view: &NSView) {
    let _: *mut NSArray<NSObject> = unsafe { msg_send![view, accessibilityChildren] };
    let _: *mut AnyObject = unsafe { msg_send![view, accessibilityFocusedUIElement] };
    let superclass: &AnyClass = unsafe { msg_send![view, superclass] };
    assert_eq!(superclass.name(), "NSResponder");
}

// The adapter can only hit test a view that is in a window, but the
// fallback doesn't need one.
fn query_accessibility_without_adapter(view: &NSView) {
    query_accessibility(view);
    let _: *mut AnyObject = unsafe { msg_send![view, accessibilityHitTest: NSPoint::new(0., 0.)] };
}

struct Observation {
    observer: Id<NSObject>,
    key_path: Id<NSString>,
}

// AppKit observes the first responder this way.
fn observe(view: &NSView) -> Observation {
    let observer = NSObject::new();
    let key_path = NSString::from_str("nextResponder");
    let no_context: *mut c_void = std::ptr::null_mut();
    let _: () = unsafe {
        msg_send![view, addObserver: &*observer, forKeyPath: &*key_path, options: 0usize, context: no_context]
    };
    Observation { observer, key_path }
}

fn stop_observing(view: &NSView, observation: Observation) {
    let _: () = unsafe {
        msg_send![view, removeObserver: &*observation.observer, forKeyPath: &*observation.key_path]
    };
}

fn the_view_is_subclassed() {
    let view = new_view();
    let (_adapter, _) = adapter_for(&view);
    assert_eq!(class_name(&view), "AccessKitSubclassOfNSView");
}

fn querying_the_view_requests_the_tree() {
    let view = new_view();
    let (_adapter, events) = adapter_for(&view);
    assert!(!events.tree_requested.get());
    query_accessibility(&view);
    assert!(events.tree_requested.get());
}

fn dropping_restores_the_view_class() {
    let view = new_view();
    let (adapter, _) = adapter_for(&view);
    drop(adapter);
    assert_eq!(class_name(&view), "NSView");
    query_accessibility_without_adapter(&view);
}

fn dropping_releases_the_handlers() {
    let view = new_view();
    let (adapter, events) = adapter_for(&view);
    drop(adapter);
    assert!(events.dropped.get());
}

fn a_view_can_get_a_new_adapter() {
    let view = new_view();
    drop(adapter_for(&view));
    let (adapter, events) = adapter_for(&view);
    assert_eq!(class_name(&view), "AccessKitSubclassOfNSView");
    query_accessibility(&view);
    assert!(events.tree_requested.get());
    drop(adapter);
    assert_eq!(class_name(&view), "NSView");
}

fn observers_can_be_removed_after_dropping() {
    let view = new_view();
    let (adapter, events) = adapter_for(&view);
    let observation = observe(&view);
    assert_eq!(
        class_name(&view),
        "NSKVONotifying_AccessKitSubclassOfNSView"
    );

    drop(adapter);
    assert!(events.dropped.get());
    assert_eq!(
        class_name(&view),
        "NSKVONotifying_AccessKitSubclassOfNSView"
    );
    query_accessibility_without_adapter(&view);

    stop_observing(&view, observation);
    assert_eq!(class_name(&view), "AccessKitSubclassOfNSView");
    query_accessibility_without_adapter(&view);
}

fn an_observed_view_can_get_a_new_adapter() {
    let view = new_view();
    let (adapter, _) = adapter_for(&view);
    let observation = observe(&view);
    drop(adapter);

    let (adapter, events) = adapter_for(&view);
    assert_eq!(
        class_name(&view),
        "NSKVONotifying_AccessKitSubclassOfNSView"
    );
    query_accessibility(&view);
    assert!(events.tree_requested.get());
    drop(adapter);
    assert!(events.dropped.get());

    stop_observing(&view, observation);
    let (adapter, events) = adapter_for(&view);
    assert_eq!(class_name(&view), "AccessKitSubclassOfNSView");
    query_accessibility(&view);
    assert!(events.tree_requested.get());
    drop(adapter);
    assert_eq!(class_name(&view), "NSView");
}

fn a_view_observed_before_the_adapter_is_rejected() {
    let view = new_view();
    let observation = observe(&view);
    let result = panic::catch_unwind(AssertUnwindSafe(|| adapter_for(&view)));
    assert!(result.is_err());
    assert_eq!(class_name(&view), "NSKVONotifying_NSView");

    stop_observing(&view, observation);
    assert_eq!(class_name(&view), "NSView");
    query_accessibility_without_adapter(&view);
}

struct Outline;

impl ActivationHandler for Outline {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        let mut outline = Node::new(Role::Tree);
        outline.set_multiselectable();
        outline.set_column_count(1);
        outline.set_children(vec![NodeId(2), NodeId(5)]);

        let mut group = Node::new(Role::TreeItem);
        group.set_expanded(true);
        group.set_children(vec![NodeId(3), NodeId(4)]);

        let choice = |selected| {
            let mut row = Node::new(Role::TreeItem);
            row.set_selected(selected);
            row.add_action(Action::Click);
            row
        };
        let mut collapsed = Node::new(Role::TreeItem);
        collapsed.set_expanded(false);
        collapsed.set_children(vec![NodeId(6)]);
        let mut selected = choice(true);
        selected.set_children(vec![NodeId(7)]);
        let mut cell = Node::new(Role::Cell);
        cell.set_label("Alpha target");

        Some(TreeUpdate {
            nodes: vec![
                (NodeId(1), outline),
                (NodeId(2), group),
                (NodeId(3), selected),
                (NodeId(4), choice(false)),
                (NodeId(5), collapsed),
                (NodeId(6), choice(false)),
                (NodeId(7), cell),
            ],
            tree: Some(TreeInfo::new(NodeId(1))),
            tree_id: TreeId::ROOT,
            focus: NodeId(1),
        })
    }
}

struct RecordActions(Rc<RefCell<Vec<ActionRequest>>>);

impl ActionHandler for RecordActions {
    fn do_action(&mut self, request: ActionRequest) {
        self.0.borrow_mut().push(request);
    }
}

fn nested_outline_rows_support_native_multiple_selection() {
    let view = new_view();
    let actions = Rc::new(RefCell::new(Vec::new()));
    let _adapter = unsafe {
        SubclassingAdapter::new(
            &*view as *const NSView as *mut c_void,
            Outline,
            RecordActions(Rc::clone(&actions)),
        )
    };
    let roots: Id<NSArray<NSObject>> = unsafe { msg_send_id![&*view, accessibilityChildren] };
    let outline = roots.first().unwrap();
    let rows: Id<NSArray<NSObject>> = unsafe { msg_send_id![outline, accessibilityRows] };
    assert_eq!(rows.len(), 4);
    let children: Id<NSArray<NSObject>> = unsafe { msg_send_id![outline, accessibilityChildren] };
    assert_eq!(children.len(), rows.len());
    let group = rows.first().unwrap();
    let first = rows.get(1).unwrap();
    let parent: Id<NSObject> = unsafe { msg_send_id![first, accessibilityParent] };
    assert!(std::ptr::eq(&*parent, outline));
    let disclosed_by: Id<NSObject> = unsafe { msg_send_id![first, accessibilityDisclosedByRow] };
    assert!(std::ptr::eq(&*disclosed_by, group));
    let index: isize = unsafe { msg_send![first, accessibilityIndex] };
    let level: isize = unsafe { msg_send![first, accessibilityDisclosureLevel] };
    assert_eq!((index, level), (1, 1));
    let columns: Id<NSArray<NSObject>> = unsafe { msg_send_id![outline, accessibilityColumns] };
    assert_eq!(columns.len(), 1);
    let column = columns.first().unwrap();
    let column_rows: Id<NSArray<NSObject>> = unsafe { msg_send_id![column, accessibilityRows] };
    assert_eq!(column_rows.len(), 1);
    let cell: Id<NSObject> =
        unsafe { msg_send_id![outline, accessibilityCellForColumn: 0isize, row: 1isize] };
    assert!(std::ptr::eq(column_rows.first().unwrap(), &*cell));
    let row_range: NSRange = unsafe { msg_send![&*cell, accessibilityRowIndexRange] };
    let column_range: NSRange = unsafe { msg_send![&*cell, accessibilityColumnIndexRange] };
    assert_eq!(row_range, NSRange::new(1, 1));
    assert_eq!(column_range, NSRange::new(0, 1));
    let absent: Option<Id<NSObject>> =
        unsafe { msg_send_id![outline, accessibilityCellForColumn: 1isize, row: 1isize] };
    assert!(absent.is_none());
    let selected: Id<NSArray<NSObject>> =
        unsafe { msg_send_id![outline, accessibilitySelectedRows] };
    assert_eq!(selected.len(), 1);
    assert!(std::ptr::eq(
        selected.first().unwrap(),
        rows.get(1).unwrap()
    ));

    let send = |selection: Vec<Id<NSObject>>| {
        let selection = NSArray::from_vec(selection);
        let _: () = unsafe { msg_send![outline, setAccessibilitySelectedRows: &*selection] };
        std::mem::take(&mut *actions.borrow_mut())
    };
    assert!(send(vec![NSObject::new()]).is_empty());
    let changes = send(vec![rows.get_retained(2).unwrap()]);
    assert_eq!(
        changes
            .iter()
            .map(|event| (event.target_node, event.action))
            .collect::<Vec<_>>(),
        [(NodeId(3), Action::Click), (NodeId(4), Action::Click)]
    );
}
