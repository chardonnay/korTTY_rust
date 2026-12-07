//! Cooked ECMAScript string keys for the local TypeScript resolver.

use std::{borrow::Cow, str::Chars, sync::LazyLock};

use regex::Regex;

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(super) enum Key<'a> {
    Text(Cow<'a, str>),
    // Only strings with unpaired surrogates use this representation.
    Utf16(Cow<'a, [u16]>),
}

impl<'a> Key<'a> {
    pub(super) fn from_utf16(units: Vec<u16>) -> Self {
        match String::from_utf16(&units) {
            Ok(text) => Self::Text(Cow::Owned(text)),
            Err(_) => Self::Utf16(Cow::Owned(units)),
        }
    }

    pub(super) fn as_str(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            Self::Utf16(_) => None,
        }
    }

    pub(super) fn reborrow(&self) -> Key<'_> {
        match self {
            Self::Text(text) => Key::Text(Cow::Borrowed(text)),
            Self::Utf16(units) => Key::Utf16(Cow::Borrowed(units)),
        }
    }

    pub(super) fn into_identifier(self) -> Option<Cow<'a, str>> {
        match self {
            Self::Text(text) if is_identifier(&text) => Some(text),
            _ => None,
        }
    }

    pub(super) fn storage_len(&self) -> usize {
        match self {
            Self::Text(text) => text.len(),
            Self::Utf16(units) => std::mem::size_of_val(units.as_ref()),
        }
    }

    pub(super) fn append_utf16(&self, out: &mut Vec<u16>) {
        match self {
            Self::Text(text) => out.extend(text.encode_utf16()),
            Self::Utf16(units) => out.extend_from_slice(units),
        }
    }

    pub(super) fn transform_text(
        &self,
        first_only: bool,
        transform: impl Fn(&str) -> String,
    ) -> Self {
        match self {
            Self::Text(text) => Self::Text(Cow::Owned(transform(text))),
            Self::Utf16(units) => {
                let mut out = Vec::with_capacity(units.len());
                let mut run = String::new();
                let mut first = true;
                let flush = |run: &str, first, out: &mut Vec<u16>| {
                    if first || !first_only {
                        out.extend(transform(run).encode_utf16());
                    } else {
                        out.extend(run.encode_utf16());
                    }
                };
                for decoded in char::decode_utf16(units.iter().copied()) {
                    match decoded {
                        Ok(ch) => run.push(ch),
                        Err(error) => {
                            flush(&run, first, &mut out);
                            out.push(error.unpaired_surrogate());
                            run.clear();
                            first = false;
                        }
                    }
                }
                flush(&run, first, &mut out);
                Self::from_utf16(out)
            }
        }
    }
}

// Keep incomplete escapes together while editing. Their value is checked separately.
pub(super) const IDENTIFIER_TOKEN: &str = r"(?:[$_\p{ID_Start}]|\\u(?:\{[\p{ID_Continue}]*\}?|[\p{ID_Continue}]{0,4}))(?:[$\p{ID_Continue}\u{200C}\u{200D}]|\\u(?:\{[\p{ID_Continue}]*\}?|[\p{ID_Continue}]{0,4}))*";

pub(super) fn identifier(raw: &str) -> Option<Cow<'_, str>> {
    let name = if raw.contains('\\') {
        let mut decoded = String::new();
        let mut chars = raw.chars();
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                if chars.next()? != 'u' {
                    return None;
                }
                decoded.push(char::from_u32(unicode(&mut chars)?)?);
            } else {
                decoded.push(ch);
            }
        }
        Cow::Owned(decoded)
    } else {
        Cow::Borrowed(raw)
    };
    is_identifier(&name).then_some(name)
}

pub(super) fn is_identifier(name: &str) -> bool {
    static NAME: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^[$_\p{ID_Start}][$\p{ID_Continue}\u{200C}\u{200D}]*$")
            .expect("static ECMAScript identifier pattern")
    });
    if name.is_ascii() {
        let mut bytes = name.bytes();
        return bytes
            .next()
            .is_some_and(|byte| byte.is_ascii_alphabetic() || matches!(byte, b'$' | b'_'))
            && bytes.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'$' | b'_'));
    }
    NAME.is_match(name)
}

