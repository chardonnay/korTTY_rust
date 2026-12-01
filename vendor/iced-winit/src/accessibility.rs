use std::sync::{Arc, Weak};

use crate::runtime::accessibility::{
    ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, TreeUpdate,
};
use crate::{Action, Proxy, runtime, window};

pub struct Adapter(accesskit_winit::Adapter);

impl std::fmt::Debug for Adapter {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("AccessibilityAdapter")
    }
}

struct Activation(Weak<winit::window::Window>);

impl ActivationHandler for Activation {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        if let Some(window) = self.0.upgrade() {
            window.request_redraw();
        }
        None
    }
}

struct Requests<T: 'static>(window::Id, Proxy<T>);

impl<T: 'static> ActionHandler for Requests<T> {
    fn do_action(&mut self, request: ActionRequest) {
        self.1
            .send_action(Action::Window(runtime::window::Action::Accessibility(
                self.0, request,
            )));
    }
}

struct Deactivation;

impl DeactivationHandler for Deactivation {
    fn deactivate_accessibility(&mut self) {}
}

impl Adapter {
    pub fn bind<T: Send + 'static>(
        event_loop: &winit::event_loop::ActiveEventLoop,
        window: &Arc<winit::window::Window>,
        id: window::Id,
        proxy: Proxy<T>,
    ) -> Self {
        Self(accesskit_winit::Adapter::with_direct_handlers(
            event_loop,
            window,
            Activation(Arc::downgrade(window)),
            Requests(id, proxy),
            Deactivation,
        ))
    }

    pub fn process_event(
        &mut self,
        window: &winit::window::Window,
        event: &winit::event::WindowEvent,
    ) {
        self.0.process_event(window, event);
    }

    pub fn refresh(&mut self, snapshot: impl FnOnce() -> TreeUpdate) {
        self.0.update_if_active(snapshot);
    }
}
