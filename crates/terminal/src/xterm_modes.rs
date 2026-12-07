use crate::{Model, mouse::SavedMouseModes};

const SAVED_FLAGS: [u16; 11] = [1, 5, 6, 7, 12, 25, 45, 47, 69, 1039, 1045];

#[derive(Clone, Copy, Default)]
pub(crate) struct SavedXtermModes {
    flags: [bool; SAVED_FLAGS.len()],
    mouse: SavedMouseModes,
    paste_stack: u32,
}

impl SavedXtermModes {
    pub(crate) fn after_reset(mut self, soft: bool) -> Self {
        if !soft {
            self.paste_stack = 0;
        }
        self
    }
}

impl Model {
    pub(crate) fn save_or_restore_xterm_mode(&mut self, mode: u16, save: bool) {
        let mode = match mode {
            1047 | 1049 => 47,
            _ => mode,
        };
        match mode {
            1048 if save => self.save_cursor(),
            1048 => self.restore_cursor(),
            2004 if save => {
                self.saved_xterm_modes.paste_stack =
                    (self.saved_xterm_modes.paste_stack << 1) | u32::from(self.bracketed_paste);
            }
            2004 => {
                self.bracketed_paste = self.saved_xterm_modes.paste_stack & 1 != 0;
                self.saved_xterm_modes.paste_stack >>= 1;
            }
            _ => {
                let Some(slot) = SAVED_FLAGS.iter().position(|&candidate| candidate == mode) else {
                    self.saved_xterm_modes
                        .mouse
                        .apply(&mut self.mouse, mode, save);
                    return;
                };
                if save {
                    self.saved_xterm_modes.flags[slot] = match mode {
                        12 => self.cursor_blinking.unwrap_or(self.default_cursor_style.1),
                        // XTerm 411 stores the enable bit even if the margins are disabled.
                        69 => true,
                        _ => self.private_mode_enabled(mode).unwrap_or_default(),
                    };
                } else {
                    self.set_private_mode(mode, self.saved_xterm_modes.flags[slot]);
                }
            }
        }
    }
}
