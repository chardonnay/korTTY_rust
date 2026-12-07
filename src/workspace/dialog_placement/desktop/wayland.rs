//! Keep the fitted dialog size through initial Wayland placement.

use std::sync::{Arc, OnceLock};

use iced::{Size, Subscription, Task, window};
use iced_runtime::futures::subscription::{self, Event};

use crate::workspace::Message;

pub(in crate::workspace::dialog_placement) fn available(monitor: Size) -> Size {
    // Leave room for decorations and panels.
    Size::new(
        (monitor.width - 16.0).max(1.0),
        (monitor.height - 48.0).max(1.0),
    )
}

fn fits(size: Size, bounds: Size) -> bool {
    size.width <= bounds.width && size.height <= bounds.height
}

#[derive(Default)]
pub(in crate::workspace::dialog_placement) struct OutputFit {
    monitor: Option<Size>,
    fitted: bool,
    missing: bool,
    restore: Option<Size>,
}

pub(in crate::workspace::dialog_placement) enum GeometryChange {
    Remember,
    Temporary,
    Restore(Size),
}

impl OutputFit {
    pub(in crate::workspace::dialog_placement) fn watching(&self) -> bool {
        self.fitted || self.missing
    }

    pub(in crate::workspace::dialog_placement) fn observe(
        &mut self,
        monitor: Option<Size>,
        preferred: Size,
        previous: Option<Size>,
        current: Option<Size>,
    ) -> GeometryChange {
        let Some(monitor) = monitor else {
            self.missing = self.monitor.is_some();
            return if self.missing {
                GeometryChange::Temporary
            } else {
                GeometryChange::Remember
            };
        };
        self.missing = false;
        let last_monitor = self.monitor.replace(monitor);
        let output_changed = last_monitor.is_some_and(|last| last != monitor);
        let preferred_fits = fits(preferred, available(monitor));

        if output_changed {
            self.restore = None;
        }
        if self.fitted && preferred_fits {
            let Some(current) = current else {
                return GeometryChange::Temporary;
            };
            self.fitted = false;
            if current != preferred {
                self.restore = Some(preferred);
                return GeometryChange::Restore(preferred);
            }
            return GeometryChange::Temporary;
        }
        if output_changed || (last_monitor.is_none() && !preferred_fits) {
            self.fitted = !preferred_fits;
            return GeometryChange::Temporary;
        }

        if let Some(requested) = self.restore {
            if current == Some(requested) || current.is_some_and(|size| Some(size) != previous) {
                self.restore = None;
            }
            return GeometryChange::Temporary;
        }
        if self.fitted && current.is_some_and(|size| Some(size) != previous) {
            if previous.is_some_and(|size| !fits(size, monitor)) {
                // An output notification can precede the compositor's resize.
                return GeometryChange::Temporary;
            }
            // A subsequent resize on the same output becomes the new preference.
            self.fitted = false;
        }
        GeometryChange::Remember
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LARGE: Size = Size::new(1600.0, 1000.0);
    const SMALL: Size = Size::new(800.0, 600.0);
    const PREFERRED: Size = Size::new(1180.0, 820.0);
    const FITTED: Size = Size::new(800.0, 565.0);

    #[test]
    fn output_constraint_and_its_reversal_are_temporary() {
        let mut fit = OutputFit::default();
        assert!(matches!(
            fit.observe(Some(LARGE), PREFERRED, Some(PREFERRED), Some(PREFERRED)),
            GeometryChange::Remember
        ));
        assert!(matches!(
            fit.observe(None, PREFERRED, Some(PREFERRED), Some(FITTED)),
            GeometryChange::Temporary
        ));
        assert!(fit.watching());
        assert!(matches!(
            fit.observe(Some(SMALL), PREFERRED, Some(FITTED), Some(FITTED)),
            GeometryChange::Temporary
        ));
        assert!(fit.watching());
        assert!(matches!(
            fit.observe(Some(LARGE), PREFERRED, Some(FITTED), Some(FITTED)),
            GeometryChange::Restore(size) if size == PREFERRED
        ));
        assert!(matches!(
            fit.observe(Some(LARGE), PREFERRED, Some(FITTED), Some(PREFERRED)),
            GeometryChange::Temporary
        ));
        assert!(!fit.watching());
    }

    #[test]
    fn a_resize_on_the_same_output_replaces_the_preference() {
        let mut fit = OutputFit::default();
        assert!(matches!(
            fit.observe(Some(SMALL), PREFERRED, Some(FITTED), Some(FITTED)),
            GeometryChange::Temporary
        ));
        let user_size = Size::new(745.0, 470.0);
        assert!(matches!(
            fit.observe(Some(SMALL), PREFERRED, Some(FITTED), Some(user_size)),
            GeometryChange::Remember
        ));
        assert!(!fit.watching());
        assert!(matches!(
            fit.observe(Some(LARGE), user_size, Some(user_size), Some(user_size)),
            GeometryChange::Temporary
        ));
    }

    #[test]
    fn output_notifications_can_precede_window_geometry() {
        let mut fit = OutputFit::default();
        let _ = fit.observe(Some(LARGE), PREFERRED, Some(PREFERRED), Some(PREFERRED));
        assert!(matches!(
            fit.observe(Some(SMALL), PREFERRED, Some(PREFERRED), Some(PREFERRED)),
            GeometryChange::Temporary
        ));
        assert!(matches!(
            fit.observe(Some(SMALL), PREFERRED, Some(PREFERRED), Some(FITTED)),
            GeometryChange::Temporary
        ));
        assert!(matches!(
            fit.observe(Some(LARGE), PREFERRED, Some(FITTED), None),
            GeometryChange::Temporary
        ));
        assert!(fit.watching());
        assert!(matches!(
            fit.observe(Some(LARGE), PREFERRED, Some(FITTED), Some(FITTED)),
            GeometryChange::Restore(size) if size == PREFERRED
        ));
    }
}

#[derive(Clone, Default)]
pub(in crate::workspace::dialog_placement) struct Opening {
    limits: Arc<OnceLock<Limits>>,
    first_redraw: bool,
}

#[derive(Clone, Copy)]
struct Limits {
    min: Option<Size>,
    max: Option<Size>,
}

impl Opening {
    pub(in crate::workspace::dialog_placement) fn new(
        remembered: bool,
        settings: &window::Settings,
    ) -> Option<Self> {
        (remembered
            && settings.visible
            && settings.resizable
            && !settings.maximized
            && !settings.fullscreen)
            .then(Self::default)
    }

