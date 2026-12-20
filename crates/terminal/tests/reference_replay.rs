use std::fmt::Write as _;

use kortty_terminal::{
    Cell, Color, CursorShape, KeyModifiers, MouseButton, MouseEvent, MousePosition, Terminal,
    TerminalKey, TerminalProfile,
};

struct Capture {
    name: &'static str,
    input: &'static str,
    expected: &'static str,
    columns: u16,
    cursor: (u16, u16),
}

macro_rules! capture {
    ($name:literal, $columns:literal, $column:literal, $row:literal) => {
        Capture {
            name: $name,
            input: include_str!(concat!("fixtures/sithtermfx/", $name, ".txt")),
            expected: include_str!(concat!("fixtures/sithtermfx/", $name, ".after.txt")),
            columns: $columns,
            cursor: ($column, $row),
        }
    };
}

const CHARACTERS: &str = "vttest/Test3_Characters/1";
const MC_VT100: &str = "testMidnightCommanderOnVT100";
const MC_XTERM: &str = "testMidnightCommanderOnXTerm";
const ANSI_PROFILES: [TerminalProfile; 10] = [
    TerminalProfile::Xterm,
    TerminalProfile::Vt100,
    TerminalProfile::Vt102,
    TerminalProfile::Vt220,
    TerminalProfile::Vt320,
    TerminalProfile::Vt420,
    TerminalProfile::Vt520,
    TerminalProfile::SunCde,
    TerminalProfile::ScoAnsi,
    TerminalProfile::Cterm,
];
const CAPTURES: &[Capture] = &[
    capture!("vttest/Test2_Screen/1", 80, 14, 8),
    capture!("vttest/Test2_Screen/2", 80, 1, 6),
    capture!("vttest/Test2_Screen/3", 132, 75, 20),
    capture!("vttest/Test2_Screen/4", 80, 74, 20),
    capture!("vttest/Test2_Screen/5", 132, 74, 20),
    capture!("vttest/Test2_Screen/6", 80, 73, 20),
    capture!("vttest/Test2_Screen/7", 80, 1, 13),
    capture!("vttest/Test2_Screen/8", 80, 1, 2),
    capture!("vttest/Test2_Screen/9", 80, 1, 13),
    capture!("vttest/Test2_Screen/10", 80, 1, 2),
    capture!("vttest/Test2_Screen/11", 80, 74, 23),
    capture!("vttest/Test2_Screen/12", 80, 60, 1),
    capture!("vttest/Test2_Screen/13", 80, 31, 23),
    capture!("vttest/Test2_Screen/14", 80, 32, 23),
    capture!("vttest/Test2_Screen/15", 80, 14, 24),
    capture!("vttest/Test3_Characters/1", 80, 54, 24),
    capture!("testMidnightCommanderOnVT100", 80, 42, 23),
    capture!("testMidnightCommanderOnXTerm", 80, 42, 23),
];

#[test]
fn ansi_osc_hyperlinks_use_the_numeric_command_like_the_reference() {
    for profile in ANSI_PROFILES {
        for chunk_size in [1, 7, 128] {
            let mut terminal = Terminal::with_profile(40, 5, profile);
            for (index, entry) in include_str!("fixtures/sithtermfx/ansi-osc-hyperlink.tsv")
                .lines()
                .enumerate()
            {
                let (terminator, rest) = entry.split_once('\t').unwrap();
                let (body, target) = rest.split_once('\t').unwrap();
                let terminator = match terminator {
                    "BEL" => "\x07",
                    "ST" => "\x1b\\",
                    _ => panic!("unknown OSC terminator: {terminator}"),
                };
                let marker = char::from(b'A' + u8::try_from(index).unwrap());
                let input = format!("\x1b]{body}{terminator}{marker}");
                for chunk in input.as_bytes().chunks(chunk_size) {
                    terminal.advance(chunk);
                }
                let screen = terminal.snapshot();
                let cell = &screen.cells[index];
                assert_eq!(cell.text, marker.to_string(), "{profile:?}, {body}");
                assert_eq!(
                    cell.hyperlink.as_deref(),
                    (target != "-").then_some(target),
                    "{profile:?}, {body}, chunk size {chunk_size}",
                );
                assert!(terminal.take_responses().is_empty());
                assert_eq!(terminal.take_bell_events(), 0);
            }
        }
    }
}

#[test]
fn ansi_osc_hyperlink_aliases_follow_the_strict_link_filter() {
    let mut terminal = Terminal::with_profile(40, 5, TerminalProfile::Vt220);
    terminal.set_strict_escape_filter(true);
    terminal.advance(b"\x1b]008;;file:///tmp/fixture\x07A\x1b]+8;;https://example.test/\x07B");
    terminal.advance(b"\x1b]+0008;;\x1b\\C");
    let screen = terminal.snapshot();
    assert_eq!(screen.cells[0].hyperlink, None);
    assert_eq!(
        screen.cells[1].hyperlink.as_deref(),
        Some("https://example.test/")
    );
    assert_eq!(screen.cells[2].hyperlink, None);
}

#[test]
fn ansi_cursor_styles_use_numeric_parameters_without_moving_the_cursor() {
    let style_requests: &[(&[u8], CursorShape, bool)] = &[
        (b"\x1b[ q", CursorShape::Block, true),
        (b"\x1b[0 q", CursorShape::Block, true),
        (b"\x1b[1 q", CursorShape::Block, true),
        (b"\x1b[2 q", CursorShape::Block, false),
        (b"\x1b[3 q", CursorShape::Underline, true),
        (b"\x1b[4 q", CursorShape::Underline, false),
        (b"\x1b[5 q", CursorShape::Bar, true),
        (b"\x1b[;6 q", CursorShape::Bar, false),
        (b"\x1b[0;6 q", CursorShape::Block, true),
        (b"\x1b[4;6 q", CursorShape::Underline, false),
        (b"\x1b[;99 q", CursorShape::Underline, false),
        (b"\x1b[6q", CursorShape::Underline, false),
    ];
    for profile in ANSI_PROFILES {
        for chunk_size in [1, 7] {
            let mut terminal = Terminal::with_profile(12, 4, profile);
            terminal.set_default_cursor_style(CursorShape::Bar, true);
            terminal.advance(b"\x1b[2;1HABCDEFGH\x1b[2;4H\x1b[?25l");
            let cursor = terminal.snapshot().cursor;
            for &(request, shape, blinking) in style_requests {
                for chunk in request.chunks(chunk_size) {
                    terminal.advance(chunk);
                }
                let snapshot = terminal.snapshot();
                let context = format!("{profile:?}, chunk={chunk_size}, {request:?}");
                assert_eq!(
                    (snapshot.cursor_shape, snapshot.cursor_blinking),
                    (shape, blinking),
                    "{context}"
                );
                assert_eq!(snapshot.cursor, cursor, "{context}");
                assert_eq!(snapshot.row(1).unwrap()[3].text, "D", "{context}");
            }
            terminal.advance(b"\x1b[7 q\x1b[6n");
            let snapshot = terminal.snapshot();
            let expected = if profile == TerminalProfile::Xterm {
                (CursorShape::Bar, true)
            } else {
                (CursorShape::Underline, false)
            };
            assert_eq!(
                (snapshot.cursor_shape, snapshot.cursor_blinking),
                expected,
                "{profile:?}"
            );
            assert_eq!(snapshot.cursor, cursor, "{profile:?}");
            assert_eq!(snapshot.row(1).unwrap()[3].text, "D", "{profile:?}");
            assert_eq!(terminal.take_responses(), b"\x1b[2;4R", "{profile:?}");

            terminal.advance(b"\x1b[2;12HX\x1b[2 qY");
            let snapshot = terminal.snapshot();
            assert_eq!(snapshot.row(1).unwrap()[11].text, "X", "{profile:?}");
            assert_eq!(snapshot.row(2).unwrap()[0].text, "Y", "{profile:?}");
        }
    }
}

#[test]
fn xterm_and_later_dec_backspace_follows_backarrow_mode() {
    let default = KeyModifiers::default();
    let alt = KeyModifiers {
        alt: true,
        ..default
    };
    for profile in ANSI_PROFILES {
        let supported = matches!(
            profile,
            TerminalProfile::Xterm | TerminalProfile::Vt420 | TerminalProfile::Vt520
        );
        for chunk_size in [1, 7, 64] {
            let mut terminal = Terminal::with_profile(12, 4, profile);
            for (request, set) in [
                (b"\x1b[?67$p".as_slice(), false),
                (b"\x1b[?67h\x1b[?67$p", true),
                (b"\x1b[!p\x1b[?67$p", true),
                (b"\x1b[?67l\x1b[?67$p", false),
                (b"\x1b[?67h\x1bc\x1b[?67$p", false),
            ] {
                for chunk in request.chunks(chunk_size) {
                    terminal.advance(chunk);
                }
                let context = format!("{profile:?}, chunk={chunk_size}, {request:?}");
                let expected = if supported && set { 8 } else { 127 };
                let screen = terminal.snapshot();
                assert_eq!(
                    screen.encode_key(TerminalKey::Backspace, default),
                    Some(vec![expected]),
                    "{context}"
                );
                assert_eq!(
                    screen.encode_key(TerminalKey::Backspace, alt),
                    Some(vec![0x1b, expected]),
                    "{context}"
                );
                let report = match (profile, supported, set) {
                    (_, true, true) => b"\x1b[?67;1$y".as_slice(),
                    (_, true, false) => b"\x1b[?67;2$y",
                    (TerminalProfile::Vt320 | TerminalProfile::Cterm, false, _) => b"\x1b[?67;0$y",
                    _ => b"",
                };
                assert_eq!(terminal.take_responses(), report, "{context}");
            }
        }
    }
}

#[test]
fn dec_backarrow_mode_reports_in_eight_bit_controls() {
    let mut terminal = Terminal::with_profile(12, 4, TerminalProfile::Vt420);
    terminal.advance(b"\x1b G\x9b?67h\x9b?67$p");
    let screen = terminal.snapshot();
    assert_eq!(
        screen.encode_dec_key(TerminalKey::Backspace).as_deref(),
        Some(b"\x08".as_slice())
    );
    assert_eq!(terminal.take_responses(), b"\x9b?67;1$y");

    terminal.advance(b"\x9b?69h\x9b!p\x9b?67$p");
    assert_eq!(
        terminal
            .snapshot()
            .encode_dec_key(TerminalKey::Backspace)
            .as_deref(),
        Some(b"\x08".as_slice())
    );
    assert_eq!(terminal.take_responses(), b"\x9b?67;1$y");

    terminal.advance(b"\x9b?67l\x9b?67$p");
    assert_eq!(
        terminal
            .snapshot()
            .encode_dec_key(TerminalKey::Backspace)
            .as_deref(),
        Some(b"\x7f".as_slice())
    );
    assert_eq!(terminal.take_responses(), b"\x9b?67;2$y");
}

