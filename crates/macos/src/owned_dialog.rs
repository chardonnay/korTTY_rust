use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSView, NSWindow, NSWindowOrderingMode};
use objc2_foundation::{MainThreadMarker, NSPoint};
use raw_window_handle::{RawWindowHandle, WindowHandle};

/// Shows the dialog in its current owner order, keeping below-owner opens out of focus.
pub fn show_owned_dialog(
    handle: WindowHandle<'_>,
    owner: Option<isize>,
    above_owner: bool,
    center_on_owner: bool,
) {
    let Some(main) = MainThreadMarker::new() else {
        return;
    };
    let Some(dialog) = window(handle, main) else {
        return;
    };
    if let Some(number) = owner {
        let app = NSApplication::sharedApplication(main);
        // SAFETY: AppKit resolves the number to a retained window in this application.
        if let Some(owner) = unsafe { app.windowWithWindowNumber(number) } {
            if center_on_owner {
                center_over_owner(&dialog, &owner);
            }
            attach(&dialog, &owner);
        }
    }
    dialog.makeKeyAndOrderFront(None);
    if !above_owner && let Some(parent) = order(&dialog, false) {
        parent.makeKeyAndOrderFront(None);
    }
}

fn center_over_owner(dialog: &NSWindow, owner: &NSWindow) {
    let Some(screen) = owner.screen() else {
        return;
    };
    let area = screen.visibleFrame();
    let parent = owner.frame();
    let mut child = dialog.frame();
    child.size.width = child.size.width.min(area.size.width);
    child.size.height = child.size.height.min(area.size.height);
    let centered = |origin: f64, available: f64, owner_origin: f64, owner_size: f64, size: f64| {
        let last = (origin + available - size).max(origin);
        (owner_origin + (owner_size - size) / 2.0).clamp(origin, last)
    };
    child.origin = NSPoint::new(
        centered(
            area.origin.x,
            area.size.width,
            parent.origin.x,
            parent.size.width,
            child.size.width,
        ),
        centered(
            area.origin.y,
            area.size.height,
            parent.origin.y,
            parent.size.height,
            child.size.height,
        ),
    );
    dialog.setFrame_display(child, false);
}

/// Releases the native relationship before the dialog or its owner closes.
pub fn detach_owned_dialog(handle: WindowHandle<'_>) {
    let Some(dialog) = MainThreadMarker::new().and_then(|main| window(handle, main)) else {
        return;
    };
    // SAFETY: The retained windows are accessed on the main thread, and the
    // parent obtained from the dialog is the one that currently owns it.
    unsafe {
        if let Some(parent) = dialog.parentWindow() {
            parent.removeChildWindow(&dialog);
        }
    }
}

/// Let an inline owner review cover a modeless child, then restore its usual order.
pub fn order_owned_dialog(handle: WindowHandle<'_>, above_owner: bool) {
    let Some(dialog) = MainThreadMarker::new().and_then(|main| window(handle, main)) else {
        return;
    };
    let _ = order(&dialog, above_owner);
}

fn order(dialog: &NSWindow, above_owner: bool) -> Option<Retained<NSWindow>> {
    // SAFETY: Both retained windows are accessed on the main thread. Reattach
    // to the same parent so minimizing and closing retain native ownership.
    unsafe {
        if let Some(parent) = dialog.parentWindow() {
            parent.removeChildWindow(dialog);
            parent.addChildWindow_ordered(
                dialog,
                if above_owner {
                    NSWindowOrderingMode::NSWindowAbove
                } else {
                    NSWindowOrderingMode::NSWindowBelow
                },
            );
            return Some(parent);
        }
    }
    None
}

fn attach(dialog: &NSWindow, owner: &NSWindow) {
    // SAFETY: The retained windows are on the main thread. Keep an existing
    // parent and check the owner chain before attaching to a nested owner.
    unsafe {
        if std::ptr::eq(dialog, owner) || dialog.parentWindow().is_some() {
            return;
        }
        let mut ancestor = owner.parentWindow();
        while let Some(window) = ancestor {
            if std::ptr::eq(dialog, &*window) {
                return;
            }
            ancestor = window.parentWindow();
        }
        owner.addChildWindow_ordered(dialog, NSWindowOrderingMode::NSWindowAbove);
    }
}

fn window(handle: WindowHandle<'_>, _main: MainThreadMarker) -> Option<Retained<NSWindow>> {
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return None;
    };
    // SAFETY: Winit lends a live NSView on the main thread.
    let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
    view.window()
}