pub(super) fn quoted(text: &str) -> Option<Key<'_>> {
    let quote = text.chars().next().filter(|ch| matches!(ch, '\'' | '"'))?;
    cook(text.strip_prefix(quote)?.strip_suffix(quote)?, false)
}

pub(super) fn literal(text: &str) -> Option<Key<'_>> {
    if let Some(template) = text.strip_prefix('`') {
        let fragment = template.strip_suffix('`')?;
        if interpolation(fragment).is_some() {
            return None;
        }
        return cook(fragment, true);
    }
    quoted(text)
}

pub(super) fn interpolation(fragment: &str) -> Option<usize> {
    let mut chars = fragment.char_indices().peekable();
    while let Some((index, ch)) = chars.next() {
        match ch {
            '\\' => {
                chars.next();
            }
            '$' if chars.peek().is_some_and(|(_, next)| *next == '{') => return Some(index),
            _ => {}
        }
    }
    None
}

pub(super) fn template_fragment(fragment: &str) -> Option<Key<'_>> {
    cook(fragment, true)
}

fn cook(raw: &str, template: bool) -> Option<Key<'_>> {
    if !raw.contains(['\\', '\r', '\n']) {
        return Some(Key::Text(Cow::Borrowed(raw)));
    }
    let mut cooked = Vec::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        let value = match ch {
            '\\' => match chars.next()? {
                'b' => 8,
                'f' => 12,
                'n' => 10,
                'r' => 13,
                't' => 9,
                'v' => 11,
                '0' if !chars.as_str().starts_with(|ch: char| ch.is_ascii_digit()) => 0,
                '0'..='9' => return None,
                'x' => hex(&mut chars, 2)?,
                'u' => unicode(&mut chars)?,
                '\r' => {
                    if chars.as_str().starts_with('\n') {
                        chars.next();
                    }
                    continue;
                }
                '\n' | '\u{2028}' | '\u{2029}' => continue,
                escaped => u32::from(escaped),
            },
            '\r' | '\n' if !template => return None,
            '\r' => {
                if chars.as_str().starts_with('\n') {
                    chars.next();
                }
                u32::from('\n')
            }
            ch => u32::from(ch),
        };
        if let Ok(unit) = u16::try_from(value) {
            cooked.push(unit);
        } else {
            cooked.extend_from_slice(char::from_u32(value)?.encode_utf16(&mut [0; 2]));
        }
    }
    Some(Key::from_utf16(cooked))
}

fn hex(chars: &mut Chars<'_>, digits: usize) -> Option<u32> {
    (0..digits).try_fold(0, |value, _| Some(value * 16 + chars.next()?.to_digit(16)?))
}

fn unicode(chars: &mut Chars<'_>) -> Option<u32> {
    if !chars.as_str().starts_with('{') {
        return hex(chars, 4);
    }
    chars.next();
    let mut value = chars.next()?.to_digit(16)?;
    for ch in chars.by_ref() {
        if ch == '}' {
            return (value <= 0x10ffff).then_some(value);
        }
        value = value.checked_mul(16)?.checked_add(ch.to_digit(16)?)?;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cooks_control_escapes_and_template_line_endings() {
        for (raw, expected) in [
            (r#"'\b\f\n\r\t\v\0'"#, "\u{0008}\u{000c}\n\r\t\u{000b}\0"),
            (r#"'\x2d\u002d\u{00002D}'"#, "---"),
            (r#"'\uD83D\uDC19\u{1f419}'"#, "🐙🐙"),
            (r#"'\-'"#, "-"),
            ("'before\\\r\nafter'", "beforeafter"),
            ("'before\\\u{2028}after'", "beforeafter"),
            ("`before\r\nafter`", "before\nafter"),
            ("`before\rafter`", "before\nafter"),
            (r"`\${literal}`", "${literal}"),
        ] {
            assert_eq!(
                literal(raw).as_ref().and_then(Key::as_str),
                Some(expected),
                "{raw:?}"
            );
        }
        for raw in [r#"'\08'"#, r#"'\x2'"#, r#"'\u{}'"#, "`${value}`"] {
            assert!(literal(raw).is_none(), "{raw:?}");
        }
    }
}