#[test]
fn conpty_dec_profiles_use_utf8_text_and_control_sequences() {
    let input = "\x1b Gé界\u{009b}6n";
    for chunk_size in [1, 7, input.len()] {
        let mut terminal = Terminal::with_profile(20, 6, TerminalProfile::Vt420);
        terminal.use_conpty_encoding();
        for chunk in input.as_bytes().chunks(chunk_size) {
            terminal.advance(chunk);
        }
        assert_eq!(terminal.take_responses(), b"\xc2\x9b1;4R");
        let screen = terminal.snapshot();
        assert_eq!(screen.cursor.column, 3);
        assert_eq!(screen.encode_text("é界"), "é界".as_bytes());
        assert_eq!(
            screen.encode_dec_key(TerminalKey::Up).as_deref(),
            Some(b"\xc2\x9bA".as_slice())
        );

        terminal.advance(b"\x1bc\x1b[5n\x1b[64;0\"p\xc2\x9b5n");
        assert_eq!(terminal.take_responses(), b"\x1b[0n\xc2\x9b0n");
        terminal.advance(b"\x1b F\x1b[5n");
        assert_eq!(terminal.take_responses(), b"\x1b[0n");
    }
}

#[test]
fn ansi_height_growth_keeps_displaced_rows_in_scrollback() {
    for profile in ANSI_PROFILES {
        for (last, moved) in [("", 1), ("tail", 2)] {
            let rows = ["top", "second", "cursor", "lower", "last", last];
            let input = format!("{}\x1b[3;4H", rows.join("\r\n"));
            for chunk_size in [1, 7, input.len()] {
                let context = format!("{profile:?}, moved={moved}, chunk={chunk_size}");
                let mut terminal = Terminal::with_profile(10, 6, profile);
                for chunk in input.as_bytes().chunks(chunk_size) {
                    terminal.advance(chunk);
                }
                terminal.resize(10, 4);
                let screen = terminal.snapshot();
                assert_eq!(screen.scrollback_lines, moved, "{context}");
                for (index, expected) in rows[..moved].iter().enumerate() {
                    let cells = terminal.history_line(index).unwrap();
                    assert_eq!(row_text(&cells).trim_end(), *expected, "{context}");
                }
                for (index, expected) in rows[moved..moved + 4].iter().enumerate() {
                    let cells = screen.row(index as u16).unwrap();
                    assert_eq!(row_text(cells).trim_end(), *expected, "{context}");
                }
                assert_eq!(screen.cursor.column, 3, "{context}");
                assert_eq!(screen.cursor.row, (2 - moved) as u16, "{context}");

                terminal.resize(10, 6);
                let screen = terminal.snapshot();
                assert_eq!(screen.scrollback_lines, moved, "{context}");
                for (index, expected) in rows[..moved].iter().enumerate() {
                    let cells = terminal.history_line(index).unwrap();
                    assert_eq!(row_text(&cells).trim_end(), *expected, "{context}");
                }
                for (index, expected) in rows[moved..moved + 4]
                    .iter()
                    .chain(["", ""].iter())
                    .enumerate()
                {
                    let cells = screen.row(index as u16).unwrap();
                    assert_eq!(row_text(cells).trim_end(), *expected, "{context}");
                }
                assert_eq!(screen.cursor.column, 3, "{context}");
                assert_eq!(screen.cursor.row, (2 - moved) as u16, "{context}");
            }
        }
    }
}

