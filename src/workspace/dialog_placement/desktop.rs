//! Resolve desktop bounds before creating a native dialog.

use iced::{Point, Size, Task, window};
use kortty_windowing::{DesktopPoint, DialogWorkArea, NativeWindow};

use crate::profile::SavedPosition;
use crate::workspace::window_lifecycle;

#[cfg(target_os = "linux")]
use super::Owner;

#[cfg(target_os = "linux")]
mod wayland;
#[cfg(target_os = "linux")]
pub(super) use wayland::{GeometryChange, Opening, OutputFit};

enum Bounds {
    Desktop {
        area: DialogWorkArea,
        scale: f32,
        saved: Option<DesktopPoint>,
    },
    Monitor(Size),
}

#[cfg(target_os = "linux")]
enum Backend {
    X11,
    Wayland,
}

pub(super) fn open(
    reference: window::Id,
    settings: window::Settings,
    saved: Option<SavedPosition>,
    #[cfg(target_os = "linux")] fit_fresh_settings: bool,
    #[cfg(target_os = "linux")] opening: Option<Opening>,
    #[cfg(target_os = "linux")] owner: Option<Owner>,
) -> (window::Id, Task<window::Id>) {
    let id = window::Id::unique();
    let opened = probe(reference, saved).collect().then(move |result| {
        let mut settings = settings.clone();
        #[cfg(target_os = "linux")]
        let mut maximize_on_wayland = false;
        let position = match result.into_iter().flatten().next() {
            Some(Bounds::Desktop { area, scale, saved }) => {
                fit_desktop(&mut settings, area, scale, saved)
            }
            Some(Bounds::Monitor(monitor)) => {
                // Wayland exposes the output size. Leave space for decorations and
                // panels, and let the compositor apply any tighter bounds.
                #[cfg(target_os = "linux")]
                let available = wayland::available(monitor);
                #[cfg(not(target_os = "linux"))]
                let available = Size::new(
                    (monitor.width - 16.0).max(1.0),
                    (monitor.height - 48.0).max(1.0),
                );
                #[cfg(target_os = "linux")]
                {
                    maximize_on_wayland = fit_fresh_settings && exceeds(settings.size, available);
                }
                fit_size(&mut settings, available);
                saved
            }
            None => saved,
        };
        #[cfg(target_os = "linux")]
        let opened = open_linux(
            reference,
            id,
            settings,
            maximize_on_wayland,
            fit_fresh_settings,
            opening.clone(),
            owner,
        );
        #[cfg(target_os = "windows")]
        let opened = open_native(id, settings, None);
        opened.then(move |id| {
            window_lifecycle::restore_native_position(id, position)
                .discard()
                .chain(Task::done(id))
        })
    });
    (id, opened)
}

#[cfg(target_os = "linux")]
pub(super) fn wayland_monitor(id: window::Id) -> Task<Option<Size>> {
    window::run(id, |native| {
        matches!(
            native.display_handle().ok().map(|handle| handle.as_raw()),
            Some(window::raw_window_handle::RawDisplayHandle::Wayland(_))
        )
    })
    .then(move |wayland| {
        if wayland {
            window::monitor_size(id)
        } else {
            Task::done(None)
        }
    })
}

