use vte::Parser;

use crate::{MAX_OSC_BYTES, Model, kitty::MAX_APC_BODY, osc52};

const MAX_DCS_BYTES: usize = 64;

#[derive(Clone, Copy)]
enum StringKind {
    Osc,
    Dcs,
    Apc,
    Opaque,
}

impl StringKind {
    fn limit(self) -> usize {
        match self {
            Self::Osc => MAX_OSC_BYTES,
            Self::Dcs => MAX_DCS_BYTES,
            Self::Apc => MAX_APC_BODY,
            Self::Opaque => 0,
        }
    }
}

#[derive(Clone, Copy, Default)]
enum State {
    #[default]
    Ground,
    Escape,
    CsiEntry {
        leading_empty: usize,
        at_start: bool,
    },
    CsiSize {
        field: usize,
        present: bool,
    },
    String {
        kind: StringKind,
        escaped: bool,
    },
}

/// Frames control strings before they reach vte and retains CSI parameter
/// presence for commands that skip empty fields. Bytes inside an
/// opaque string do not become terminal commands.
#[derive(Default)]
pub(crate) struct ControlStrings {
    state: State,
    body: Vec<u8>,
    discarded: bool,
    clipboard_generation: Option<u64>,
}

impl ControlStrings {
    pub(crate) fn advance(&mut self, parser: &mut Parser, model: &mut Model, mut bytes: &[u8]) {
        let dec_bytes = model.uses_dec_bytes();
        let single_byte = model.text_encoding().is_single_byte();
        while !bytes.is_empty() {
            match self.state {
                State::Ground => {
                    let Some((offset, control, width)) =
                        next_special(bytes, dec_bytes || single_byte, model.is_dec_profile())
                    else {
                        parser.advance(model, bytes);
                        return;
                    };
                    parser.advance(model, &bytes[..offset]);
                    bytes = &bytes[offset + width..];
                    match control {
                        0x1b => {
                            model.first_csi_parameter = None;
                            model.csi_size_operands = [None; 2];
                            self.state = State::Escape;
                        }
                        byte if single_byte && (byte >= 0xa0 || model.windows_c1_text()) => {
                            let mut buffer = [0; 4];
                            let text = model
                                .text_encoding()
                                .decode_byte(byte)
                                .encode_utf8(&mut buffer);
                            parser.advance(model, text.as_bytes());
                        }
                        0x9d => self.start_string(parser, model, StringKind::Osc),
                        0x90 => self.start_string(parser, model, StringKind::Dcs),
                        0x9f => self.start_string(parser, model, StringKind::Apc),
                        0x98 | 0x9e => self.start_string(parser, model, StringKind::Opaque),
                        0x9b if model.dec_mode.level >= 2 => self.start_csi(parser, model),
                        0x84 | 0x85 | 0x88 | 0x8d..=0x8f if model.dec_mode.level >= 2 => {
                            parser.advance(model, &[0x1b, control - 0x40]);
                        }
                        0xa0..=0xff if dec_bytes => model.print_dec_right(control),
                        _ => {}
                    }
                }
                State::Escape => {
                    let kind = match bytes[0] {
                        b']' => Some(StringKind::Osc),
                        b'P' => Some(StringKind::Dcs),
                        b'_' => Some(StringKind::Apc),
                        b'X' | b'^' => Some(StringKind::Opaque),
                        _ => None,
                    };
                    if let Some(kind) = kind {
                        self.start_string(parser, model, kind);
                        bytes = &bytes[1..];
                    } else if bytes[0] == b'[' {
                        self.start_csi(parser, model);
                        bytes = &bytes[1..];
                    } else if bytes[0] == 0x1b {
                        bytes = &bytes[1..];
                    } else if bytes[0] == 0x07 {
                        // The reference consumes BEL as an unsupported ESC
                        // command. A BEL inside an actual CSI remains a C0 event.
                        parser.advance(model, b"\x18");
                        bytes = &bytes[1..];
                        self.state = State::Ground;
                    } else {
                        parser.advance(model, b"\x1b");
                        self.state = State::Ground;
                    }
                }
                State::CsiEntry {
                    leading_empty,
                    at_start,
                } => match bytes[0] {
                    // Device Attributes and private mode queries prefix their parameters.
                    b'>' | b'?' if at_start => {
                        self.state = State::CsiEntry {
                            leading_empty,
                            at_start: false,
                        };
                        parser.advance(model, &bytes[..1]);
                        bytes = &bytes[1..];
                    }
                    b';' => {
                        self.state = State::CsiEntry {
                            leading_empty: leading_empty.saturating_add(1),
                            at_start: false,
                        };
                        parser.advance(model, &bytes[..1]);
                        bytes = &bytes[1..];
                    }
                    0x00..=0x17 | 0x19 | 0x1c..=0x1f | 0x7f => {
                        parser.advance(model, &bytes[..1]);
                        bytes = &bytes[1..];
                    }
                    byte => {
                        // vte reports empty parameters and explicit zeros alike.
                        if byte.is_ascii_digit() {
                            model.first_csi_parameter = Some(leading_empty);
                        }
                        if matches!(byte, b'0' | b'8') {
                            // Only CSI 8 needs to distinguish empty size operands
                            // from explicit zeros. Leave the usual CSI fast path alone.
                            self.state = State::CsiSize {
                                field: leading_empty,
                                present: true,
                            };
                            parser.advance(model, &bytes[..1]);
                            bytes = &bytes[1..];
                        } else {
                            self.state = State::Ground;
                        }
                    }
                },
                State::CsiSize { field, present } => match bytes[0] {
                    b'0'..=b'9' => {
                        if !present
                            && let Some(operand) = model
                                .csi_size_operands
                                .iter_mut()
                                .find(|index| index.is_none())
                        {
                            *operand = Some(field);
                        }
                        self.state = State::CsiSize {
                            field,
                            present: true,
                        };
                        parser.advance(model, &bytes[..1]);
                        bytes = &bytes[1..];
                    }
                    b';' => {
                        self.state = State::CsiSize {
                            field: field.saturating_add(1),
                            present: false,
                        };
                        parser.advance(model, &bytes[..1]);
                        bytes = &bytes[1..];
                    }
                    0x00..=0x17 | 0x19 | 0x1c..=0x1f | 0x7f => {
                        parser.advance(model, &bytes[..1]);
                        bytes = &bytes[1..];
                    }
                    _ => self.state = State::Ground,
                },
                State::String { kind, escaped } => {
                    let (byte, width) = if single_byte {
                        (bytes[0], 1)
                    } else {
                        unit(bytes)
                    };
                    self.advance_string(model, kind, escaped, byte, &bytes[..width]);
                    bytes = &bytes[width..];
                }
            }
        }
    }