#[test]
fn ansi_height_resize_preserves_the_right_margin_cursor() {
    for profile in ANSI_PROFILES {
        for page in ["", "\x1b[?1049h"] {
            for wrap in [true, false] {
                for height in [3, 5] {
                    let mode = if wrap { 'h' } else { 'l' };
                    let input = format!("{page}\x1b[?7{mode}0123456789");
                    for step in [1, 7, input.len()] {
                        let context = format!("{profile:?}, {page:?}, {wrap}, {height}, {step}");
                        let mut terminal = Terminal::with_profile(10, 4, profile);
                        for bytes in input.as_bytes().chunks(step) {
                            terminal.advance(bytes);
                        }
                        terminal.resize(10, height);
                        terminal.advance(b"\x1b[6n!\x1b[6n");
                        let after = if wrap { "\x1b[2;2R" } else { "\x1b[1;2R" };
                        assert_eq!(
                            terminal.take_responses(),
                            format!("\x1b[1;11R{after}").as_bytes(),
                            "{context}"
                        );
                        let screen = terminal.snapshot();
                        let expected = if wrap { "0123456789" } else { "!123456789" };
                        assert_eq!(row_text(screen.row(0).unwrap()), expected, "{context}");
                        if wrap {
                            assert_eq!(
                                row_text(screen.row(1).unwrap()).trim_end(),
                                "!",
                                "{context}"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn ansi_width_resize_tracks_the_right_margin_cursor_through_reflow() {
    const DIGITS: &[u8] = b"0123456789";
    for profile in ANSI_PROFILES {
        for (initial, columns) in [(10, 5), (5, 10), (10, 12)] {
            for step in [1, 7, DIGITS.len()] {
                let context = format!("{profile:?}, {initial}->{columns}, {step}");
                let mut terminal = Terminal::with_profile(initial, 4, profile);
                for bytes in DIGITS.chunks(step) {
                    terminal.advance(bytes);
                }
                terminal.resize(columns, 4);
                terminal.advance(b"\x1b[6n!\x1b[6n");
                let rows = 10 / columns;
                let column = 10 % columns;
                let replies = format!(
                    "\x1b[{};{}R\x1b[{};{}R",
                    rows + 1,
                    column + 1,
                    rows + 1,
                    column + 2
                );
                assert_eq!(terminal.take_responses(), replies.as_bytes(), "{context}");
                let screen = terminal.snapshot();
                for (offset, expected) in DIGITS.iter().enumerate() {
                    let width = usize::from(columns);
                    let cells = screen.row((offset / width) as u16).unwrap();
                    assert_eq!(
                        cells[offset % width].text.as_bytes(),
                        &[*expected],
                        "{context}"
                    );
                }
                let cells = screen.row(rows).unwrap();
                assert_eq!(cells[usize::from(column)].text, "!", "{context}");
            }
        }
    }
}

#[test]
fn width_reflow_retains_rows_after_the_cursor() {
    for line in include_str!("fixtures/sithtermfx/ansi-width-resize.tsv").lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [columns, rows, source, history, visible, cursor_row] = fields.try_into().unwrap();
        let columns = columns.parse().unwrap();
        let rows = rows.parse().unwrap();
        let cursor_row = cursor_row.parse::<u16>().unwrap();
        let source: Vec<_> = source.split('|').collect();
        let input = format!("{}\x1b[2;3H", source.join("\r\n"));
        let history: Vec<_> = if history.is_empty() {
            Vec::new()
        } else {
            history.split('|').collect()
        };
        let expected: Vec<_> = visible.split('|').collect();
        for profile in ANSI_PROFILES {
            for chunk_size in [1, 7, input.len()] {
                let context = format!("{profile:?}, chunk={chunk_size}, {line}");
                let mut terminal = Terminal::with_profile(10, source.len() as u16, profile);
                for chunk in input.as_bytes().chunks(chunk_size) {
                    terminal.advance(chunk);
                }
                terminal.resize(columns, rows);
                let screen = terminal.snapshot();
                assert_eq!(screen.scrollback_lines, history.len(), "{context}");
                for (index, text) in history.iter().enumerate() {
                    let cells = terminal.history_line(index).unwrap();
                    assert_eq!(row_text(&cells).trim_end(), *text, "{context}");
                }
                for (index, text) in expected.iter().enumerate() {
                    let cells = screen.row(index as u16).unwrap();
                    assert_eq!(row_text(cells).trim_end(), *text, "{context}");
                }
                assert_eq!(screen.cursor.column, 2, "{context}");
                assert_eq!(screen.cursor.row + 1, cursor_row, "{context}");
            }
        }
    }
}

#[test]
fn legacy_profiles_keep_display_rows_and_scroll_regions_when_resizing() {
    const LEGACY: [TerminalProfile; 6] = [
        TerminalProfile::Wy50,
        TerminalProfile::Wy60,
        TerminalProfile::Wy160,
        TerminalProfile::Tvi910,
        TerminalProfile::Tvi920,
        TerminalProfile::Tvi925,
    ];
    let expected =
        include_str!("fixtures/sithtermfx/legacy-resize.expected.txt").replace("\r\n", "\n");
    let native_widen =
        include_str!("fixtures/sithtermfx/legacy-resize-rust.expected.txt").replace("\r\n", "\n");
    for line in include_str!("fixtures/sithtermfx/legacy-resize.tsv").lines() {
        let [
            name,
            group,
            columns,
            rows,
            width,
            height,
            route,
            input,
            after,
        ] = line.split('\t').collect::<Vec<_>>().try_into().unwrap();
        let profiles = match group {
            "wyse" => &LEGACY[..3],
            "wy160" => &LEGACY[2..3],
            "tvi-region" => &LEGACY[4..],
            "all" => &LEGACY[..],
            _ => panic!("Unknown profile group {group}"),
        };
        let grid = (columns.parse().unwrap(), rows.parse().unwrap());
        let target = (width.parse().unwrap(), height.parse().unwrap());
        let input = decode_fixture_hex(input);
        let after = if after == "-" {
            Vec::new()
        } else {
            decode_fixture_hex(after)
        };
        for &profile in profiles {
            let label = format!("[{name}-{}]\n", profile.term_name());
            let capture = if name == "native-widen" {
                // The pinned capture is missing the first glyph after the wrap.
                native_widen.trim_end()
            } else {
                expected
                    .split_once(&label)
                    .unwrap()
                    .1
                    .split("\n[")
                    .next()
                    .unwrap()
                    .trim_end()
            };
            for chunk_size in [1, 7, input.len()] {
                let mut terminal = Terminal::with_profile(grid.0, grid.1, profile);
                for chunk in input.chunks(chunk_size) {
                    terminal.advance(chunk);
                }
                if route == "desktop" {
                    terminal.resize(target.0, target.1);
                }
                for chunk in after.chunks(chunk_size) {
                    terminal.advance(chunk);
                }
                let screen = terminal.snapshot();
                assert_eq!((screen.columns, screen.rows), target, "{label}");
                let history = (0..screen.scrollback_lines)
                    .map(|row| {
                        row_text(&terminal.history_line(row).unwrap())
                            .trim_end()
                            .to_owned()
                    })
                    .collect::<Vec<_>>()
                    .join("|");
                let visible = (0..screen.rows)
                    .map(|row| row_text(screen.row(row).unwrap()).trim_end().to_owned())
                    .collect::<Vec<_>>()
                    .join("|");
                assert_eq!(
                    format!(
                        "cursor={},{}\nhistory={history}\nvisible={visible}",
                        screen.cursor.column, screen.cursor.row
                    ),
                    capture,
                    "{name} {profile:?}, chunk {chunk_size}"
                );
            }
        }
    }
}

#[test]
fn ansi_graphic_designations_cover_the_printable_range() {
    let reference = include_str!("fixtures/sithtermfx/ansi-charset-designations.tsv");
    let french_canadian = reference
        .lines()
        .find_map(|line| line.strip_prefix("Q\t"))
        .unwrap();
    let norwegian_danish = reference
        .lines()
        .find_map(|line| line.strip_prefix("E\t"))
        .unwrap();
    for entry in reference.lines() {
        let (selector, reference) = entry.split_once('\t').unwrap();
        let mut input = b"\x1b(0\x1b(".to_vec();
        input.extend_from_slice(selector.as_bytes());
        input.extend(b' '..=b'~');
        // Keep the DEC Finnish glyph and the documented national aliases.
        let expected = match selector {
            "C" | "5" => reference.replace('Ô', "Ö"),
            "9" => french_canadian.to_owned(),
            "`" => norwegian_danish.to_owned(),
            _ => reference.to_owned(),
        };
        for profile in ANSI_PROFILES {
            assert_graphic_text(profile, &input, &expected, selector);
        }
    }
}

#[test]
fn unknown_graphic_designations_restore_ascii_in_their_own_slot() {
    for line in include_str!("fixtures/sithtermfx/ansi-unknown-charset.tsv").lines() {
        let [label, slot, hex, expected] = line.split('\t').collect::<Vec<_>>().try_into().unwrap();
        let input = decode_fixture_hex(hex);
        for profile in ANSI_PROFILES {
            if matches!(slot, "0" | "1")
                || !matches!(profile, TerminalProfile::Vt100 | TerminalProfile::Vt102)
            {
                assert_graphic_text(profile, &input, expected, label);
            }
        }
    }
}

#[test]
fn dec_supplemental_designation_uses_the_selected_slot_at_level_three_and_later() {
    let cases: &[(&str, &[u8], &str, &str)] = &[
        ("G0", b"\x1b(0q\x1b(%5q", "─ñ", "──"),
        ("G1", b"\x1b)0\x0eq\x1b)%5q\x0fq", "─ñq", "──q"),
        ("G2 single shift", b"\x1b*B\x1b*%5\x1bNqQ", "ñQ", "qQ"),
        ("G3 single shift", b"\x1b+B\x1b+%5\x1bOqQ", "ñQ", "qQ"),
    ];
    for profile in ANSI_PROFILES {
        let supported = matches!(
            profile,
            TerminalProfile::Vt320
                | TerminalProfile::Vt420
                | TerminalProfile::Vt520
                | TerminalProfile::Cterm
        );
        for &(name, input, designated, unchanged) in cases {
            let expected = if supported { designated } else { unchanged };
            assert_graphic_text(profile, input, expected, name);
        }
        if supported {
            assert_graphic_text(
                profile,
                b"\x1b*B\x1b*%5\x1b}\xf1\x1bnq",
                "ññ",
                "G2 right and left locking shifts",
            );
            assert_graphic_text(
                profile,
                b"\x1b[61;1\"p\x1b(0\x1b(%5q\x1b[63;1\"p\x1b(%5q",
                "─ñ",
                "VT100 conformance and return to the native profile",
            );
        }
    }
}

#[test]
fn ansi_cursor_restore_preserves_the_pending_single_shift() {
    for line in include_str!("fixtures/sithtermfx/ansi-single-shifts.tsv").lines() {
        let mut fields = line.split('\t');
        let label = fields.next().unwrap();
        let hex = fields.next().unwrap();
        let _java_reference = fields.next().unwrap();
        let expected = fields.next().unwrap();
        let input = decode_fixture_hex(hex);
        for profile in ANSI_PROFILES {
            if !matches!(profile, TerminalProfile::Vt100 | TerminalProfile::Vt102) {
                assert_graphic_text(profile, &input, expected, label);
            }
        }
    }
}

#[test]
fn ansi_window_query_replies_match_the_pinned_reference() {
    for line in include_str!("fixtures/sithtermfx/ansi-window-queries.tsv").lines() {
        let [label, columns, rows, metrics, request, reply] =
            line.split('\t').collect::<Vec<_>>().try_into().unwrap();
        let columns: u16 = columns.parse().unwrap();
        let rows: u16 = rows.parse().unwrap();
        let request = decode_fixture_hex(request);
        let reply = if reply == "-" {
            Vec::new()
        } else {
            decode_fixture_hex(reply)
        };
        for profile in ANSI_PROFILES {
            for chunk_size in [1, 7, request.len()] {
                let mut terminal = Terminal::with_profile(columns, rows, profile);
                if metrics == "measured" {
                    terminal.set_pixel_size(9, 18, columns * 9, rows * 18);
                }
                for chunk in request.chunks(chunk_size) {
                    terminal.advance(chunk);
                }
                assert_eq!(
                    terminal.take_responses(),
                    reply,
                    "{profile:?} {label}, chunk {chunk_size}"
                );
            }
        }
    }
}

#[test]
fn ansi_mouse_reports_follow_the_pinned_reference_and_xterm_coordinate_rules() {
    for (index, line) in include_str!("fixtures/sithtermfx/ansi-mouse-reports.tsv")
        .lines()
        .enumerate()
    {
        let [modes, event, flags, column, row, reference, expected] =
            line.split('\t').collect::<Vec<_>>().try_into().unwrap();
        let modes = decode_fixture_hex(modes);
        let event = match event {
            "press-left" => MouseEvent::Press(MouseButton::Left),
            "release-middle" => MouseEvent::Release(MouseButton::Middle),
            "drag-right" => MouseEvent::Move(Some(MouseButton::Right)),
            "move" => MouseEvent::Move(None),
            "wheel-first" => MouseEvent::Press(MouseButton::WheelUp),
            "wheel-second" => MouseEvent::Press(MouseButton::WheelDown),
            _ => panic!("Unknown reference mouse action {event}"),
        };
        let flags: u8 = flags.parse().unwrap();
        let modifiers = KeyModifiers {
            shift: flags & 4 != 0,
            alt: flags & 8 != 0,
            control: flags & 16 != 0,
        };
        let position = MousePosition {
            cell: (column.parse().unwrap(), row.parse().unwrap()),
            pixel: (0, 0),
        };
        let expected = if expected == "=" { reference } else { expected };
        let expected = (expected != "-").then(|| decode_fixture_hex(expected));

        for profile in ANSI_PROFILES {
            for chunk_size in [1, 7, modes.len()] {
                // The encoder receives coordinates after the frontend locates the pointer.
                let mut terminal = Terminal::with_profile(3, 5, profile);
                for chunk in modes.chunks(chunk_size) {
                    terminal.advance(chunk);
                }
                assert!(terminal.take_responses().is_empty());
                assert_eq!(
                    terminal.snapshot().encode_mouse(event, position, modifiers),
                    expected,
                    "{profile:?} mouse capture {}, chunk size {chunk_size}",
                    index + 1
                );
            }
        }
    }
}

#[test]
fn ansi_attribute_replies_use_the_first_numeric_parameter() {
    for line in include_str!("fixtures/sithtermfx/ansi-attribute-queries.tsv").lines() {
        let [label, request, _java_count, count] =
            line.split('\t').collect::<Vec<_>>().try_into().unwrap();
        let request = decode_fixture_hex(request);
        let count = count.parse().unwrap();
        for profile in ANSI_PROFILES {
            for chunk_size in [1, 7, request.len()] {
                let mut terminal = Terminal::with_profile(16, 5, profile);
                terminal.advance(b"\x1b[c");
                let identity = terminal.take_responses();
                assert!(!identity.is_empty(), "{profile:?}");
                for chunk in request.chunks(chunk_size) {
                    terminal.advance(chunk);
                }
                assert_eq!(
                    terminal.take_responses(),
                    identity.repeat(count),
                    "{profile:?} {label}, chunk {chunk_size}"
                );
            }
        }
    }
}

#[test]
fn ansi_mode_queries_report_the_active_state_and_profile_support() {
    for line in include_str!("fixtures/sithtermfx/ansi-mode-queries.tsv").lines() {
        let [label, request, _java_reply, supported, legacy] =
            line.split('\t').collect::<Vec<_>>().try_into().unwrap();
        let request = decode_fixture_hex(request);
        for profile in ANSI_PROFILES {
            let reply = match profile {
                TerminalProfile::Xterm
                | TerminalProfile::Vt320
                | TerminalProfile::Vt420
                | TerminalProfile::Vt520
                | TerminalProfile::Cterm => supported,
                _ => legacy,
            };
            let reply = if reply == "-" {
                Vec::new()
            } else {
                decode_fixture_hex(reply)
            };
            for chunk_size in [1, 7, request.len()] {
                let mut terminal = Terminal::with_profile(16, 5, profile);
                for chunk in request.chunks(chunk_size) {
                    terminal.advance(chunk);
                }
                assert_eq!(
                    terminal.take_responses(),
                    reply,
                    "{profile:?} {label}, chunk {chunk_size}"
                );
            }
        }
    }
}

fn decode_fixture_hex(hex: &str) -> Vec<u8> {
    let (pairs, remainder) = hex.as_bytes().as_chunks::<2>();
    assert!(remainder.is_empty());
    pairs
        .iter()
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

#[test]
fn decst8c_tab_stops_match_native_cursor_reports() {
    let fixture = include_str!("fixtures/sithtermfx/decst8c-tab-stops.tsv");
    for line in fixture.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let (profiles, label, input, response) = match fields.as_slice() {
            ["vt520", label, input, response] => {
                (&[TerminalProfile::Vt520][..], label, input, response)
            }
            ["vt420", label, input, response] => (
                &[TerminalProfile::Vt420, TerminalProfile::Xterm][..],
                label,
                input,
                response,
            ),
            _ => panic!("invalid tab stop fixture row: {line}"),
        };
        let input = decode_fixture_hex(input);
        let response = decode_fixture_hex(response);
        for &profile in profiles {
            for chunk_size in [1, 7, input.len()] {
                let mut terminal = Terminal::with_profile(26, 5, profile);
                for chunk in input.chunks(chunk_size) {
                    terminal.advance(chunk);
                }
                assert_eq!(
                    terminal.take_responses(),
                    response,
                    "{profile:?} {label}, chunk {chunk_size}"
                );
            }
        }
    }
}

#[test]
fn vt520_tab_stop_reset_clears_the_hidden_stop_across_resize() {
    let mut terminal = Terminal::with_profile(12, 4, TerminalProfile::Vt520);
    terminal.advance(b"\x1b[3g\x1b[1;11H\x1bH\x1b[1;1H");
    terminal.resize(10, 4);
    // On the VT520, DECSCL parameters 62 through 65 select the native level.
    terminal.advance(b"\x1b[64;1\"p\x1b[?5W");
    terminal.resize(26, 4);
    terminal.advance(b"\x1b[1;9H\t\x1b[6n");
    assert_eq!(terminal.take_responses(), b"\x1b[1;17R");
}

#[test]
fn dec_tab_stop_reports_and_restores_match_native_replies() {
    replay_presentation_state_fixture(
        include_str!("fixtures/sithtermfx/dec-tab-state.tsv"),
        &["vt100-conformance"],
    );
}

#[test]
fn dec_cursor_information_and_restore_match_native_replies() {
    replay_presentation_state_fixture(
        include_str!("fixtures/sithtermfx/dec-cursor-state.tsv"),
        &["vt100-conformance", "96-character-designation"],
    );
}

#[test]
fn xterm_rendition_stack_matches_native_replies() {
    replay_xterm_rendition_fixture(include_str!("fixtures/sithtermfx/xterm-sgr-stack.tsv"));
}

#[test]
fn xterm_rectangular_rendition_reports_match_native_replies() {
    replay_xterm_rendition_fixture(include_str!("fixtures/sithtermfx/xterm-sgr-report.tsv"));
}

#[test]
fn xterm_double_underline_matches_native_replies() {
    replay_xterm_rendition_fixture(include_str!(
        "fixtures/sithtermfx/xterm-double-underline.tsv"
    ));
}

#[test]
fn xterm_rectangular_attribute_edits_match_native_replies() {
    replay_xterm_rendition_fixture(include_str!(
        "fixtures/sithtermfx/xterm-rectangle-attributes.tsv"
    ));
}

#[test]
fn xterm_rectangle_extent_matches_native_replies() {
    replay_xterm_rendition_fixture(include_str!(
        "fixtures/sithtermfx/xterm-rectangle-extent.tsv"
    ));
}

#[test]
fn xterm_rectangle_edits_match_native_cells_and_replies() {
    replay_xterm_cells_fixture(include_str!(
        "fixtures/sithtermfx/xterm-rectangle-cells.tsv"
    ));
}

#[test]
fn xterm_column_edits_match_native_cells_and_replies() {
    replay_xterm_cells_fixture(include_str!("fixtures/sithtermfx/xterm-column-edits.tsv"));
}

#[test]
fn xterm_horizontal_index_matches_native_cells_and_replies() {
    replay_xterm_cells_fixture(include_str!(
        "fixtures/sithtermfx/xterm-horizontal-index.tsv"
    ));
}

#[test]
fn dec_horizontal_index_requires_later_conformance() {
    for (profile, conformance, supported) in [
        (TerminalProfile::Vt100, b"".as_slice(), false),
        (TerminalProfile::Vt320, b"", false),
        (TerminalProfile::Vt420, b"", true),
        (TerminalProfile::Vt520, b"", true),
        (TerminalProfile::Vt420, b"\x1b[61;1\"p", false),
        (TerminalProfile::Vt520, b"\x1b[61;1\"p", false),
    ] {
        let mut terminal = Terminal::with_profile(6, 3, profile);
        terminal.advance(conformance);
        terminal.advance(b"ABC\x1b[2;1Habc\x1b[1;1H\x1b6");
        let first = terminal.snapshot();
        let column = usize::from(supported);
        assert_eq!(first.row(0).unwrap()[column].text, "A", "{profile:?}");
        assert_eq!(first.row(1).unwrap()[column].text, "a", "{profile:?}");
        terminal.advance(b"\x1b[1;6H\x1b9");
        let snapshot = terminal.snapshot();
        assert_eq!(snapshot.row(0).unwrap()[0].text, "A", "{profile:?}");
        assert_eq!(snapshot.row(1).unwrap()[0].text, "a", "{profile:?}");
        assert_eq!(snapshot.cursor.column, 5, "{profile:?}");
    }
}

#[test]
fn dec_column_edits_require_later_conformance() {
    for profile in ANSI_PROFILES {
        let supported = matches!(
            profile,
            TerminalProfile::Xterm | TerminalProfile::Vt420 | TerminalProfile::Vt520
        );
        for (command, edited) in [(b"\x1b['}".as_slice(), "A BCD "), (b"\x1b['~", "ACD   ")] {
            let mut terminal = Terminal::with_profile(6, 3, profile);
            terminal.advance(b"ABCD\x1b[2;1Habcd\x1b[1;2H");
            terminal.advance(command);
            let snapshot = terminal.snapshot();
            let first_row: String = snapshot
                .row(0)
                .unwrap()
                .iter()
                .map(|cell| cell.text.chars().next().unwrap_or(' '))
                .collect();
            assert_eq!(
                first_row,
                if supported { edited } else { "ABCD  " },
                "{profile:?}"
            );
            assert_eq!(
                (snapshot.cursor.column, snapshot.cursor.row),
                (1, 0),
                "{profile:?}"
            );
        }
    }

    for profile in [TerminalProfile::Vt420, TerminalProfile::Vt520] {
        let mut terminal = Terminal::with_profile(6, 3, profile);
        terminal.advance(b"\x1b[61;1\"pABCD\x1b[1;2H\x1b['}");
        assert_eq!(
            terminal.snapshot().row(0).unwrap()[1].text,
            "B",
            "{profile:?}"
        );
    }
}

fn replay_xterm_cells_fixture(fixture: &str) {
    for line in fixture.lines() {
        let [label, input, cells, reply] = line.split('\t').collect::<Vec<_>>().try_into().unwrap();
        let input = decode_fixture_hex(input);
        let cells = String::from_utf8(decode_fixture_hex(cells)).unwrap();
        let reply = decode_fixture_hex(reply);
        for chunk_size in [1, 7, input.len()] {
            let mut terminal = Terminal::with_profile(12, 5, TerminalProfile::Xterm);
            for chunk in input.chunks(chunk_size) {
                terminal.advance(chunk);
            }
            let rendered: String = terminal
                .snapshot()
                .cells
                .iter()
                .map(|cell| {
                    if cell.text.is_empty() {
                        " "
                    } else {
                        cell.text.as_str()
                    }
                })
                .collect();
            assert_eq!(rendered, cells, "{label}, chunk {chunk_size}");
            assert_eq!(
                terminal.take_responses(),
                reply,
                "{label}, chunk {chunk_size}"
            );
        }
    }
}

#[test]
fn xterm_rectangular_bold_edits_preserve_the_foreground_palette_choice() {
    let mut terminal = Terminal::with_profile(12, 5, TerminalProfile::Xterm);
    terminal.advance(b"\x1b[31mA\x1b[1mB\x1b[1;1;1;1;1$r\x1b[1;2;1;2;22$r");
    let screen = terminal.snapshot();
    let cells = screen.row(0).unwrap();
    assert!(cells[0].style.bold);
    assert!(!cells[0].style.foreground_is_bold());
    assert!(!cells[1].style.bold);
    assert!(cells[1].style.foreground_is_bold());
    for cell in &cells[..2] {
        assert_eq!(cell.style.foreground, Color::Indexed(1));
    }
}

fn replay_xterm_rendition_fixture(fixture: &str) {
    for line in fixture.lines() {
        let [label, input, reply] = line.split('\t').collect::<Vec<_>>().try_into().unwrap();
        let input = decode_fixture_hex(input);
        let reply = decode_fixture_hex(reply);
        for chunk_size in [1, 7, input.len()] {
            let mut terminal = Terminal::with_profile(12, 5, TerminalProfile::Xterm);
            for chunk in input.chunks(chunk_size) {
                terminal.advance(chunk);
            }
            assert_eq!(
                terminal.take_responses(),
                reply,
                "{label}, chunk {chunk_size}"
            );
        }
    }
}

#[test]
fn rectangular_rendition_reports_require_unfiltered_xterm() {
    for profile in ANSI_PROFILES {
        let mut terminal = Terminal::with_profile(12, 5, profile);
        terminal.advance(b"\x1b[4mA\x1b[1;1;1;1#|");
        let reply = terminal.take_responses();
        if profile == TerminalProfile::Xterm {
            assert_eq!(reply, b"\x1b[0;4m");
        } else {
            assert!(reply.is_empty(), "{profile:?}");
        }
        terminal.set_strict_escape_filter(true);
        terminal.advance(b"\x1b[1;1;1;1#|\x1b[5n");
        assert_eq!(terminal.take_responses(), b"\x1b[0n", "{profile:?}");
    }
}

#[test]
fn xterm_rendition_stack_changes_only_new_cells() {
    let input = b"\x1b[4m\x1b[#{\x1b[mA\x1b[#}B";
    for profile in ANSI_PROFILES {
        let mut terminal = Terminal::with_profile(12, 5, profile);
        terminal.advance(input);
        let screen = terminal.snapshot();
        let cells = screen.row(0).unwrap();
        assert_eq!(cells[0].text, "A");
        assert_eq!(cells[1].text, "B");
        assert!(!cells[0].style.underline, "{profile:?}");
        assert_eq!(cells[1].style.underline, profile == TerminalProfile::Xterm);
    }
}

fn replay_presentation_state_fixture(fixture: &str, xterm_exclusions: &[&str]) {
    for line in fixture.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [reference, label, input, response] = fields.as_slice() else {
            panic!("invalid presentation state fixture row: {line}");
        };
        let profiles: &[TerminalProfile] = match *reference {
            "vt520" => &[
                TerminalProfile::Vt320,
                TerminalProfile::Vt420,
                TerminalProfile::Vt520,
                TerminalProfile::Xterm,
            ],
            "vt220" => &[TerminalProfile::Vt220],
            _ => panic!("unknown presentation state fixture profile: {line}"),
        };
        let input = decode_fixture_hex(input);
        let response = if *response == "-" {
            Vec::new()
        } else {
            decode_fixture_hex(response)
        };
        for &profile in profiles {
            if profile == TerminalProfile::Xterm && xterm_exclusions.contains(label) {
                continue;
            }
            for chunk_size in [1, 7, input.len()] {
                let mut terminal = Terminal::with_profile(26, 5, profile);
                for chunk in input.chunks(chunk_size) {
                    terminal.advance(chunk);
                }
                assert_eq!(
                    terminal.take_responses(),
                    response,
                    "{profile:?} {label}, chunk {chunk_size}"
                );
            }
        }
    }
}

#[test]
fn dec_cursor_restore_respects_charset_size_rendition_and_strict_filtering() {
    for profile in [TerminalProfile::Vt320, TerminalProfile::Vt520] {
        let mut terminal = Terminal::with_profile(26, 5, profile);
        terminal.advance(b"\x1b[1$w");
        assert_eq!(
            terminal.take_responses(),
            b"\x1bP1$u1;1;1;@;@;@;0;2;@;BB<<\x1b\\"
        );
        terminal.use_conpty_encoding();
        terminal.advance(b"\x1b G\xc2\x901$t2;4;1;P;A;@;3;3;H;BB%5A\xc2\x9c");
        terminal.advance(b"W\xc2\x9b1$w");
        let report = b"\xc2\x901$u2;5;1;P;A;@;3;3;H;BB%5A\xc2\x9c";
        assert_eq!(terminal.take_responses(), report);
        let screen = terminal.snapshot();
        let cell = &screen.row(1).unwrap()[3];
        assert_eq!(cell.text, "×");
        assert!(cell.style.hidden);
        terminal.advance(b"\x1b[?2K");
        assert_eq!(terminal.snapshot().row(1).unwrap()[3].text, "×");

        terminal.set_strict_escape_filter(true);
        terminal.advance(b"\x1bP1$t1;1;1;@;@;@;0;2;@;BBBB\x1b\\\x1b[1$w");
        assert!(terminal.take_responses().is_empty());
        terminal.set_strict_escape_filter(false);
        terminal.advance(b"\x1b[1$w");
        assert_eq!(terminal.take_responses(), report);
    }
}

#[test]
fn dec_tab_stop_state_round_trips_the_full_grid_with_eight_bit_controls() {
    let columns = 1024;
    let stops = (2..=columns)
        .map(|column| column.to_string())
        .collect::<Vec<_>>()
        .join("/");
    let restore = format!("\u{90}2$t{stops}\u{9c}");
    let report = format!("\u{90}2$u{stops}\u{9c}");
    let mut terminal = Terminal::with_profile(columns, 2, TerminalProfile::Vt520);
    terminal.use_conpty_encoding();
    terminal.advance(b"\x1b G");
    terminal.advance(restore.as_bytes());
    terminal.advance(b"\xc2\x9b2$w");
    assert_eq!(terminal.take_responses(), report.as_bytes());

    terminal.set_strict_escape_filter(true);
    terminal.advance(b"\x1bP2$t9\x1b\\\x1b[2$w");
    assert!(terminal.take_responses().is_empty());
    terminal.set_strict_escape_filter(false);

    let oversized = format!("\x1bP2$t9/{}\x1b\\", "9".repeat(6 * usize::from(columns)));
    terminal.advance(oversized.as_bytes());
    terminal.advance(b"\x1b[2$w");
    assert_eq!(terminal.take_responses(), report.as_bytes());
}

#[test]
fn xterm_reverse_wrap_matches_native_cursor_and_mode_reports() {
    let ordinary = include_str!("fixtures/sithtermfx/xterm-reverse-wrap.tsv");
    let extended = include_str!("fixtures/sithtermfx/xterm-extended-reverse-wrap.tsv");
    for line in ordinary.lines().chain(extended.lines()) {
        let fields: Vec<_> = line.split('\t').collect();
        let [label, input, response] = fields.as_slice() else {
            panic!("invalid reverse-wrap fixture row: {line}");
        };
        let input = decode_fixture_hex(input);
        let response = decode_fixture_hex(response);
        for chunk_size in [1, 7, input.len()] {
            let mut terminal = Terminal::with_profile(12, 5, TerminalProfile::Xterm);
            for chunk in input.chunks(chunk_size) {
                terminal.advance(chunk);
            }
            assert_eq!(
                terminal.take_responses(),
                response,
                "{label}, chunk {chunk_size}"
            );
        }
    }
}

#[test]
fn xterm_private_mode_save_and_restore_match_native_replies() {
    let fixture = include_str!("fixtures/sithtermfx/xterm-private-mode-save.tsv");
    for line in fixture.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [label, input, response] = fields.as_slice() else {
            panic!("invalid private mode fixture row: {line}");
        };
        let input = decode_fixture_hex(input);
        let response = decode_fixture_hex(response);
        for chunk_size in [1, 7, input.len()] {
            let mut terminal = Terminal::with_profile(12, 5, TerminalProfile::Xterm);
            terminal.set_default_cursor_style(CursorShape::Block, false);
            for chunk in input.chunks(chunk_size) {
                terminal.advance(chunk);
            }
            assert_eq!(
                terminal.take_responses(),
                response,
                "{label}, chunk {chunk_size}"
            );
        }
    }
}

#[test]
fn xterm_status_strings_match_native_setting_reports() {
    let fixture = include_str!("fixtures/sithtermfx/xterm-status-strings.tsv");
    for line in fixture.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [label, input, response] = fields.as_slice() else {
            panic!("invalid status-string fixture row: {line}");
        };
        let input = decode_fixture_hex(input);
        let response = decode_fixture_hex(response);
        for chunk_size in [1, 7, input.len()] {
            let mut terminal = Terminal::with_profile(12, 5, TerminalProfile::Xterm);
            for chunk in input.chunks(chunk_size) {
                terminal.advance(chunk);
            }
            assert_eq!(
                terminal.take_responses(),
                response,
                "{label}, chunk {chunk_size}"
            );
        }
    }
}

#[test]
fn status_strings_follow_conformance_strict_filter_and_c1_encoding() {
    let query = b"\x1bP$qr\x1b\\\x1bP$qm\x1b\\";
    for profile in [TerminalProfile::Vt100, TerminalProfile::Vt220] {
        let mut terminal = Terminal::with_profile(12, 5, profile);
        terminal.advance(query);
        assert!(terminal.take_responses().is_empty(), "{profile:?}");
    }

    let mut terminal = Terminal::with_profile(12, 5, TerminalProfile::Vt420);
    terminal.advance(b"\x1b[61;1\"p");
    terminal.advance(query);
    assert!(terminal.take_responses().is_empty());
    terminal.advance(b"\x1b[64;2\"p\x1b[2;4r\x90$qr\x9c\x90$q\"p\x9c\x90$qbad\x9c");
    assert_eq!(
        terminal.take_responses(),
        b"\x901$r2;4r\x9c\x901$r64;0\"p\x9c\x900$r\x9c"
    );

    let mut terminal = Terminal::with_profile(12, 5, TerminalProfile::Xterm);
    terminal.set_strict_escape_filter(true);
    terminal.advance(query);
    assert!(terminal.take_responses().is_empty());
    terminal.set_strict_escape_filter(false);
    terminal.advance(b"\x1bP$qr\x18\x1bP$q");
    terminal.advance(&[b'r'; 80]);
    terminal.advance(b"\x1b\\\x1bPunknown\x1b\\\x1b[6n");
    assert_eq!(terminal.take_responses(), b"\x1b[1;1R");
}

#[test]
fn status_strings_can_restore_text_attributes_and_report_live_dec_settings() {
    let mut terminal = Terminal::with_profile(12, 5, TerminalProfile::Vt420);
    terminal.set_default_cursor_style(CursorShape::Bar, false);
    terminal.advance(b"\x1bP$q q\x1b\\\x1b[2*x\x1bP$q*x\x1b\\");
    assert_eq!(
        terminal.take_responses(),
        b"\x1bP1$r6 q\x1b\\\x1bP1$r2*x\x1b\\"
    );

    terminal.advance(b"\x1b[1;2;3;4;5;7;8;9;38;5;177;48;2;5;7;11mA\x1bP$qm\x1b\\");
    let style = terminal.snapshot().row(0).unwrap()[0].style;
    let response = terminal.take_responses();
    let setting = response
        .strip_prefix(b"\x1bP1$r")
        .unwrap()
        .strip_suffix(b"\x1b\\")
        .unwrap();
    terminal.advance(b"\x1b[0;31;46m\x1b[");
    terminal.advance(setting);
    terminal.advance(b"B");
    assert_eq!(terminal.snapshot().row(0).unwrap()[1].style, style);
}

fn assert_graphic_text(profile: TerminalProfile, input: &[u8], expected: &str, case: &str) {
    for chunk_size in [1, 7, input.len()] {
        let mut terminal = Terminal::with_profile(100, 2, profile);
        for chunk in input.chunks(chunk_size) {
            terminal.advance(chunk);
        }
        assert_eq!(
            row_text(terminal.snapshot().row(0).unwrap()).trim_end(),
            expected,
            "{profile:?}, chunk size {chunk_size}, {case}"
        );
    }
}

#[test]
fn split_reference_streams_match_java_screen_cursor_modes_and_replies() {
    for capture in CAPTURES {
        let input = capture.input.replace("\r\n", "\n").replace('\n', "\r\n");
        let expected = capture.expected.replace("\r\n", "\n").replace('\r', "\n");
        let expected = if capture.name == CHARACTERS {
            // Java stores DEL in this fixture; the Rust VT parser ignores it.
            expected.replace('\x7f', " ")
        } else {
            expected
        };
        let expected: Vec<_> = expected.lines().collect();
        assert_eq!(expected.len(), 24, "{} capture height", capture.name);
        for profile in [TerminalProfile::Xterm, TerminalProfile::Vt100] {
            for chunk_size in [1, 7, input.len().max(1)] {
                let context = format!("{} {profile:?} chunk={chunk_size}", capture.name);
                let mut terminal = Terminal::with_profile(capture.columns, 24, profile);
                for chunk in input.as_bytes().chunks(chunk_size) {
                    terminal.advance(chunk);
                }
                let screen = terminal.snapshot();
                assert_eq!(
                    (screen.columns, screen.rows),
                    (capture.columns, 24),
                    "{context}"
                );
                for (line, expected) in (0..24).zip(&expected) {
                    let actual: String = screen
                        .row(line)
                        .unwrap()
                        .iter()
                        .filter(|cell| cell.width != 0)
                        .map(|cell| {
                            if cell.text.is_empty() {
                                " "
                            } else {
                                &cell.text
                            }
                        })
                        .collect();
                    assert_eq!(actual.as_str(), *expected, "{context} line {}", line + 1);
                }
                assert_eq!(
                    (screen.cursor.column + 1, screen.cursor.row + 1),
                    capture.cursor,
                    "{context} cursor"
                );

                assert_eq!(
                    screen.alternate_screen,
                    capture.name == MC_XTERM,
                    "{context} alternate screen"
                );
                assert_eq!(
                    terminal.application_cursor_keys(),
                    matches!(capture.name, MC_VT100 | MC_XTERM),
                    "{context} cursor keys mode"
                );
                let application_keypad = capture.name == MC_VT100;
                assert_eq!(
                    terminal.application_keypad(),
                    application_keypad,
                    "{context} keypad mode"
                );
                let keypad_up = if application_keypad {
                    b"\x1bOA"
                } else {
                    b"\x1b[A"
                };
                assert_eq!(
                    screen
                        .encode_key(TerminalKey::KeypadUp, KeyModifiers::default())
                        .as_deref(),
                    Some(keypad_up.as_slice()),
                    "{context} keypad Up"
                );
                let reply: &[u8] = match (capture.name, profile) {
                    (CHARACTERS, TerminalProfile::Vt100) => b"\x1b[?1;2c",
                    (CHARACTERS, _) => b"\x1b[?6c",
                    _ => b"",
                };
                assert_eq!(
                    terminal.take_responses(),
                    reply,
                    "{context} terminal replies"
                );

                if capture.name == MC_XTERM && profile == TerminalProfile::Xterm {
                    // The same color samples are checked in the upstream EmulatorTest.
                    for (column, row, foreground, background) in
                        [(8, 2, 3, 4), (23, 4, 7, 4), (2, 0, 0, 6)]
                    {
                        let style = screen.row(row).unwrap()[column].style;
                        assert_eq!(
                            style.foreground,
                            Color::Indexed(foreground),
                            "{context} foreground at {column},{row}"
                        );
                        assert_eq!(
                            style.background,
                            Color::Indexed(background),
                            "{context} background at {column},{row}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn ansi_erase_display_archives_the_primary_page_as_in_the_pinned_reference() {
    check_ansi_screen_and_history(
        include_bytes!("fixtures/sithtermfx/dec-erase-display.bin"),
        include_str!("fixtures/sithtermfx/dec-erase-display.expected.txt"),
    );
}

#[test]
fn ansi_partial_erase_display_uses_the_pinned_row_boundaries() {
    check_ansi_screen_and_history(
        include_bytes!("fixtures/sithtermfx/dec-partial-erase-display.bin"),
        include_str!("fixtures/sithtermfx/dec-partial-erase-display.expected.txt"),
    );
}

#[test]
fn ansi_erase_saved_lines_clears_the_active_page() {
    check_ansi_screen_and_history(
        include_bytes!("fixtures/sithtermfx/dec-erase-saved-lines.bin"),
        include_str!("fixtures/sithtermfx/dec-erase-saved-lines.expected.txt"),
    );
}

#[test]
fn ansi_erase_commands_use_the_first_numeric_mode() {
    check_ansi_screen_and_history(
        include_bytes!("fixtures/sithtermfx/dec-erase-parameters.bin"),
        include_str!("fixtures/sithtermfx/dec-erase-parameters.expected.txt"),
    );
    check_ansi_screen_and_history(
        include_bytes!("fixtures/sithtermfx/dec-erase-saved-lines-parameters.bin"),
        include_str!("fixtures/sithtermfx/dec-erase-saved-lines-parameters.expected.txt"),
    );
}

#[test]
fn ansi_terminal_resets_keep_the_saved_cursor_and_tab_stops() {
    check_ansi_screen_and_history(
        include_bytes!("fixtures/sithtermfx/dec-soft-reset-state.bin"),
        include_str!("fixtures/sithtermfx/dec-soft-reset-state.expected.txt"),
    );
    check_ansi_screen_and_history(
        include_bytes!("fixtures/sithtermfx/dec-hard-reset-state.bin"),
        include_str!("fixtures/sithtermfx/dec-hard-reset-state.expected.txt"),
    );
}

#[test]
fn ansi_scroll_commands_use_the_first_numeric_count() {
    check_ansi_screen_and_history(
        include_bytes!("fixtures/sithtermfx/dec-scroll-parameters.bin"),
        include_str!("fixtures/sithtermfx/dec-scroll-parameters.expected.txt"),
    );
}

fn check_ansi_screen_and_history(input: &[u8], expected: &str) {
    let expected = expected.replace("\r\n", "\n");
    for profile in ANSI_PROFILES {
        for chunk_size in [1, 7, input.len()] {
            let mut terminal = Terminal::with_profile(12, 4, profile);
            for chunk in input.chunks(chunk_size) {
                terminal.advance(chunk);
            }
            let screen = terminal.snapshot();
            let mut actual = format!(
                "cursor={},{}\nalternate={}\nreply=",
                screen.cursor.column, screen.cursor.row, screen.alternate_screen
            );
            append_hex(&mut actual, &terminal.take_responses());
            actual.push_str("\nhistory:\n");
            for row in 0..screen.scrollback_lines {
                append_styled_row(&mut actual, &terminal.history_line(row).unwrap());
            }
            actual.push_str("screen:\n");
            for row in 0..screen.rows {
                append_styled_row(&mut actual, screen.row(row).unwrap());
            }
            assert_eq!(actual, expected, "{profile:?}, chunk size {chunk_size}");
        }
    }
}

#[test]
fn ansi_back_tab_uses_the_terminal_core_including_xterm() {
    let modifiers = KeyModifiers {
        shift: true,
        ..KeyModifiers::default()
    };
    for profile in ANSI_PROFILES {
        let mut terminal = Terminal::with_profile(12, 4, profile);
        assert_eq!(
            terminal
                .snapshot()
                .encode_key(TerminalKey::Tab, modifiers)
                .as_deref(),
            Some(b"\x1b[Z".as_slice()),
            "{profile:?}"
        );
        if !matches!(
            profile,
            TerminalProfile::Xterm | TerminalProfile::Vt100 | TerminalProfile::Vt102
        ) {
            terminal.advance(b"\x1b G");
            assert_eq!(
                terminal
                    .snapshot()
                    .encode_key(TerminalKey::Tab, modifiers)
                    .as_deref(),
                Some(b"\x9bZ".as_slice()),
                "{profile:?} with eight-bit controls"
            );
        }
    }
}

#[test]
fn ansi_navigation_and_function_keys_use_profile_modifier_bindings() {
    let standard = [
        (TerminalKey::Up, "A"),
        (TerminalKey::Down, "B"),
        (TerminalKey::Right, "C"),
        (TerminalKey::Left, "D"),
        (TerminalKey::Insert, "2~"),
        (TerminalKey::Delete, "3~"),
        (TerminalKey::PageUp, "5~"),
        (TerminalKey::PageDown, "6~"),
    ];
    let functions = [
        "P", "Q", "R", "S", "15~", "17~", "18~", "19~", "20~", "21~", "23~", "24~",
    ];
    let keys = standard
        .into_iter()
        .chain((1..=12).map(TerminalKey::Function).zip(functions));
    for profile in ANSI_PROFILES {
        let supports_c1 = !matches!(
            profile,
            TerminalProfile::Xterm | TerminalProfile::Vt100 | TerminalProfile::Vt102
        );
        for eight_bit in [false, true].into_iter().take(1 + usize::from(supports_c1)) {
            let mut terminal = Terminal::with_profile(12, 4, profile);
            if eight_bit {
                terminal.advance(b"\x1b G");
            }
            for application in [false, true] {
                terminal.advance(if application {
                    b"\x1b[?1h"
                } else {
                    b"\x1b[?1l"
                });
                let snapshot = terminal.snapshot();
                for (key, standard_body) in keys.clone() {
                    let (ss3, body) = match (profile, key) {
                        (TerminalProfile::SunCde, TerminalKey::Function(n)) => {
                            (false, format!("{}z", 223 + u16::from(n)))
                        }
                        (TerminalProfile::ScoAnsi, TerminalKey::Function(n)) => {
                            (false, char::from(b'M' + n - 1).to_string())
                        }
                        (TerminalProfile::ScoAnsi, TerminalKey::Insert) => (false, "L".to_owned()),
                        (_, TerminalKey::Function(n)) => (n <= 4, standard_body.to_owned()),
                        (
                            _,
                            TerminalKey::Up
                            | TerminalKey::Down
                            | TerminalKey::Left
                            | TerminalKey::Right,
                        ) => (application, standard_body.to_owned()),
                        _ => (false, standard_body.to_owned()),
                    };
                    for mask in 0..8 {
                        let modifiers = KeyModifiers {
                            shift: mask & 1 != 0,
                            alt: mask & 2 != 0,
                            control: mask & 4 != 0,
                        };
                        let horizontal = matches!(key, TerminalKey::Left | TerminalKey::Right);
                        let word_motion = horizontal && mask == 2 && cfg!(target_os = "macos");
                        let explicit =
                            horizontal && matches!(mask, 2 | 4) && !cfg!(target_os = "macos");
                        let (prefix, body) = if word_motion {
                            (
                                0,
                                if key == TerminalKey::Left { "b" } else { "f" }.to_owned(),
                            )
                        } else if explicit || (mask != 0 && !modifiers.alt) {
                            let (parameter, suffix) = body.split_at(body.len() - 1);
                            (
                                b'[',
                                format!(
                                    "{};{}{suffix}",
                                    if parameter.is_empty() { "1" } else { parameter },
                                    mask + 1
                                ),
                            )
                        } else {
                            (if ss3 { b'O' } else { b'[' }, body.clone())
                        };
                        let mut expected = Vec::new();
                        if modifiers.alt && !explicit && !word_motion {
                            expected.push(0x1b);
                        }
                        if prefix == 0 {
                            expected.push(0x1b);
                        } else if eight_bit {
                            expected.push(prefix + 0x40);
                        } else {
                            expected.extend([0x1b, prefix]);
                        }
                        expected.extend_from_slice(body.as_bytes());
                        assert_eq!(
                            snapshot.encode_key(key, modifiers),
                            Some(expected),
                            "{profile:?}, {key:?}, {modifiers:?}, eight-bit={eight_bit}, app={application}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn ansi_remote_resize_follows_the_pinned_window_operations() {
    let rows = include_str!("fixtures/sithtermfx/ansi-remote-resize.tsv");
    for row in rows.lines() {
        let [profile, case, input, size, reply] =
            <[_; 5]>::try_from(row.split('\t').collect::<Vec<_>>()).unwrap();
        let profile = profile.to_ascii_lowercase();
        let profile = TerminalProfile::from_term_name(match profile.as_str() {
            "xterm" => "xterm-256color",
            "sun_cde" => "dtterm",
            other => other,
        })
        .unwrap();
        let input = decode_fixture_hex(input);
        let reply = decode_fixture_hex(reply);
        let (columns, rows) = size.split_once('x').unwrap();
        let expected = (columns.parse().unwrap(), rows.parse().unwrap());
        for chunk_size in [1, 7, input.len()] {
            let mut terminal = Terminal::with_profile(20, 8, profile);
            terminal.set_remote_resize_limit(80, 24);
            for chunk in input.chunks(chunk_size) {
                terminal.advance(chunk);
            }
            let screen = terminal.snapshot();
            let context = format!("{profile:?}, case={case}, chunk={chunk_size}");
            assert_eq!((screen.columns, screen.rows), expected, "{context}");
            assert_eq!(terminal.take_responses(), reply, "{context}");
            assert_eq!(
                terminal.take_remote_resize(),
                (expected != (20, 8)).then_some(expected),
                "{context}"
            );
            assert_eq!(terminal.take_remote_resize(), None);
        }
    }
}

#[test]
fn ansi_remote_resize_respects_the_pane_and_fixed_grid_owners() {
    let mut terminal = Terminal::with_profile(20, 8, TerminalProfile::Vt420);
    terminal.advance(b"kept\x1b[8;4;12t\x1b[18t");
    assert_eq!(terminal.take_responses(), b"\x1b[8;8;20t");
    assert_eq!(terminal.take_remote_resize(), None);

    terminal.set_remote_resize_limit(24, 10);
    for &byte in b"\x1b G\x9b08;04;12t\x9b18t\x9b8;999;999t\x9b18t" {
        terminal.advance(&[byte]);
    }
    assert_eq!(terminal.take_responses(), b"\x9b8;4;12t\x9b8;10;24t");
    assert_eq!(terminal.take_remote_resize(), Some((24, 10)));
    assert!(row_text(terminal.snapshot().row(0).unwrap()).starts_with("kept"));

    terminal.advance(b"\x1b[8;4;12t\x1bc\x1b[8;6;16t\x1b[8;1:2;1t\x1b[18t");
    assert_eq!(terminal.take_responses(), b"\x1b[8;6;16t");
    assert_eq!(terminal.take_remote_resize(), Some((16, 6)));
}

#[test]
fn ansi_alt_escape_follows_the_pinned_profile_bindings() {
    let states: [&[u8]; 5] = [
        b"",
        b"\x1b[?1039l",
        b"\x1b[?1039l\x1b[?1039h",
        b"\x1b[?1039l\x1bc",
        b"\x1b[?1039l\x1b[!p",
    ];
    for row in include_str!("fixtures/sithtermfx/ansi-alt-escape.tsv").lines() {
        let [profile, key, chord, results @ ..] =
            <[_; 8]>::try_from(row.split('\t').collect::<Vec<_>>()).unwrap();
        let profile = profile.to_ascii_lowercase();
        let profile = TerminalProfile::from_term_name(match profile.as_str() {
            "xterm" => "xterm-256color",
            "sun_cde" => "dtterm",
            other => other,
        })
        .unwrap();
        let key = match key {
            "f1" => TerminalKey::Function(1),
            "f5" => TerminalKey::Function(5),
            "insert" => TerminalKey::Insert,
            "delete" => TerminalKey::Delete,
            "page-up" => TerminalKey::PageUp,
            "home" => TerminalKey::Home,
            "up" => TerminalKey::Up,
            "keypad-up" => TerminalKey::KeypadUp,
            "enter" => TerminalKey::Enter,
            "backspace" => TerminalKey::Backspace,
            _ => panic!("Unknown Alt escape fixture key: {row}"),
        };
        let modifiers = KeyModifiers {
            alt: true,
            shift: chord == "all",
            control: chord == "all",
        };
        for (stage, (input, expected)) in states.into_iter().zip(results).enumerate() {
            for chunk_size in [1, input.len().max(1)] {
                let mut terminal = Terminal::with_profile(12, 4, profile);
                for chunk in input.chunks(chunk_size) {
                    terminal.advance(chunk);
                }
                assert_eq!(
                    terminal.snapshot().encode_key(key, modifiers),
                    Some(decode_fixture_hex(expected)),
                    "{profile:?} {key:?} {modifiers:?}, stage={stage}, chunk={chunk_size}"
                );
            }
        }
    }

    let mut terminal = Terminal::with_profile(12, 4, TerminalProfile::Vt420);
    for byte in b"\x1b G\x9b?1039$p\x9b?1039l\x9b?1039$p" {
        terminal.advance(&[*byte]);
    }
    assert_eq!(terminal.take_responses(), b"\x9b?1039;1$y\x9b?1039;2$y");
    let alt = KeyModifiers {
        alt: true,
        ..Default::default()
    };
    let screen = terminal.snapshot();
    assert_eq!(
        screen.encode_key(TerminalKey::Function(5), alt),
        Some(b"\x9b15;3~".to_vec())
    );
    assert_eq!(
        screen.encode_key(TerminalKey::Up, alt),
        Some(b"\x1b\x9bA".to_vec())
    );
    assert_eq!(
        screen.encode_key(TerminalKey::KeypadUp, alt),
        Some(b"\x9bA".to_vec())
    );
}

#[test]
fn ansi_return_and_backspace_follow_newline_and_alt_modes() {
    let fixture = include_str!("fixtures/sithtermfx/ansi-newline-keys.tsv");
    for profile in ANSI_PROFILES {
        let mut terminal = Terminal::with_profile(12, 4, profile);
        for step in fixture.lines() {
            let [input, return_keys, backspace_keys] =
                step.split('\t').collect::<Vec<_>>().try_into().unwrap();
            if input != "-" {
                for byte in decode_fixture_hex(input) {
                    terminal.advance(&[byte]);
                }
            }
            let screen = terminal.snapshot();
            for (key, expected) in [
                (TerminalKey::Enter, return_keys),
                (TerminalKey::Backspace, backspace_keys),
            ] {
                assert_eq!(expected.split(',').count(), 8);
                for (mask, hex) in expected.split(',').enumerate() {
                    let modifiers = KeyModifiers {
                        shift: mask & 1 != 0,
                        alt: mask & 2 != 0,
                        control: mask & 4 != 0,
                    };
                    assert_eq!(
                        screen.encode_key(key, modifiers),
                        Some(decode_fixture_hex(hex)),
                        "{profile:?} {key:?} {modifiers:?}, step={input}"
                    );
                }
            }
        }
    }
}

#[test]
fn ansi_home_and_end_follow_explicit_keypad_selection() {
    for profile in ANSI_PROFILES {
        let dec_navigation = matches!(
            profile,
            TerminalProfile::Vt220
                | TerminalProfile::Vt320
                | TerminalProfile::Vt420
                | TerminalProfile::Vt520
                | TerminalProfile::Cterm
        );
        let c1_supported =
            dec_navigation || matches!(profile, TerminalProfile::SunCde | TerminalProfile::ScoAnsi);
        for eight_bit in [false, true]
            .into_iter()
            .take(1 + usize::from(c1_supported))
        {
            let mut terminal = Terminal::with_profile(12, 4, profile);
            if eight_bit {
                terminal.advance(b"\x1b G");
            }
            let inputs: &[&[u8]] = &[b"", b"\x1b[?1h", b"\x1b=", b"\x1b[?1l", b"\x1b>"];
            for (stage, input) in inputs.iter().enumerate() {
                terminal.advance(input);
                let screen = terminal.snapshot();
                for (key, letter, number) in [
                    (TerminalKey::Home, b'H', b'1'),
                    (TerminalKey::End, b'F', b'4'),
                ] {
                    let dec_default = dec_navigation && stage < 2;
                    for mask in 0..8 {
                        let modifiers = KeyModifiers {
                            shift: mask & 1 != 0,
                            alt: mask & 2 != 0,
                            control: mask & 4 != 0,
                        };
                        let modified = !modifiers.alt && mask != 0;
                        let ss3 = matches!(stage, 2 | 3) && !modified;
                        let mut expected = Vec::new();
                        if modifiers.alt {
                            expected.push(0x1b);
                        }
                        if eight_bit {
                            expected.push(if ss3 { 0x8f } else { 0x9b });
                        } else {
                            expected.extend([0x1b, if ss3 { b'O' } else { b'[' }]);
                        }
                        if dec_default {
                            expected.push(number);
                        } else if modified {
                            expected.push(b'1');
                        }
                        if modified {
                            expected.extend([b';', b'0' + 1 + mask]);
                        }
                        expected.push(if dec_default { b'~' } else { letter });
                        assert_eq!(
                            screen.encode_key(key, modifiers),
                            Some(expected),
                            "{profile:?} {key:?} {modifiers:?}, eight-bit={eight_bit}, stage={stage}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn ansi_keypad_arrows_follow_keypad_mode_with_modifiers() {
    let arrows = [
        (TerminalKey::KeypadUp, b'A'),
        (TerminalKey::KeypadDown, b'B'),
        (TerminalKey::KeypadRight, b'C'),
        (TerminalKey::KeypadLeft, b'D'),
    ];
    for profile in ANSI_PROFILES {
        let eight_bit_supported = !matches!(
            profile,
            TerminalProfile::Xterm | TerminalProfile::Vt100 | TerminalProfile::Vt102
        );
        for eight_bit in [false, true]
            .into_iter()
            .take(1 + usize::from(eight_bit_supported))
        {
            let mut terminal = Terminal::with_profile(12, 4, profile);
            if eight_bit {
                terminal.advance(b"\x1b G");
            }
            for (cursor, keypad) in [(false, false), (false, true), (true, true), (true, false)] {
                terminal.advance(if cursor { b"\x1b[?1h" } else { b"\x1b[?1l" });
                terminal.advance(if keypad { b"\x1b=" } else { b"\x1b>" });
                let screen = terminal.snapshot();
                for (key, suffix) in arrows {
                    for mask in 0..8 {
                        let modifiers = KeyModifiers {
                            shift: mask & 1 != 0,
                            alt: mask & 2 != 0,
                            control: mask & 4 != 0,
                        };
                        let mut expected = Vec::new();
                        if modifiers.alt {
                            expected.push(0x1b);
                        }
                        if eight_bit {
                            expected.push(if keypad { 0x8f } else { 0x9b });
                        } else {
                            expected.extend([0x1b, if keypad { b'O' } else { b'[' }]);
                        }
                        expected.push(suffix);
                        assert_eq!(
                            screen.encode_key(key, modifiers),
                            Some(expected),
                            "{profile:?} {key:?} {modifiers:?}, eight-bit={eight_bit}, cursor={cursor}, keypad={keypad}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn legacy_keypad_arrows_have_independent_modifier_bindings() {
    let ansi = [
        TerminalProfile::Hp2392,
        TerminalProfile::Hp70092,
        TerminalProfile::Tvi910,
        TerminalProfile::Tvi920,
    ];
    let native = [
        TerminalProfile::Tvi925,
        TerminalProfile::Wy50,
        TerminalProfile::Wy60,
        TerminalProfile::Wy160,
    ];
    for line in include_str!("fixtures/sithtermfx/legacy-keypad-arrows.tsv").lines() {
        let [family, key, flags, expected] =
            <[_; 4]>::try_from(line.split('\t').collect::<Vec<_>>()).unwrap();
        let profiles = match family {
            "ansi" => ansi,
            "native" => native,
            _ => panic!("Unknown keypad family {family}"),
        };
        let key = match key {
            "left" => TerminalKey::KeypadLeft,
            "right" => TerminalKey::KeypadRight,
            "up" => TerminalKey::KeypadUp,
            "down" => TerminalKey::KeypadDown,
            _ => panic!("Unknown keypad key {key}"),
        };
        let modifiers = KeyModifiers {
            alt: flags.contains('a'),
            control: flags.contains('c'),
            shift: flags.contains('s'),
        };
        for profile in profiles {
            let screen = Terminal::with_profile(12, 4, profile).snapshot();
            let mut actual = String::new();
            append_hex(&mut actual, &screen.encode_key(key, modifiers).unwrap());
            assert_eq!(actual, expected, "{profile:?}: {line}");
        }
    }
}

#[test]
fn legacy_navigation_and_function_keys_match_the_pinned_reference() {
    for line in include_str!("fixtures/sithtermfx/legacy-navigation-keys.tsv").lines() {
        let mut fields = line.split('\t');
        let profile = TerminalProfile::from_term_name(fields.next().unwrap()).unwrap();
        let label = fields.next().unwrap();
        let key = match label {
            "up" => TerminalKey::Up,
            "down" => TerminalKey::Down,
            "left" => TerminalKey::Left,
            "right" => TerminalKey::Right,
            "home" => TerminalKey::Home,
            "end" => TerminalKey::End,
            "insert" => TerminalKey::Insert,
            "delete" => TerminalKey::Delete,
            "page-up" => TerminalKey::PageUp,
            "page-down" => TerminalKey::PageDown,
            "enter" => TerminalKey::Enter,
            "backspace" => TerminalKey::Backspace,
            "tab" => TerminalKey::Tab,
            _ => TerminalKey::Function(label.strip_prefix('f').unwrap().parse().unwrap()),
        };
        let common = fields.next().unwrap();
        let mac = fields.next().unwrap_or(common);
        assert!(fields.next().is_none(), "{line}");
        let expected = if cfg!(target_os = "macos") {
            mac
        } else {
            common
        };
        let mut expected = expected.split(',');
        let screen = Terminal::with_profile(12, 4, profile).snapshot();
        for mask in 0..8 {
            let modifiers = KeyModifiers {
                shift: mask & 1 != 0,
                alt: mask & 2 != 0,
                control: mask & 4 != 0,
            };
            let hex = expected.next().unwrap();
            let bytes = (hex != "-").then(|| decode_fixture_hex(hex));
            assert_eq!(
                screen.encode_key(key, modifiers),
                bytes,
                "{profile:?} {key:?} {modifiers:?}"
            );
        }
        assert!(expected.next().is_none(), "{line}");
    }
}

#[test]
fn ansi_conformance_selectors_match_the_pinned_reference() {
    let input = include_bytes!("fixtures/sithtermfx/ansi-conformance.bin");
    let expected =
        include_str!("fixtures/sithtermfx/ansi-conformance.expected.txt").replace("\r\n", "\n");
    for profile in ANSI_PROFILES {
        for strict in [false, true] {
            for chunk_size in [1, 7, input.len()] {
                let mut terminal = Terminal::with_profile(12, 3, profile);
                terminal.set_strict_escape_filter(strict);
                for chunk in input.chunks(chunk_size) {
                    terminal.advance(chunk);
                }
                let screen = terminal.snapshot();
                let mut actual = format!(
                    "size={}x{}\ncursor={},{}\ninverse={}",
                    screen.columns,
                    screen.rows,
                    screen.cursor.column,
                    screen.cursor.row,
                    screen.row(0).unwrap()[2].style.inverse,
                );
                let modifiers = KeyModifiers::default();
                let cursor_key = screen
                    .encode_key(TerminalKey::Up, modifiers)
                    .unwrap_or_else(|| {
                        assert_eq!(profile, TerminalProfile::Xterm);
                        // The Xterm front end uses this mode to choose CSI or SS3.
                        let prefix = if terminal.application_cursor_keys() {
                            b'O'
                        } else {
                            b'['
                        };
                        vec![0x1b, prefix, b'A']
                    });
                actual.push_str("\ncursorKey=");
                append_hex(&mut actual, &cursor_key);
                actual.push_str("\nkeypadKey=");
                append_hex(
                    &mut actual,
                    &screen.encode_key(TerminalKey::KeypadUp, modifiers).unwrap(),
                );
                actual.push_str("\nreply=");
                append_hex(&mut actual, &terminal.take_responses());
                actual.push_str("\nscreen:\n");
                for row in 0..screen.rows {
                    writeln!(actual, "{}", row_text(screen.row(row).unwrap()).trim_end()).unwrap();
                }
                assert_eq!(
                    actual, expected,
                    "{profile:?}, strict={strict}, chunk size {chunk_size}"
                );
            }
        }
    }
}

#[test]
fn ansi_conformance_selectors_preserve_dec_control_width_and_non_ansi_dispatch() {
    let mut dec = Terminal::with_profile(12, 3, TerminalProfile::Vt220);
    for &byte in b"\x1b*0\x1b}\xf1\x1b L\xf1\x1b}\x1b N\xf1\x1b M\xf1\x1b G\x1b L\x1b[6n" {
        dec.advance(&[byte]);
    }
    assert_eq!(row_text(dec.snapshot().row(0).unwrap()).trim_end(), "─ñ─ñ");
    assert_eq!(dec.take_responses(), b"\x9b1;5R");

    for profile in [
        TerminalProfile::Hp2392,
        TerminalProfile::Hp70092,
        TerminalProfile::Wy50,
        TerminalProfile::Tvi910,
    ] {
        let mut terminal = Terminal::with_profile(12, 3, profile);
        for &byte in b"A\x1b LB\x1b MC\x1b ND" {
            terminal.advance(&[byte]);
        }
        assert_eq!(
            row_text(terminal.snapshot().row(0).unwrap()).trim_end(),
            "ALBMCND",
            "{profile:?}"
        );
    }
}

#[test]
fn alternate_page_lifecycle_matches_the_pinned_reference() {
    let steps: Vec<_> = include_str!("fixtures/sithtermfx/ansi-alternate-pages.tsv")
        .lines()
        .map(|step| {
            let (label, hex) = step.split_once('\t').unwrap();
            let bytes: Vec<_> = hex
                .as_bytes()
                .chunks(2)
                .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
                .collect();
            (label, bytes)
        })
        .collect();
    let expected =
        include_str!("fixtures/sithtermfx/ansi-alternate-pages.expected.txt").replace("\r\n", "\n");
    for profile in ANSI_PROFILES {
        for chunk_size in [1, 7, usize::MAX] {
            let mut terminal = Terminal::with_profile(12, 3, profile);
            let mut actual = String::new();
            for (label, bytes) in &steps {
                for chunk in bytes.chunks(chunk_size) {
                    terminal.advance(chunk);
                }
                let screen = terminal.snapshot();
                let history = (0..screen.scrollback_lines)
                    .map(|row| {
                        row_text(&terminal.history_line(row).unwrap())
                            .trim_end()
                            .to_owned()
                    })
                    .collect::<Vec<_>>()
                    .join("|");
                let visible = (0..screen.rows)
                    .map(|row| row_text(screen.row(row).unwrap()).trim_end().to_owned())
                    .collect::<Vec<_>>()
                    .join("|");
                writeln!(
                    actual,
                    "{label} alternate={} inverse={} history=[{history}] screen=[{visible}]",
                    screen.alternate_screen,
                    screen.row(0).unwrap()[0].style.inverse,
                )
                .unwrap();
            }
            assert_eq!(actual, expected, "{profile:?}, chunk size {chunk_size}");
        }
    }
}

fn append_hex(output: &mut String, bytes: &[u8]) {
    for byte in bytes {
        write!(output, "{byte:02x}").unwrap();
    }
}

fn row_text(cells: &[Cell]) -> String {
    cells
        .iter()
        .map(|cell| {
            let text = cell.text.as_str();
            if text.is_empty() { " " } else { text }
        })
        .collect()
}

fn append_styled_row(output: &mut String, cells: &[Cell]) {
    let text = row_text(cells);
    output.push_str(text.trim_end_matches(' '));
    output.push('|');
    for cell in cells {
        output.push(match (cell.style.inverse, cell.style.underline) {
            (false, false) => '.',
            (true, false) => 'I',
            (false, true) => 'U',
            (true, true) => 'B',
        });
    }
    output.push('\n');
}