#[cfg(target_os = "linux")]
fn open_linux(
    reference: window::Id,
    id: window::Id,
    settings: window::Settings,
    maximize_on_wayland: bool,
    fit_fresh_settings: bool,
    opening: Option<Opening>,
    owner: Option<Owner>,
) -> Task<window::Id> {
    if owner.is_none() && opening.is_none() {
        return open_native(id, settings, None);
    }
    window::run(reference, |native| {
        use window::raw_window_handle::RawDisplayHandle;

        match native.display_handle().ok().map(|handle| handle.as_raw()) {
            Some(RawDisplayHandle::Xlib(_) | RawDisplayHandle::Xcb(_)) => Some(Backend::X11),
            Some(RawDisplayHandle::Wayland(_)) => Some(Backend::Wayland),
            _ => None,
        }
    })
    .then(move |backend| {
        let mut settings = settings.clone();
        let wayland_parent = match backend {
            Some(Backend::X11) => {
                if let Some(owner) = owner {
                    // Publish the ICCCM and EWMH hints before the WM maps the window.
                    settings.visible = false;
                    settings.minimizable &= !owner.modal;
                }
                None
            }
            Some(Backend::Wayland) => {
                // Let the compositor place an oversized fresh Settings dialog inside
                // its work area so the fixed footer is visible on the first frame.
                settings.maximized |= maximize_on_wayland;
                if let Some(opening) = &opening {
                    opening.constrain(&mut settings);
                }
                owner.map(|owner| owner.window)
            }
            _ => None,
        };
        if let Some(parent) = wayland_parent
            && fit_fresh_settings
            && !settings.maximized
        {
            return window::size(parent).then(move |parent_size| {
                let mut settings = settings.clone();
                fit_fresh_wayland_settings(&mut settings, parent_size);
                open_native(id, settings, Some(parent))
            });
        }
        open_native(id, settings, wayland_parent)
    })
}

#[cfg(target_os = "linux")]
pub(super) fn attach_x11_owner(dialog: window::Id, owner: Owner) -> Task<bool> {
    window::run(dialog, identify).then(move |dialog| {
        let Some(dialog) = dialog else {
            // Wayland attached the native parent during creation.
            return Task::done(false);
        };
        window::run(owner.window, identify)
            .then(move |native_owner| {
                Task::future(async move {
                    if let Some(native_owner) = native_owner {
                        kortty_windowing::bind_x11_dialog_owner(dialog, native_owner, owner.modal);
                    }
                })
            })
            .discard()
            .chain(Task::done(true))
    })
}

fn identify(native: &dyn window::Window) -> Option<NativeWindow> {
    kortty_windowing::identify(native.window_handle().ok()?, native.display_handle().ok()?)
}

fn open_native(
    id: window::Id,
    settings: window::Settings,
    wayland_parent: Option<window::Id>,
) -> Task<window::Id> {
    // Reserve the ID before the asynchronous work-area probe.
    iced_runtime::task::oneshot(move |on_open| {
        iced_runtime::Action::Window(iced_runtime::window::Action::Open {
            id,
            settings,
            on_open,
            wayland_parent,
        })
    })
}

fn probe(id: window::Id, saved: Option<SavedPosition>) -> Task<Option<Bounds>> {
    window::scale_factor(id).then(move |scale| {
        let saved = saved
            .and_then(|point| point.physical_pixels(point.scale_factor.unwrap_or(scale)))
            .map(|(x, y)| DesktopPoint { x, y });
        work_area(id, saved).then(move |area| {
            if let Some(area) = area {
                let scale = area.scale_factor.unwrap_or(scale);
                if scale.is_finite() && scale > 0.0 {
                    return Task::done(Some(Bounds::Desktop { area, scale, saved }));
                }
            }
            window::monitor_size(id).map(|size| {
                size.filter(|size| {
                    size.width.is_finite()
                        && size.height.is_finite()
                        && size.width > 0.0
                        && size.height > 0.0
                })
                .map(Bounds::Monitor)
            })
        })
    })
}

fn work_area(id: window::Id, saved: Option<DesktopPoint>) -> Task<Option<DialogWorkArea>> {
    #[cfg(target_os = "windows")]
    {
        window::run(id, move |native| {
            let window = identify(native)?;
            kortty_windowing::dialog_work_area(window, saved)
        })
    }
    #[cfg(target_os = "linux")]
    {
        window::run(id, identify).then(move |window| {
            if let Some(window) = window {
                Task::future(async move { kortty_windowing::dialog_work_area(window, saved) })
            } else {
                Task::done(None)
            }
        })
    }
}

