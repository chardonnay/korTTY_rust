use std::time::Instant;

use iced::widget::image::Handle;

// The Java logo clip decoded to independent JPEG frames at its original
// resolution and cadence. Each frame has a four-byte little-endian length.
const CLIP: &[u8] = include_bytes!("kortty-login.mjpg");
const LOGO: &[u8] = include_bytes!("../../workspace/chrome/about/kortty_logo.png");
const FRAMES_PER_SECOND: u128 = 24;
const FRAME_COUNT: usize = 480;

pub(super) struct Animation {
    frames: Vec<&'static [u8]>,
    start: Option<Instant>,
    index: usize,
    image: Handle,
}

pub(super) fn static_logo() -> Handle {
    Handle::from_bytes(LOGO)
}

impl Animation {
    pub(super) fn new() -> Self {
        let mut frames = frames(CLIP).unwrap_or_default();
        let image = frames
            .first()
            .and_then(|frame| decode(frame))
            .unwrap_or_else(|| {
                frames.clear();
                static_logo()
            });
        Self {
            frames,
            start: None,
            index: 0,
            image,
        }
    }

    pub(super) fn playing(&self) -> bool {
        !self.frames.is_empty()
    }

    pub(super) fn image(&self) -> Handle {
        self.image.clone()
    }

    pub(super) fn tick(&mut self, now: Instant) {
        if !self.playing() {
            return;
        }
        let start = *self.start.get_or_insert(now);
        let index = frame_index(now.saturating_duration_since(start).as_nanos());
        if self.index == index {
            return;
        }
        self.index = index;
        self.image = decode(self.frames[index]).unwrap_or_else(|| {
            self.frames.clear();
            static_logo()
        });
    }
}

fn frame_index(elapsed_nanos: u128) -> usize {
    ((elapsed_nanos * FRAMES_PER_SECOND / 1_000_000_000) % FRAME_COUNT as u128) as usize
}

fn frames(mut clip: &[u8]) -> Option<Vec<&[u8]>> {
    let mut frames = Vec::with_capacity(FRAME_COUNT);
    for _ in 0..FRAME_COUNT {
        let (size, rest) = clip.split_first_chunk::<4>()?;
        let (frame, remaining) = rest.split_at_checked(u32::from_le_bytes(*size) as usize)?;
        frames.push(frame);
        clip = remaining;
    }
    clip.is_empty().then_some(frames)
}

fn decode(frame: &[u8]) -> Option<Handle> {
    let image = image::load_from_memory_with_format(frame, image::ImageFormat::Jpeg)
        .ok()?
        .into_rgba8();
    Some(Handle::from_rgba(
        image.width(),
        image.height(),
        image.into_raw(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_clip_decodes_and_loops_at_the_java_cadence() {
        let frames = frames(CLIP).expect("complete animation");
        assert!(frames.iter().all(|frame| matches!(
            decode(frame),
            Some(Handle::Rgba {
                width: 640,
                height: 360,
                ..
            })
        )));
        assert_ne!(frames[0], frames[120]);
        assert_eq!(frame_index(0), 0);
        assert_eq!(frame_index(5_000_000_000), 120);
        assert_eq!(frame_index(19_999_999_999), 479);
        assert_eq!(frame_index(20_000_000_000), 0);
    }
}
