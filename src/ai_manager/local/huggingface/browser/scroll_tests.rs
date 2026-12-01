use super::*;
use iced::advanced::{clipboard, widget::Operation, widget::operation};
use iced::futures::{StreamExt, executor::block_on};
use iced::keyboard::{self, Location, key};
use iced::{Event, Font, Rectangle, Renderer, Size, Vector, mouse};
use iced_runtime::{Action as Effect, UserInterface, user_interface::Cache};

struct Probe {
    viewport: Id,
    offset: Option<(Rectangle, Vector)>,
    focusable_count: usize,
    focused: Vec<Option<Id>>,
}

impl Operation for Probe {
    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
        visit(self);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        _: Rectangle,
        translation: Vector,
        _: &mut dyn operation::Scrollable,
    ) {
        if id == Some(&self.viewport) {
            self.offset = Some((bounds, translation));
        }
    }

    fn focusable(&mut self, id: Option<&Id>, _: Rectangle, state: &mut dyn operation::Focusable) {
        self.focusable_count += 1;
        if state.is_focused() {
            self.focused.push(id.cloned());
        }
    }
}

struct Ui {
    size: Size,
    renderer: Renderer,
    cache: Cache,
}

impl Ui {
    fn operate(
        &mut self,
        state: &State,
        enabled: bool,
        reveal: &Reveal,
        operation: &mut dyn Operation,
    ) {
        let mut ui = UserInterface::build(
            state.browser_view(enabled, reveal),
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        ui.operate(&self.renderer, operation);
        self.cache = ui.into_cache();
    }

    fn apply(&mut self, state: &State, enabled: bool, reveal: &Reveal, task: Task<Message>) {
        let mut stream = iced_runtime::task::into_stream(task).unwrap();
        while let Some(effect) = block_on(stream.next()) {
            let Effect::Widget(mut operation) = effect else {
                panic!("viewport and focus changes must not start work")
            };
            loop {
                self.operate(state, enabled, reveal, operation.as_mut());
                let operation::Outcome::Chain(next) = operation.finish() else {
                    break;
                };
                operation = next;
            }
        }
    }

    fn probe(&mut self, state: &State, enabled: bool, reveal: &Reveal) -> Probe {
        let mut probe = Probe {
            viewport: state.browser_ids.viewport.clone(),
            offset: None,
            focusable_count: 0,
            focused: Vec::new(),
        };
        self.operate(state, enabled, reveal, &mut probe);
        probe
    }

    fn event(
        &mut self,
        state: &State,
        enabled: bool,
        reveal: &Reveal,
        event: Event,
        cursor: mouse::Cursor,
    ) -> Vec<Message> {
        let mut ui = UserInterface::build(
            state.browser_view(enabled, reveal),
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let mut messages = Vec::new();
        let _ = ui.update(
            &[event],
            cursor,
            &mut self.renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        self.cache = ui.into_cache();
        messages
    }

    fn enter(&mut self, state: &State, enabled: bool, reveal: &Reveal) -> Vec<Message> {
        self.event(
            state,
            enabled,
            reveal,
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(Named::Enter),
                modified_key: Key::Named(Named::Enter),
                physical_key: key::Physical::Code(key::Code::Enter),
                location: Location::Standard,
                modifiers: Modifiers::empty(),
                text: None,
                repeat: false,
            }),
            mouse::Cursor::Unavailable,
        )
    }
}

#[test]
fn disabling_hub_controls_preserves_the_viewport_and_newer_scroll_without_replaying_focus() {
    let mut state = State::default();
    state.repositories = (0..24)
        .map(|index| {
            let repository =
                serde_json::from_value(format!("fixture/model-{index:02}").into()).unwrap();
            let mut listing = ModelListing::for_test(repository);
            listing.bytes = Some((index + 1) * 1024 * 1024);
            listing
        })
        .collect();
    state.repository = Some(state.repositories[0].repository.clone());
    let selected = state.repository.clone();
    let reveal = Reveal::default();
    for (size, horizontal_overflow) in [
        (Size::new(760.0, 480.0), true),
        (Size::new(1280.0, 800.0), false),
    ] {
        for target in [
            SortColumn::Size.keyboard_id(),
            reveal.control_id(Setting::Hub(HubSetting::Repository)),
        ] {
            let mut ui = Ui {
                size,
                renderer: Renderer::new(Font::DEFAULT, 16.0.into()),
                cache: Cache::default(),
            };
            ui.apply(
                &state,
                true,
                &reveal,
                iced::widget::operation::snap_to(
                    state.browser_ids.viewport.clone(),
                    iced::widget::operation::RelativeOffset { x: 0.4, y: 0.3 },
                ),
            );
            ui.apply(
                &state,
                true,
                &reveal,
                iced::widget::operation::focus(target.clone()),
            );
            let before = ui.probe(&state, true, &reveal);
            assert_eq!(before.focused, [Some(target)]);
            let (_, offset) = before.offset.unwrap();
            if horizontal_overflow {
                assert!(offset.x > 5.0);
            } else {
                assert_eq!(offset.x, 0.0);
            }
            assert!(offset.y > 5.0);
            let disabled = ui.probe(&state, false, &reveal);
            assert_eq!(
                disabled.offset.unwrap().1,
                offset,
                "disabled viewport at {size:?}"
            );
            assert_eq!(
                disabled.focusable_count, 0,
                "disabled table has no Tab stops"
            );
            assert!(ui.enter(&state, false, &reveal).is_empty());
            let viewport = disabled.offset.unwrap().0;
            let messages = ui.event(
                &state,
                false,
                &reveal,
                Event::Mouse(mouse::Event::WheelScrolled {
                    delta: mouse::ScrollDelta::Pixels { x: -24.0, y: -32.0 },
                }),
                mouse::Cursor::Available(viewport.center()),
            );
            assert!(messages.is_empty());
            let newer = ui.probe(&state, false, &reveal).offset.unwrap().1;
            assert_ne!(newer, offset, "disabled metadata remains scrollable");
            if horizontal_overflow {
                assert_ne!(newer.x, offset.x);
            } else {
                assert_eq!(newer.x, 0.0);
            }
            assert_ne!(newer.y, offset.y);
            let enabled = ui.probe(&state, true, &reveal);
            assert_eq!(enabled.offset.unwrap().1, newer);
            assert!(
                enabled.focused.is_empty(),
                "completion does not restore stale focus"
            );
            assert!(ui.enter(&state, true, &reveal).is_empty());
            ui.apply(
                &state,
                true,
                &reveal,
                iced::widget::operation::focus(SortColumn::Size.keyboard_id()),
            );
            assert!(matches!(
                ui.enter(&state, true, &reveal).as_slice(),
                [Message::HuggingFace(Action::Sort(SortColumn::Size))]
            ));
            assert_eq!(state.repository, selected);
            assert!(state.review.is_none() && state.file.is_none());
        }
    }
}
