//! Pure, bounded d03/d17 layout. These values contain no execution authority or terminal position.

use std::sync::Arc;

mod layout;
pub(crate) use layout::{marker, render};

pub(crate) const MAX_LINES: usize = 128;
pub(crate) const MAX_STEPS: usize = 32;
const MAX_TEXT: usize = 4096;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Style {
    Inline,
    Focus,
    Answer,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Role {
    Border,
    Accent,
    Title,
    Text,
    Muted,
    Ok,
    Warn,
    Error,
    Think,
    Key,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Segment {
    pub text: String,
    pub role: Role,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Line {
    pub segments: Vec<Segment>,
}

impl Line {
    #[cfg(test)]
    pub(crate) fn plain(&self) -> String {
        self.segments
            .iter()
            .map(|segment| segment.text.as_str())
            .collect()
    }

    pub(crate) fn columns(&self) -> usize {
        self.segments
            .iter()
            .map(|segment| columns(&segment.text))
            .sum()
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum State {
    #[default]
    Running,
    Paused,
    Finished,
    Failed,
    Cancelled,
}

impl State {
    pub(crate) fn finished(self) -> bool {
        matches!(self, Self::Finished | Self::Failed | Self::Cancelled)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum Kind {
    Thinking,
    Action,
    Question,
    Error,
    #[default]
    Message,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum StepState {
    Running,
    #[default]
    Completed,
    Failed,
    Cancelled,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Step {
    pub id: u64,
    pub recorded_at: Option<std::time::SystemTime>,
    pub started_at: Option<std::time::Instant>,
    pub kind: Kind,
    pub title: String,
    pub detail: String,
    pub command: Option<String>,
    pub output: Vec<String>,
    pub captured_output: Option<Arc<str>>,
    pub exit_code: Option<u32>,
    pub elapsed_ms: Option<u64>,
    pub tokens: Option<u64>,
    pub state: StepState,
}

impl Step {
    pub(crate) fn elapsed_at(&self, now: std::time::Instant) -> Option<u64> {
        self.elapsed_ms.or_else(|| {
            let started = self
                .started_at
                .filter(|_| self.state == StepState::Running)?;
            let elapsed = now.saturating_duration_since(started).as_millis();
            Some(elapsed.min(u128::from(u64::MAX)) as u64)
        })
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Prompt {
    Approval {
        message: String,
        commands: Vec<String>,
        allow_always: bool,
        keyboard: bool,
    },
    Password {
        summary: String,
    },
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Transcript {
    pub goal: String,
    pub steps: Vec<Step>,
    pub state: State,
    pub elapsed_ms: u64,
    pub tokens: Option<u64>,
    pub expanded: bool,
    pub prompt: Option<Prompt>,
    pub final_answer: String,
    pub final_answer_at: Option<std::time::SystemTime>,
}

impl Transcript {
    /// Replace a typed activity by identity without counting its revisions as new steps.
    pub(crate) fn upsert(&mut self, step: Step) {
        if let Some(old) = self.steps.iter_mut().find(|old| old.id == step.id) {
            *old = step;
        } else {
            if self.steps.len() >= MAX_STEPS {
                self.steps.drain(..=self.steps.len() - MAX_STEPS);
            }
            self.steps.push(step);
        }
    }
}

fn columns(value: &str) -> usize {
    value
        .chars()
        .map(|ch| kortty_terminal::character_cell_width(ch).unwrap_or(0))
        .sum()
}

pub(crate) fn compact_tokens(tokens: u64) -> String {
    if tokens >= 1000 {
        format!("{:.1}k tokens", tokens as f64 / 1000.0)
    } else {
        format!("{tokens} tokens")
    }
}

pub(crate) fn clean(value: &str, multiline: bool) -> String {
    value.chars().take(MAX_TEXT).map(|ch| {
        if multiline && ch == '\n' { '\n' }
        else if ch.is_control() || matches!(ch, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}') { ' ' }
        else { ch }
    }).collect()
}

#[cfg(test)]
mod tests;
