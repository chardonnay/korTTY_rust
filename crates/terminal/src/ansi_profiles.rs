use crate::{
    KeyModifiers, KeypadMode, ScreenSnapshot, TerminalKey, TerminalProfile,
    dec::ansi_navigation_key, legacy_modified_key, ordinary_enter,
};

impl ScreenSnapshot {
    pub(crate) fn backarrow_byte(&self) -> &'static [u8] {
        if self.backarrow_sends_bs {
            b"\x08"
        } else {
            b"\x7f"
        }
    }

    pub(crate) fn encode_ansi_key(
        &self,
        key: TerminalKey,
        modifiers: KeyModifiers,
    ) -> Option<Vec<u8>> {
        let mut bytes = Vec::new();
        if let Some((normal, application)) = match key {
            TerminalKey::Keypad(digit @ 0..=9) => Some((b'0' + digit, b'p' + digit)),
            TerminalKey::KeypadEnter => Some((b'\r', b'M')),
            TerminalKey::KeypadOperator(operator) => Some(match operator {
                '*' => (b'*', b'j'),
                '+' => (b'+', b'k'),
                ',' => (b',', b'l'),
                '-' => (b'-', b'm'),
                '.' => (b'.', b'n'),
                '/' => (b'/', b'o'),
                '=' => (b'=', b'X'),
                _ => return None,
            }),
            _ => None,
        } && !modifiers.control
            && !modifiers.alt
            && !modifiers.shift
        {
            if self.keypad_mode == KeypadMode::Application {
                self.dec_mode
                    .append_controls(&mut bytes, &[0x1b, b'O', application]);
            } else {
                if key == TerminalKey::KeypadEnter && self.newline_mode {
                    return Some(b"\r\n".to_vec());
                }
                bytes.push(normal);
            }
            return Some(bytes);
        }

        if self.profile != TerminalProfile::Xterm && key == TerminalKey::Tab && modifiers.shift {
            self.dec_mode.append_controls(&mut bytes, b"\x1b[Z");
            return Some(bytes);
        }

        if matches!(key, TerminalKey::Left | TerminalKey::Right)
            && let Some(binding) = legacy_modified_key(key, modifiers)
        {
            self.dec_mode.append_controls(&mut bytes, binding);
            return Some(bytes);
        }

        let sequence = match (self.profile, key) {
            (TerminalProfile::SunCde, TerminalKey::Function(number @ 1..=12)) => {
                Some(format!("\x1b[{}z", 223 + u16::from(number)).into_bytes())
            }
            (TerminalProfile::ScoAnsi, TerminalKey::Function(number @ 1..=12)) => {
                Some(vec![0x1b, b'[', b'M' + number - 1])
            }
            (_, key @ (TerminalKey::Home | TerminalKey::End)) => {
                let home = key == TerminalKey::Home;
                // The first explicit keypad selection replaces the profile binding.
                let dec_default = self.keypad_mode == KeypadMode::ProfileDefault
                    && self.dec_mode.level >= 2
                    && !matches!(
                        self.profile,
                        TerminalProfile::SunCde | TerminalProfile::ScoAnsi
                    );
                Some(if dec_default {
                    vec![0x1b, b'[', if home { b'1' } else { b'4' }, b'~']
                } else {
                    vec![
                        0x1b,
                        self.keypad_mode.sequence_prefix(),
                        if home { b'H' } else { b'F' },
                    ]
                })
            }
            (TerminalProfile::ScoAnsi, TerminalKey::Insert) => Some(b"\x1b[L".to_vec()),
            _ => ansi_navigation_key(key, self.application_cursor_keys).map(<[u8]>::to_vec),
        };
        if let Some(mut sequence) = sequence {
            let cursor_key = matches!(
                key,
                TerminalKey::Up
                    | TerminalKey::Down
                    | TerminalKey::Left
                    | TerminalKey::Right
                    | TerminalKey::Home
                    | TerminalKey::End
            );
            if modifiers.alt && (self.alt_sends_escape || cursor_key) {
                bytes.push(0x1b);
            } else if modifiers.shift || modifiers.alt || modifiers.control {
                let suffix = sequence.pop()?;
                // Modified cursor and function sequences use CSI.
                sequence[1] = b'[';
                if sequence.len() == 2 {
                    sequence.push(b'1');
                }
                let modifier = 1
                    + u8::from(modifiers.shift)
                    + 2 * u8::from(modifiers.alt)
                    + 4 * u8::from(modifiers.control);
                sequence.extend_from_slice(&[b';', b'0' + modifier, suffix]);
            }
            self.dec_mode.append_controls(&mut bytes, &sequence);
            return Some(bytes);
        }

        let control_key = match ordinary_enter(key) {
            TerminalKey::Enter if self.newline_mode => Some(b"\r\n".as_slice()),
            TerminalKey::Enter => Some(b"\r".as_slice()),
            TerminalKey::Backspace => Some(self.backarrow_byte()),
            _ => None,
        };
        if let Some(sequence) = control_key {
            if modifiers.alt && (self.alt_sends_escape || key == TerminalKey::Backspace) {
                bytes.push(0x1b);
            }
            bytes.extend_from_slice(sequence);
            return Some(bytes);
        }

        if modifiers.control || modifiers.alt {
            return None;
        }
        self.encode_dec_key(ordinary_enter(key))
    }
}
