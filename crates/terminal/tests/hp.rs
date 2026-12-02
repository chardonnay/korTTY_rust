use std::fmt::Write;

use kortty_terminal::{
    Cell, Color, Hp2392Input, KeyModifiers, ScreenSnapshot, Terminal, TerminalKey, TerminalProfile,
    TextEncoding,
};

fn feed(terminal: &mut Terminal, bytes: &[u8]) {
    for byte in bytes {
        terminal.advance(std::slice::from_ref(byte));
    }
}

fn line(screen: &ScreenSnapshot, row: u16) -> String {
    line_text(screen.row(row).unwrap())
}

fn line_text(cells: &[Cell]) -> String {
    cells
        .iter()
        .map(|cell| {
            if cell.text.is_empty() {
                " "
            } else {
                cell.text.as_str()
            }
        })
        .collect()
}

fn decode_hex(hex: &str) -> Vec<u8> {
    let (pairs, remainder) = hex.as_bytes().as_chunks::<2>();
    assert!(remainder.is_empty());
    pairs
        .iter()
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

#[test]
fn hp2392_addressing_enhancements_and_softkey_replay_survive_split_input() {
    let mut terminal = Terminal::with_profile(16, 5, TerminalProfile::Hp2392);
    feed(&mut terminal, include_bytes!("fixtures/hp/hp2392.bin"));
    let screen = terminal.snapshot();
    assert_eq!(line(&screen, 0).trim_end(), "header");
    assert_eq!(line(&screen, 1).trim_end(), "  Under");
    assert_eq!(line(&screen, 3).trim_end(), " KEY! !      ?");
    assert!(
        screen.row(1).unwrap()[2..7]
            .iter()
            .all(|cell| cell.style.underline)
    );
    assert!(
        screen.row(3).unwrap()[7..13]
            .iter()
            .all(|cell| cell.style.hidden && cell.text == " ")
    );
    assert!(!screen.row(3).unwrap()[13].style.hidden);
    assert!(terminal.take_responses().is_empty());
    feed(&mut terminal, b"\x1b&a0R\x1b&a2C3");
    assert_eq!(line(&terminal.snapshot(), 0).trim_end(), "he3der");
}

#[test]
fn hp70092_switches_ansi_mode_and_answers_device_status() {
    let mut terminal = Terminal::with_profile(16, 4, TerminalProfile::Hp70092);
    feed(&mut terminal, include_bytes!("fixtures/hp/hp70092.bin"));
    let screen = terminal.snapshot();
    assert_eq!(line(&screen, 0).trim_end(), "HP");
    assert_eq!(line(&screen, 1).trim_end(), "   ANSIN!");
    let row = screen.row(1).unwrap();
    for cell in &row[3..7] {
        assert_eq!(cell.style.foreground, Color::Indexed(1));
        assert_eq!(cell.style.background, Color::Indexed(4));
        assert!(cell.style.bold);
    }
    assert!(row[7].style.underline);
    assert!(!row[8].style.underline);
    assert!(!screen.cursor.visible);
    assert_eq!(terminal.take_responses(), b"\x1b[0n\x1b[2;8R");
    feed(&mut terminal, b"\x1b[5n\x1b[3;1HQ");
    assert!(terminal.take_responses().is_empty());
    assert_eq!(line(&terminal.snapshot(), 1).trim_end(), "   ANSIN!Q");
}

#[test]
fn hp70092_ansi_private_modes_use_the_first_parameter() {
    let streams = include_str!("fixtures/hp/hp70092-private-modes.tsv");
    let expected = include_str!("fixtures/hp/hp70092-private-modes.after.txt");
    assert_eq!(streams.lines().count(), expected.lines().count());
    for (stream, expected) in streams.lines().zip(expected.lines()) {
        let (label, commands) = stream.split_once('\t').unwrap();
        let mut input = b"\x1b)".to_vec();
        for command in commands.split(',') {
            input.extend_from_slice(b"\x1b[?");
            input.extend_from_slice(command.as_bytes());
        }
        input.extend_from_slice(b"0123456789abXY\x1b[6n");
        assert_hp70092_ansi_capture(label, &input, expected);
    }
}

#[test]
fn hp70092_ansi_parses_parameters_and_addresses() {
    let streams = include_str!("fixtures/hp/hp70092-ansi-parser.tsv");
    let expected = include_str!("fixtures/hp/hp70092-ansi-parser.after.txt");
    assert_eq!(streams.lines().count(), expected.lines().count());
    for (stream, expected) in streams.lines().zip(expected.lines()) {
        let (label, commands) = stream.split_once('\t').unwrap();
        let mut input = b"\x1b)ABCD".to_vec();
        for command in commands.split(',') {
            input.extend_from_slice(b"\x1b[");
            input.extend_from_slice(command.as_bytes());
        }
        assert_hp70092_ansi_capture(label, &input, expected);
    }
}

fn assert_hp70092_ansi_capture(label: &str, input: &[u8], expected: &str) {
    for chunk_size in [1, 7, input.len()] {
        let mut terminal = Terminal::with_profile(12, 4, TerminalProfile::Hp70092);
        for chunk in input.chunks(chunk_size) {
            terminal.advance(chunk);
        }
        let screen = terminal.snapshot();
        let visible = (0..screen.rows)
            .map(|row| line(&screen, row).trim_end().to_owned())
            .collect::<Vec<_>>()
            .join("|");
        let actual = format!(
            "{label} visible={} cursor={},{} reply={} screen=[{visible}]",
            screen.cursor.visible,
            screen.cursor.row,
            screen.cursor.column,
            hex(&terminal.take_responses())
        );
        assert_eq!(actual, expected, "{label}, chunk size {chunk_size}");
    }
}

#[test]
fn hp70092_ansi_keeps_the_first_sixteen_parameters() {
    let streams = include_str!("fixtures/hp/hp70092-ansi-parameters.tsv");
    for stream in streams.lines() {
        let (label, parameters) = stream.split_once('\t').unwrap();
        let input = format!("\x1b)\x1b[{parameters}mA\x1b[0mB\x1b[6n");
        for chunk_size in [1, 7, input.len()] {
            let mut terminal = Terminal::with_profile(12, 4, TerminalProfile::Hp70092);
            for chunk in input.as_bytes().chunks(chunk_size) {
                terminal.advance(chunk);
            }
            let screen = terminal.snapshot();
            let row = screen.row(0).unwrap();
            assert_eq!(line(&screen, 0).trim_end(), "AB", "{label}");
            assert!(row[0].style.bold, "{label}, chunk size {chunk_size}");
            assert_eq!(row[0].style.foreground, Color::Indexed(1), "{label}");
            assert_eq!(row[0].style.background, Color::Default, "{label}");
            assert_eq!(row[1].style, Default::default(), "{label}");
            assert_eq!(terminal.take_responses(), b"\x1b[1;3R", "{label}");
        }
    }
}

#[test]
fn hp2392_memory_lock_limits_scrolling_and_unlock_resets_it() {
    let mut terminal = Terminal::with_profile(6, 4, TerminalProfile::Hp2392);
    feed(
        &mut terminal,
        b"head\r\nlock\r\none\r\ntwo\x1b&a1R\x1b`\x1b&a3R\r\nnew",
    );
    let screen = terminal.snapshot();
    assert_eq!(line(&screen, 0).trim_end(), "head");
    assert_eq!(line(&screen, 1).trim_end(), "lock");
    assert_eq!(line(&screen, 2).trim_end(), "two");
    assert_eq!(line(&screen, 3).trim_end(), "new");
    assert_eq!(terminal.hp2392_modes().unwrap().memory_lock_row, Some(1));
    feed(&mut terminal, b"\x1bb");
    assert_eq!(terminal.hp2392_modes().unwrap().memory_lock_row, None);
    let cursor = terminal.snapshot().cursor;
    assert_eq!((cursor.row, cursor.column), (0, 0));
    feed(&mut terminal, b"\x1bS");
    assert_eq!(line(&terminal.snapshot(), 0).trim_end(), "lock");
}

#[test]
fn hp_character_and_line_edits_remain_stream_operations() {
    let mut terminal = Terminal::with_profile(8, 4, TerminalProfile::Hp2392);
    feed(&mut terminal, b"ABCD\x1b&a1C\x1bP\x1bQX");
    assert_eq!(line(&terminal.snapshot(), 0).trim_end(), "AXCD");
    feed(&mut terminal, b"\x1b&a1R\rone\r\ntwo\x1b&a1R\x1bL");
    assert_eq!(line(&terminal.snapshot(), 2).trim_end(), "one");
    feed(&mut terminal, b"\x1bM");
    assert_eq!(line(&terminal.snapshot(), 1).trim_end(), "one");

    feed(
        &mut terminal,
        b"\x1bh\x1b1\x1bcKEEP\x1b2gone\x1b&a0C\x1b1\x1bK",
    );
    assert!(line(&terminal.snapshot(), 0).trim_end().is_empty());
    let modes = terminal.hp2392_modes().unwrap();
    assert!(modes.block_mode && modes.protect_mode);
    feed(&mut terminal, b"\x1b2\x1bd");
    let modes = terminal.hp2392_modes().unwrap();
    assert!(!modes.block_mode && !modes.protect_mode);
}

#[test]
fn hp_mode_streams_match_pinned_java_captures() {
    for (profile, input, expected) in [
        (
            TerminalProfile::Hp2392,
            include_bytes!("fixtures/hp/hp2392-modes.bin").as_slice(),
            include_str!("fixtures/hp/hp2392-modes.after.txt"),
        ),
        (
            TerminalProfile::Hp70092,
            include_bytes!("fixtures/hp/hp70092-modes.bin").as_slice(),
            include_str!("fixtures/hp/hp70092-modes.after.txt"),
        ),
    ] {
        let mut terminal = Terminal::with_profile(12, 4, profile);
        feed(&mut terminal, input);
        let snapshot = terminal.snapshot();
        let mut result = String::new();
        for row in 0..snapshot.rows {
            writeln!(&mut result, "row{row}={}", line(&snapshot, row).trim_end()).unwrap();
        }
        writeln!(
            &mut result,
            "cursor={},{}",
            snapshot.cursor.row, snapshot.cursor.column
        )
        .unwrap();
        if let Some(modes) = terminal.hp2392_modes() {
            let lock_row = modes
                .memory_lock_row
                .map_or_else(|| "-".into(), |row| row.to_string());
            writeln!(
                &mut result,
                "modes={},{},{lock_row}",
                modes.block_mode, modes.protect_mode,
            )
            .unwrap();
        } else {
            result.push_str("modes=-\n");
        }
        assert!(!terminal.hp2392_local_input(b"a", Hp2392Input::Text));
        writeln!(&mut result, "replies={}", hex(&terminal.take_responses())).unwrap();
        let keys = [
            TerminalKey::Enter,
            TerminalKey::Tab,
            TerminalKey::Backspace,
            TerminalKey::Function(1),
        ]
        .map(|key| hex(&snapshot.encode_key(key, KeyModifiers::default()).unwrap()));
        writeln!(&mut result, "keys={}", keys.join(",")).unwrap();
        assert_eq!(result, expected, "{profile:?}");
    }
}

#[test]
fn hp_stream_tabs_and_page_clears_match_the_pinned_capture() {
    let input = include_bytes!("fixtures/hp/hp-stream-operations.bin");
    let expected = include_str!("fixtures/hp/hp-stream-operations.after.txt");
    for profile in [TerminalProfile::Hp2392, TerminalProfile::Hp70092] {
        for chunk_size in [1, 7, input.len()] {
            let mut terminal = Terminal::with_profile(12, 4, profile);
            for chunk in input.chunks(chunk_size) {
                terminal.advance(chunk);
            }
            let screen = terminal.snapshot();
            let mut capture = String::new();
            for row in 0..screen.rows {
                writeln!(capture, "row{row}={}", line(&screen, row).trim_end()).unwrap();
            }
            writeln!(
                capture,
                "cursor={},{}",
                screen.cursor.row, screen.cursor.column
            )
            .unwrap();
            writeln!(capture, "history={}", screen.scrollback_lines).unwrap();
            for row in 0..screen.scrollback_lines {
                let cells = terminal.history_line(row).unwrap();
                let underline: String = cells
                    .iter()
                    .map(|cell| if cell.style.underline { 'U' } else { '.' })
                    .collect();
                writeln!(capture, "{}|{underline}", line_text(&cells).trim_end()).unwrap();
            }
            assert_eq!(capture, expected, "{profile:?}, chunk size {chunk_size}");
        }
    }
}

#[test]
fn hp_stream_edits_preserve_the_pending_right_margin() {
    let streams: Vec<_> = include_str!("fixtures/hp/hp-right-margin-edits.tsv")
        .lines()
        .map(|line| {
            let (label, hex) = line.split_once('\t').unwrap();
            (label, decode_hex(hex))
        })
        .collect();
    let expected =
        include_str!("fixtures/hp/hp-right-margin-edits.after.txt").replace("\r\n", "\n");
    for (profile, ansi) in [
        (TerminalProfile::Hp2392, false),
        (TerminalProfile::Hp70092, false),
        (TerminalProfile::Hp70092, true),
    ] {
        for chunk_size in [1, 7, usize::MAX] {
            let mut capture = String::new();
            for (label, bytes) in &streams {
                let mut terminal = Terminal::with_profile(12, 4, profile);
                if ansi {
                    feed(&mut terminal, b"\x1b)");
                }
                for chunk in bytes.chunks(chunk_size) {
                    terminal.advance(chunk);
                }
                let screen = terminal.snapshot();
                let visible = (0..screen.rows)
                    .map(|row| line(&screen, row).trim_end().to_owned())
                    .collect::<Vec<_>>()
                    .join("|");
                writeln!(
                    capture,
                    "{label} cursor={},{} wrapped={} underline={} screen=[{visible}]",
                    screen.cursor.row,
                    screen.cursor.column,
                    screen.wrapped_columns(1).is_some(),
                    screen.row(1).unwrap()[11].style.underline,
                )
                .unwrap();
            }
            assert_eq!(
                capture, expected,
                "{profile:?}, ANSI={ansi}, chunk size {chunk_size}"
            );
        }
    }
}

#[test]
fn hp_stream_cursor_and_line_edits_cross_scroll_margins_as_in_the_reference() {
    let streams: Vec<_> = include_str!("fixtures/hp/hp-scroll-region-edits.tsv")
        .lines()
        .map(|line| {
            let (label, stream) = line.split_once('\t').unwrap();
            let (profile, hex) = stream.split_once('\t').unwrap();
            let profile = match profile {
                "2392" => TerminalProfile::Hp2392,
                "70092" => TerminalProfile::Hp70092,
                _ => panic!("unknown HP fixture profile {profile}"),
            };
            (label, profile, decode_hex(hex))
        })
        .collect();
    let expected =
        include_str!("fixtures/hp/hp-scroll-region-edits.after.txt").replace("\r\n", "\n");
    for chunk_size in [1, 7, usize::MAX] {
        let mut capture = String::new();
        for (label, profile, bytes) in &streams {
            let mut terminal = Terminal::with_profile(12, 4, *profile);
            for chunk in bytes.chunks(chunk_size) {
                terminal.advance(chunk);
            }
            let screen = terminal.snapshot();
            let lock = terminal
                .hp2392_modes()
                .and_then(|mode| mode.memory_lock_row)
                .map_or_else(|| "-".to_owned(), |row| row.to_string());
            let history = (0..screen.scrollback_lines)
                .map(|row| {
                    line_text(&terminal.history_line(row).unwrap())
                        .trim_end()
                        .to_owned()
                })
                .collect::<Vec<_>>()
                .join("|");
            let visible = (0..screen.rows)
                .map(|row| line(&screen, row).trim_end().to_owned())
                .collect::<Vec<_>>()
                .join("|");
            writeln!(
                capture,
                "{label} cursor={},{} lock={lock} history=[{history}] screen=[{visible}]",
                screen.cursor.row, screen.cursor.column,
            )
            .unwrap();
        }
        assert_eq!(capture, expected, "chunk size {chunk_size}");
    }
}

#[test]
fn hp2392_hardware_block_mode_keeps_locked_row_controls() {
    let mut terminal = Terminal::with_profile(12, 4, TerminalProfile::Hp2392);
    feed(
        &mut terminal,
        b"head\r\nlock\r\none\r\ntwo\x1b&a3c1R\x1b`\x1b&k1B\x1b&a2c2R\x1bA",
    );
    let cursor = terminal.snapshot().cursor;
    assert_eq!((cursor.row, cursor.column), (2, 2));
    assert!(terminal.hp2392_modes().unwrap().block_mode);
    feed(&mut terminal, b"\x1b&a2c1R\x1bL");
    let screen = terminal.snapshot();
    assert_eq!(line(&screen, 1).trim_end(), "lock");
    assert_eq!(line(&screen, 2).trim_end(), "one");
    assert_eq!(line(&screen, 3).trim_end(), "two");
}

#[test]
fn hp2392_last_row_lock_updates_when_hardware_block_mode_changes() {
    let changes = b"\x1b&k1B\x1bS\x1b&a0c3Rfield\x1b&k0B\x1bS";
    for chunk_size in [1, changes.len()] {
        let mut terminal = Terminal::with_profile(12, 4, TerminalProfile::Hp2392);
        terminal.advance(b"header\r\nlocked\r\nthird\r\nbottom\x1b`");
        for chunk in changes.chunks(chunk_size) {
            terminal.advance(chunk);
        }
        let screen = terminal.snapshot();
        assert_eq!(line(&screen, 2).trim_end(), "third");
        assert_eq!(line(&screen, 3).trim_end(), "field");
        let modes = terminal.hp2392_modes().unwrap();
        assert!(!modes.block_mode);
        assert_eq!(modes.memory_lock_row, Some(3));
    }
}

#[test]
fn hp2392_last_row_lock_survives_grid_resize() {
    let mut terminal = Terminal::with_profile(12, 4, TerminalProfile::Hp2392);
    terminal.advance(b"header\r\nlocked\r\nthird\r\nbottom\x1b`\x1b&a1c3R");
    terminal.resize(13, 4);
    assert_eq!(terminal.snapshot().cursor.row, 3);
    terminal.echo_serial_input(b"\n");
    let screen = terminal.snapshot();
    assert_eq!(line(&screen, 3).trim_end(), "bottom");
    assert_eq!(screen.scrollback_lines, 0);

    terminal.resize(13, 5);
    terminal.advance(b"\x1b&a0c4Rfree\x1bS");
    let screen = terminal.snapshot();
    assert_eq!(line(&screen, 3).trim_end(), "bottom");
    assert!(line(&screen, 4).trim_end().is_empty());
}

#[test]
fn hp_stream_cursor_motion_preserves_the_virtual_right_margin() {
    assert_shared_stream_captures(
        include_str!("fixtures/hp/hp-virtual-cursor.tsv"),
        include_str!("fixtures/hp/hp-virtual-cursor.after.txt"),
    );
}

#[test]
fn hp_stream_erase_saved_lines_clears_the_visible_page() {
    let streams = include_str!("fixtures/hp/hp-clear-history.tsv");
    let expected = include_str!("fixtures/hp/hp-clear-history.after.txt");
    assert_eq!(streams.lines().count(), expected.lines().count());
    for (stream, expected) in streams.lines().zip(expected.lines()) {
        let (label, stream) = stream.split_once('\t').unwrap();
        let (rows, hex_input) = stream.split_once('\t').unwrap();
        let rows = rows.parse().unwrap();
        let input = decode_hex(hex_input);
        for (profile, ansi) in [
            (TerminalProfile::Hp2392, false),
            (TerminalProfile::Hp70092, false),
            (TerminalProfile::Hp70092, true),
        ] {
            for chunk_size in [1, 7, input.len()] {
                let mut terminal = Terminal::with_profile(12, rows, profile);
                if ansi {
                    terminal.advance(b"\x1b)");
                }
                for chunk in input.chunks(chunk_size) {
                    terminal.advance(chunk);
                }
                let screen = terminal.snapshot();
                let visible = (0..screen.rows)
                    .map(|row| line(&screen, row).trim_end().to_owned())
                    .collect::<Vec<_>>()
                    .join("|");
                let history = (0..screen.scrollback_lines)
                    .map(|row| {
                        line_text(&terminal.history_line(row).unwrap())
                            .trim_end()
                            .to_owned()
                    })
                    .collect::<Vec<_>>()
                    .join("|");
                let actual = format!(
                    "{label} cursor={},{} reply={} screen=[{visible}] history=[{history}]",
                    screen.cursor.row,
                    screen.cursor.column,
                    hex(&terminal.take_responses()),
                );
                assert_eq!(
                    actual, expected,
                    "{profile:?}, ANSI={ansi}, chunk size {chunk_size}"
                );
            }
        }
    }
}

#[test]
fn hp_stream_softkeys_count_utf16_units_and_replay_text() {
    // The Java capture keeps a trailing wide-cell marker that Rust trims.
    let expected = include_str!("fixtures/hp/hp-softkey-text.after.txt").replace("\u{e000}|", "|");
    assert_shared_stream_captures(include_str!("fixtures/hp/hp-softkey-text.tsv"), &expected);

    for profile in [TerminalProfile::Hp2392, TerminalProfile::Hp70092] {
        let mut serial = Terminal::with_profile_and_encoding(12, 4, profile, TextEncoding::Latin1);
        feed(&mut serial, b"\x1b&f1a1d\xc31L\xe9\x1bp");
        assert_eq!(line(&serial.snapshot(), 0).trim_end(), "é");

        let mut malformed = Terminal::with_profile(12, 4, profile);
        feed(&mut malformed, b"\x1b&f1a1L\xc3\x1bpX");
        assert_eq!(line(&malformed.snapshot(), 0).trim_end(), "�X");
    }
}

fn assert_shared_stream_captures(streams: &str, expected: &str) {
    assert_eq!(streams.lines().count(), expected.lines().count());
    for (stream, expected) in streams.lines().zip(expected.lines()) {
        let (label, stream) = stream.split_once('\t').unwrap();
        let (mode, input) = stream.split_once('\t').unwrap();
        assert!(matches!(mode, "shared" | "ansi"));
        let bytes = decode_hex(input);
        for (profile, ansi) in [
            (TerminalProfile::Hp2392, false),
            (TerminalProfile::Hp70092, false),
            (TerminalProfile::Hp70092, true),
        ] {
            if mode == "ansi" && !ansi {
                continue;
            }
            for chunk_size in [1, 7, bytes.len()] {
                let mut terminal = Terminal::with_profile(12, 4, profile);
                if ansi {
                    feed(&mut terminal, b"\x1b)");
                }
                for chunk in bytes.chunks(chunk_size) {
                    terminal.advance(chunk);
                }
                let screen = terminal.snapshot();
                let visible = (0..screen.rows)
                    .map(|row| line(&screen, row).trim_end().to_owned())
                    .collect::<Vec<_>>()
                    .join("|");
                let actual = format!(
                    "{label} cursor={},{} reply={} screen=[{visible}]",
                    screen.cursor.row,
                    screen.cursor.column,
                    hex(&terminal.take_responses()),
                );
                assert_eq!(
                    actual, expected,
                    "{profile:?}, ANSI={ansi}, chunk size {chunk_size}"
                );
            }
        }
    }
}

const ENTER: Hp2392Input = Hp2392Input::Key { enter: true };
const KEY: Hp2392Input = Hp2392Input::Key { enter: false };

#[test]
fn hp2392a_format_edits_only_fields_and_submits_hidden_data_without_showing_it() {
    let mut terminal = Terminal::with_profile(24, 4, TerminalProfile::Hp2392);
    feed(
        &mut terminal,
        b"\x1b&k1B\x1b&s1HNAME:\x1b[    \x1b] KEEP\r\nPIN: \x1b[\x1b&dS   \x1b&d@\x1b] LOCK\x1bW",
    );
    let screen = terminal.snapshot();
    assert_eq!((screen.cursor.row, screen.cursor.column), (0, 5));
    assert!(terminal.hp2392_local_input(b"Al", Hp2392Input::Text));
    assert!(terminal.hp2392_local_input(b"\x1bD", KEY));
    assert!(terminal.hp2392_local_input(b"\x1bQ", KEY));
    assert!(terminal.hp2392_local_input(b"X", KEY));
    assert!(terminal.hp2392_local_input(b"\x1bQ", KEY));
    assert!(terminal.hp2392_local_input(b"\t", KEY));
    assert!(terminal.hp2392_local_input(b"42", Hp2392Input::Text));
    assert!(terminal.hp2392_local_input(b"\r", Hp2392Input::Text));
    assert!(terminal.take_responses().is_empty());

    let screen = terminal.snapshot();
    assert_eq!(line(&screen, 0).trim_end(), "NAME:AXl  KEEP");
    assert_eq!(line(&screen, 1).trim_end(), "PIN:     LOCK");
    assert!(
        screen.row(1).unwrap()[5..7]
            .iter()
            .all(|cell| cell.style.hidden && cell.text == " ")
    );
    assert!(terminal.search("42", false).matches.is_empty());
    assert!(terminal.hp2392_local_input(b"\x1b[Z", KEY));
    assert!(terminal.hp2392_local_input(b"\r", ENTER));
    assert_eq!(terminal.take_responses(), b"42 \r");

    assert!(terminal.hp2392_local_input(b"\x1bh", KEY));
    assert!(terminal.hp2392_local_input(b"Q", KEY));
    assert_eq!(line(&terminal.snapshot(), 0).trim_end(), "NAME:QXl  KEEP");
    feed(&mut terminal, b"\x1b&k0B\x1bX");
    assert!(!terminal.hp2392_local_input(b"a", KEY));
}

#[test]
fn hp2392a_block_page_and_line_use_documented_host_handshake() {
    let mut terminal = Terminal::with_profile(20, 4, TerminalProfile::Hp2392);
    feed(
        &mut terminal,
        b"\x1b&k1B\x1b&s1DA:\x1b[FIRST\x1b] N\r\nB:\x1b{SECOND\x1b] M\x1bW",
    );
    assert!(terminal.hp2392_local_input(b"\r", ENTER));
    assert!(terminal.hp2392_local_input(b"x", KEY));
    assert!(terminal.take_responses().is_empty());
    feed(&mut terminal, b"\x11");
    assert_eq!(terminal.take_responses(), b"\x12");
    feed(&mut terminal, b"\x11");
    assert_eq!(terminal.take_responses(), b"FIRST\x1fSECOND\x1e");

    feed(&mut terminal, b"\x1b&s0D\x1bW\x11");
    assert!(terminal.take_responses().is_empty());
    assert!(terminal.hp2392_local_input(b"\r", ENTER));
    assert_eq!(terminal.take_responses(), b"\x12\r");
    feed(&mut terminal, b"\x11");
    assert_eq!(terminal.take_responses(), b"FIRST\r");
}

#[test]
fn hp2392a_clear_resize_and_mode_exit_do_not_submit_stale_form_data() {
    let mut terminal = Terminal::with_profile(20, 4, TerminalProfile::Hp2392);
    feed(&mut terminal, b"\x1b&k1BP:\x1b[abc\x1b] KEEP\x1bW\x1bK");
    assert_eq!(line(&terminal.snapshot(), 0).trim_end(), "P:    KEEP");
    assert!(terminal.hp2392_local_input(b"\r", ENTER));
    feed(&mut terminal, b"\x11\x1b&k0B\x11");
    assert_eq!(terminal.take_responses(), b"\x12\r");
    assert!(!terminal.hp2392_local_input(b"\r", ENTER));
    feed(&mut terminal, b"\x1b&k1B\x1b&s1H");
    terminal.resize(19, 4);
    assert!(terminal.hp2392_local_input(b"\r", ENTER));
    assert_eq!(terminal.take_responses(), b"\x1e\r");
}

#[test]
fn hp2392a_field_wrap_and_record_terminator_follow_the_manual() {
    let mut terminal = Terminal::with_profile(6, 2, TerminalProfile::Hp2392);
    feed(
        &mut terminal,
        b"\x1b&k1B\x1b&s1HF:\x1b[  \x1b] !\r\nLAST:\x1b[\x1bW",
    );
    assert!(terminal.hp2392_local_input(b"12X3", Hp2392Input::Text));
    assert_eq!(line(&terminal.snapshot(), 0), "F:32 !");
    assert_eq!(line(&terminal.snapshot(), 1), "LAST:X");

    feed(&mut terminal, b"\x1bW\x1bC\x1e\x1bW\x1b&k1A");
    assert!(terminal.hp2392_local_input(b"\r", ENTER));
    assert_eq!(terminal.take_responses(), b"3\x1e\r\n");
    let cursor = terminal.snapshot().cursor;
    assert_eq!((cursor.row, cursor.column), (0, 4));
}

fn hex(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(2 * bytes.len());
    for byte in bytes {
        write!(&mut output, "{byte:02x}").unwrap();
    }
    output
}

#[test]
fn malformed_sequences_and_recursive_softkeys_recover_without_host_side_effects() {
    let mut terminal = Terminal::with_profile(16, 4, TerminalProfile::Hp70092);
    terminal.set_clipboard_protocol_enabled(true);
    feed(&mut terminal, b"\x1b&f1a2L\x1bp\x1bpOK");
    feed(
        &mut terminal,
        b"\x1b]52;c;Zm9v\x07\x1b]5522;type=read\x1b\\",
    );
    feed(&mut terminal, b"\x1b)\x1b[");
    for _ in 0..300 {
        terminal.advance(b"9");
    }
    feed(&mut terminal, b"m\x1b&a1c1R\xc3\xa9!\x1b&a12\x18X");
    let screen = terminal.snapshot();
    assert_eq!(line(&screen, 0).trim_end(), "OK");
    assert_eq!(line(&screen, 1).trim_end(), " é!X");
    assert!(!screen.row(1).unwrap()[1].style.bold);
    assert!(terminal.take_responses().is_empty());
    assert!(terminal.take_clipboard_requests().is_empty());
}

#[test]
fn hp_modified_arrows_use_the_platform_bindings_on_both_profiles() {
    for profile in [TerminalProfile::Hp2392, TerminalProfile::Hp70092] {
        let snapshot = Terminal::with_profile(80, 24, profile).snapshot();
        for line in include_str!("fixtures/hp/hp-modified-arrows.tsv").lines() {
            let [key, flags, windows, linux, mac] =
                <[_; 5]>::try_from(line.split('\t').collect::<Vec<_>>()).unwrap();
            let key = match key {
                "left" => TerminalKey::Left,
                "right" => TerminalKey::Right,
                "up" => TerminalKey::Up,
                "down" => TerminalKey::Down,
                "tab" => TerminalKey::Tab,
                _ => panic!("Unknown HP key {key}"),
            };
            let modifiers = KeyModifiers {
                alt: flags.contains('a'),
                control: flags.contains('c'),
                shift: flags.contains('s'),
            };
            let expected = if cfg!(target_os = "macos") {
                mac
            } else if cfg!(target_os = "windows") {
                windows
            } else {
                linux
            };
            let actual = snapshot.encode_key(key, modifiers).unwrap();
            assert_eq!(hex(&actual), expected, "{profile:?}: {line}");
        }
    }
}

#[test]
fn hp_keys_are_model_specific_and_do_not_fall_back_to_xterm_bytes() {
    let hp2392 = Terminal::with_profile(80, 24, TerminalProfile::Hp2392).snapshot();
    let hp70092 = Terminal::with_profile(80, 24, TerminalProfile::Hp70092).snapshot();
    let shift = KeyModifiers {
        shift: true,
        ..KeyModifiers::default()
    };
    for (key, expected) in [
        (TerminalKey::Up, b"\x1bA".as_slice()),
        (TerminalKey::End, b"\x1bF"),
        (TerminalKey::PageDown, b"\x1bT"),
        (TerminalKey::Enter, b"\r"),
        (TerminalKey::Backspace, b"\x08"),
        (TerminalKey::Keypad(2), b"2"),
        (TerminalKey::Function(8), b"\x1bw"),
    ] {
        assert_eq!(
            hp2392.encode_key(key, KeyModifiers::default()).as_deref(),
            Some(expected)
        );
        assert_eq!(
            hp70092.encode_key(key, KeyModifiers::default()).as_deref(),
            Some(expected)
        );
    }
    assert_eq!(
        hp2392
            .encode_key(TerminalKey::Function(8), shift)
            .as_deref(),
        Some(b"\x1bw".as_slice())
    );
    assert_eq!(
        hp70092
            .encode_key(TerminalKey::Function(8), shift)
            .as_deref(),
        Some(b"\x1bW".as_slice())
    );
    assert_eq!(
        hp70092.encode_key(TerminalKey::Tab, shift).as_deref(),
        Some(b"\x1b[Z".as_slice())
    );
    assert!(
        hp2392
            .encode_key(TerminalKey::Function(13), KeyModifiers::default())
            .is_none()
    );
}