    pub(super) fn constrain(&self, settings: &mut window::Settings) {
        let size = settings.size;
        // Preserve the dialog's normal resize limits and Winit's minimum surface size.
        if size.width < 2.0
            || size.height < 1.0
            || settings
                .min_size
                .is_some_and(|min| size.width < min.width || size.height < min.height)
            || settings
                .max_size
                .is_some_and(|max| size.width > max.width || size.height > max.height)
        {
            return;
        }
        // Mutter only auto-maximizes resizable windows on initial placement.
        let _ = self.limits.set(Limits {
            min: settings.min_size,
            max: settings.max_size,
        });
        settings.min_size = Some(size);
        settings.max_size = Some(size);
    }

    pub(in crate::workspace::dialog_placement) fn placed(&mut self) -> bool {
        // The first redraw is announced before the first commit. Winit waits for
        // Wayland's frame callback before delivering another redraw for this window.
        !self.constrained() || std::mem::replace(&mut self.first_redraw, true)
    }

    pub(in crate::workspace::dialog_placement) fn subscription(
        id: window::Id,
    ) -> Subscription<Message> {
        #[derive(Hash)]
        struct OpeningRedraw;

        subscription::filter_map((OpeningRedraw, id), move |event| match event {
            Event::Interaction {
                window,
                event: iced::Event::Window(window::Event::RedrawRequested(_)),
                ..
            } if window == id => Some(Message::DialogOpeningRedraw(id)),
            _ => None,
        })
    }

    pub(in crate::workspace::dialog_placement) fn constrained(&self) -> bool {
        self.limits.get().is_some()
    }

    pub(in crate::workspace::dialog_placement) fn release(self, id: window::Id) -> Task<Message> {
        let Some(&Limits { min, max }) = self.limits.get() else {
            return Task::none();
        };
        window::set_min_size(id, min)
            .chain(window::set_max_size(id, max))
            .chain(iced_runtime::task::effect(iced_runtime::Action::Window(
                iced_runtime::window::Action::RedrawAll,
            )))
    }
}