    fn start_csi(&mut self, parser: &mut Parser, model: &mut Model) {
        model.first_csi_parameter = None;
        model.csi_size_operands = [None; 2];
        parser.advance(model, b"\x1b[");
        self.state = State::CsiEntry {
            leading_empty: 0,
            at_start: true,
        };
    }

    fn advance_string(
        &mut self,
        model: &mut Model,
        kind: StringKind,
        escaped: bool,
        byte: u8,
        raw: &[u8],
    ) {
        let osc = matches!(kind, StringKind::Osc);
        let disabled_kitty_clipboard = osc
            && (self.body.starts_with(b"5522;") || (self.body == b"5522" && byte == b';'))
            && (self.clipboard_generation.is_none()
                || self.clipboard_generation != model.clipboard.framing_generation());
        let finished = (byte == 0x9c && !model.windows_c1_text())
            || (escaped && byte == b'\\')
            || (osc && byte == 0x07);
        if finished || matches!(byte, 0x18 | 0x1a) {
            if finished
                && !self.discarded
                && !disabled_kitty_clipboard
                && (!escaped || byte == b'\\')
            {
                match kind {
                    StringKind::Osc => {
                        let terminator = if escaped { b"\x1b\\".as_slice() } else { raw };
                        model.apply_osc(&self.body, terminator);
                    }
                    StringKind::Dcs => model.apply_dcs(&self.body),
                    StringKind::Apc => model.apply_apc(&self.body),
                    StringKind::Opaque => {}
                }
            } else if !self.discarded && !disabled_kitty_clipboard {
                self.abort_transfer(model, kind);
            }
            self.state = State::Ground;
            self.body.clear();
            return;
        }

        if !self.discarded {
            let clipboard = osc && self.body.starts_with(b"52;");
            let limit = if clipboard {
                osc52::MAX_BODY_BYTES
            } else {
                kind.limit()
            };
            let whitespace = clipboard && osc52::is_blank(byte);
            let title = osc && matches!(self.body.as_slice(), [b'0' | b'1' | b'2', b';', ..]);
            let reserved_c1 = model.text_encoding() == crate::TextEncoding::Windows1252
                && !model.windows_c1_text()
                && (0x80..=0x9f).contains(&byte);
            if escaped
                || (byte != 0x1b
                    && (reserved_c1
                        || (!title
                            && (byte < 0x20 && !whitespace || (0x7f..=0x9f).contains(&byte)))
                        || (matches!(kind, StringKind::Apc)
                            && self.body.is_empty()
                            && byte != b'G')
                        || self.body.len() + raw.len() > limit))
                || (clipboard && model.strict)
                || disabled_kitty_clipboard
            {
                self.abort_transfer(model, kind);
                self.discarded = true;
                self.body.clear();
            } else if byte != 0x1b {
                self.body.extend_from_slice(raw);
            }
        }
        self.state = State::String {
            kind,
            escaped: byte == 0x1b && !escaped,
        };
    }