fn fit_desktop(
    settings: &mut window::Settings,
    area: DialogWorkArea,
    scale: f32,
    saved: Option<DesktopPoint>,
) -> Option<SavedPosition> {
    let size = Size::new(
        ((area.width as f32 / scale).floor()).max(1.0),
        ((area.height as f32 / scale).floor()).max(1.0),
    );
    fit_size(settings, size);
    let x = area.x as f32 / scale;
    let y = area.y as f32 / scale;
    let horizontal = (size.width - settings.size.width).max(0.0);
    let vertical = (size.height - settings.size.height).max(0.0);
    let saved = saved.map(|point| Point::new(point.x as f32 / scale, point.y as f32 / scale));
    let position = match saved {
        Some(point)
            if (x..x + size.width).contains(&point.x)
                && (y..y + size.height).contains(&point.y) =>
        {
            Point::new(
                point.x.clamp(x, x + horizontal),
                point.y.clamp(y, y + vertical),
            )
        }
        _ => Point::new(x + horizontal / 2.0, y + vertical / 2.0),
    };
    settings.position = window::Position::Specific(position);
    let mut position = SavedPosition::new(position.x, position.y)?;
    position.scale_factor = Some(scale);
    Some(position)
}

fn fit_size(settings: &mut window::Settings, available: Size) {
    settings.size.width = settings.size.width.min(available.width);
    settings.size.height = settings.size.height.min(available.height);
    if let Some(minimum) = &mut settings.min_size {
        minimum.width = minimum.width.min(available.width);
        minimum.height = minimum.height.min(available.height);
    }
}

#[cfg(target_os = "linux")]
fn exceeds(size: Size, available: Size) -> bool {
    size.width > available.width || size.height > available.height
}

#[cfg(target_os = "linux")]
fn fit_fresh_wayland_settings(settings: &mut window::Settings, parent_size: Size) {
    // Wayland places the transient relative to its owner. A window that fits
    // inside the owner can keep its footer in view even near an output edge.
    if settings
        .min_size
        .is_some_and(|minimum| exceeds(minimum, parent_size))
    {
        settings.maximized = true;
    } else {
        fit_size(settings, parent_size);
    }
}

#[cfg(test)]
mod tests {
    use iced::futures::{StreamExt, executor::block_on};
    use iced_runtime::{Action, task, window::Action as WindowAction};

    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn fresh_settings_fit_the_wayland_owner_or_request_maximization() {
        let preferred = Size::new(1120.0, 1080.0);
        let minimum = Size::new(620.0, 450.0);
        for (owner, expected, maximized) in [
            (Size::new(1400.0, 1200.0), preferred, false),
            (Size::new(1000.0, 640.0), Size::new(1000.0, 640.0), false),
            (Size::new(1500.0, 720.0), Size::new(1120.0, 720.0), false),
            (Size::new(620.0, 450.0), minimum, false),
            (Size::new(600.0, 720.0), preferred, true),
            (Size::new(1000.0, 300.0), preferred, true),
        ] {
            let mut settings = window::Settings {
                size: preferred,
                min_size: Some(minimum),
                ..window::Settings::default()
            };
            fit_fresh_wayland_settings(&mut settings, owner);
            assert_eq!(settings.size, expected);
            assert_eq!(settings.min_size, Some(minimum));
            assert_eq!(settings.maximized, maximized);
        }
    }

    #[test]
    fn native_open_preserves_exact_wayland_owner() {
        let dialog = window::Id::unique();
        let owner = window::Id::unique();
        let mut actions = task::into_stream(open_native(
            dialog,
            window::Settings::default(),
            Some(owner),
        ))
        .unwrap();
        let Some(Action::Window(WindowAction::Open {
            id,
            wayland_parent,
            on_open,
            ..
        })) = block_on(actions.next())
        else {
            panic!("native open action missing");
        };
        assert_eq!(id, dialog);
        assert_eq!(wayland_parent, Some(owner));
        on_open.send(id).unwrap();
        assert!(matches!(block_on(actions.next()), Some(Action::Output(id)) if id == dialog));
    }
}
