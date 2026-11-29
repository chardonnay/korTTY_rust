//! One-use focus intent bound to an asynchronous request generation.

use iced::widget::Id;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

pub(super) struct State {
    valid: Arc<AtomicBool>,
    pending: Option<(u64, Id)>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            valid: Arc::new(AtomicBool::new(false)),
            pending: None,
        }
    }
}
impl Drop for State {
    fn drop(&mut self) {
        self.invalidate_intent();
    }
}
impl State {
    pub(super) fn invalidate_intent(&self) {
        self.valid.store(false, Ordering::Release);
    }
    pub(super) fn invalidate(&mut self) {
        self.invalidate_intent();
        self.pending = None;
    }
    pub(super) fn arm(&mut self, generation: u64, target: Id) {
        self.invalidate();
        self.valid = Arc::new(AtomicBool::new(true));
        self.pending = Some((generation, target));
    }
    pub(super) fn take(&mut self, generation: u64) -> Option<(Id, Arc<AtomicBool>)> {
        if self
            .pending
            .as_ref()
            .is_some_and(|(current, _)| *current == generation)
        {
            let (_, target) = self.pending.take()?;
            self.valid
                .load(Ordering::Acquire)
                .then(|| (target, Arc::clone(&self.valid)))
        } else {
            None
        }
    }
}
