use crate::{CharacterSet, Model, TerminalProfile};

impl Model {
    pub(crate) fn report_cursor_information(&mut self) {
        let cursor = self.cursor();
        let rendition = encode_flags(&[
            self.style.bold,
            self.style.underline,
            self.style.blink,
            self.style.inverse,
            self.style.hidden && self.cursor_report_has_concealment(),
        ]);
        let protection = encode_flags(&[self.protected]);
        let flags = encode_flags(&[
            self.origin_mode,
            self.single_shift == Some(2),
            self.single_shift == Some(3),
            self.screen().wrap_pending,
        ]);
        let sizes = encode_flags(&self.charsets.map(|set| matches!(set, CharacterSet::Latin1)));
        let mut reply = format!(
            "\x1bP1$u{};{};1;{rendition};{protection};{flags};{};{};{sizes};",
            cursor.row + 1,
            cursor.column + 1,
            self.charset,
            self.right_charset,
        );
        for set in self.charsets {
            match set {
                CharacterSet::Ascii => reply.push('B'),
                CharacterSet::DecGraphics => reply.push('0'),
                CharacterSet::National(code) => reply.push(char::from(code)),
                CharacterSet::Supplemental => reply.push('<'),
                CharacterSet::SupplementalGraphics => reply.push_str("%5"),
                CharacterSet::Latin1 => reply.push('A'),
            }
        }
        reply.push_str("\x1b\\");
        self.reply(reply.as_bytes());
    }

    pub(crate) fn restore_cursor_information(&mut self, data: &[u8]) -> Option<()> {
        let mut fields = data.splitn(10, |byte| *byte == b';');
        // DECRSPS applies the fields already read when it reaches an invalid value.
        let row = coordinate(fields.next()?, self.rows)?;
        self.move_cursor(row, self.cursor().column);
        let column = coordinate(fields.next()?, self.columns)?;
        self.move_cursor(row, column);
        coordinate(fields.next()?, 1)?;

        let concealment = self.cursor_report_has_concealment();
        let rendition = decode_flags(fields.next()?, if concealment { 0x1f } else { 0x0f })?;
        self.style.bold = rendition & 1 != 0;
        self.style.underline = rendition & 2 != 0;
        self.style.blink = rendition & 4 != 0;
        self.style.inverse = rendition & 8 != 0;
        if concealment {
            self.style.hidden = rendition & 0x10 != 0;
        }
        self.protected = decode_flags(fields.next()?, 1)? != 0;

        let flags = decode_flags(fields.next()?, 0x0f)?;
        self.origin_mode = flags & 1 != 0;
        self.single_shift = match flags & 6 {
            2 => Some(2),
            4 | 6 => Some(3),
            _ => None,
        };
        self.screen_mut().wrap_pending = flags & 8 != 0;
        self.charset = charset_slot(fields.next()?)?;
        self.right_charset = charset_slot(fields.next()?)?;

        let sizes = decode_flags(fields.next()?, 0x0f)?;
        let mut designations = fields.next()?;
        for (index, set) in self.charsets.iter_mut().enumerate() {
            let end = designations
                .iter()
                .position(|byte| matches!(byte, b'0'..=b'~'))?;
            let (designation, rest) = designations.split_at(end + 1);
            *set = match (sizes & (1 << index) != 0, designation) {
                (true, b"A") => CharacterSet::Latin1,
                (false, b"%5") => CharacterSet::SupplementalGraphics,
                (false, [selector]) => CharacterSet::from_94_designator(*selector, true)?,
                _ => return None,
            };
            designations = rest;
        }
        Some(())
    }

    fn cursor_report_has_concealment(&self) -> bool {
        // The VT320 and VT520 carry concealment in the rendition field.
        self.profile == TerminalProfile::Vt320 || self.dec_mode.level >= 5
    }
}

fn encode_flags(flags: &[bool]) -> char {
    char::from(
        flags
            .iter()
            .enumerate()
            .fold(b'@', |bits, (index, set)| bits | (u8::from(*set) << index)),
    )
}

fn decode_flags(field: &[u8], mask: u8) -> Option<u8> {
    match field {
        [byte] if byte & !mask == b'@' => Some(byte & mask),
        _ => None,
    }
}

fn coordinate(field: &[u8], limit: usize) -> Option<usize> {
    let value = field.iter().copied().try_fold(0usize, |number, byte| {
        let digit = byte.checked_sub(b'0').filter(|digit| *digit <= 9)?;
        number.checked_mul(10)?.checked_add(usize::from(digit))
    })?;
    value.checked_sub(1).filter(|index| *index < limit)
}

fn charset_slot(field: &[u8]) -> Option<usize> {
    match field {
        [slot @ b'0'..=b'3'] => Some(usize::from(slot - b'0')),
        _ => None,
    }
}