    fn start_string(&mut self, parser: &mut Parser, model: &mut Model, kind: StringKind) {
        // The introducer cancels any partial escape outside the control string.
        parser.advance(model, b"\x18");
        self.state = State::String {
            kind,
            escaped: false,
        };
        self.discarded = match kind {
            StringKind::Osc => false,
            StringKind::Dcs => model.strict || model.dec_mode.level < 3,
            StringKind::Apc => !model.kitty_graphics_enabled(),
            StringKind::Opaque => true,
        };
        self.clipboard_generation = model.clipboard.framing_generation();
        self.body.clear();
    }

    fn abort_transfer(&self, model: &mut Model, kind: StringKind) {
        match kind {
            StringKind::Apc if self.body.starts_with(b"G") => model.abort_kitty_transfer(),
            StringKind::Osc => {
                if let Some(body) = self.body.strip_prefix(b"5522;") {
                    model.abort_clipboard_transfer(body);
                }
            }
            _ => {}
        }
    }
}

fn next_special(
    bytes: &[u8],
    scan_high_bytes: bool,
    dec_profile: bool,
) -> Option<(usize, u8, usize)> {
    if scan_high_bytes {
        return bytes
            .iter()
            .position(|&byte| byte == 0x1b || byte >= 0x80)
            .map(|offset| (offset, bytes[offset], 1));
    }
    let mut offset = 0;
    while offset < bytes.len() {
        let (byte, width) = unit(&bytes[offset..]);
        if matches!(byte, 0x1b | 0x90 | 0x98 | 0x9d..=0x9f)
            || (dec_profile && matches!(byte, 0x84 | 0x85 | 0x88 | 0x8d..=0x8f | 0x9b))
        {
            return Some((offset, byte, width));
        }
        offset += width;
    }
    None
}

fn unit(bytes: &[u8]) -> (u8, usize) {
    if let [0xc2, control @ 0x80..=0x9f, ..] = bytes {
        return (*control, 2);
    }

    let first = bytes[0];
    if first.is_ascii() {
        return (first, 1);
    }
    let width = match first {
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => 1,
    };
    let width = if bytes
        .get(1..width)
        .is_some_and(|rest| rest.iter().all(|byte| matches!(byte, 0x80..=0xbf)))
    {
        width
    } else {
        1
    };
    (first, width)
}
