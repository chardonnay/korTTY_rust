package com.sithtermfx.core.emulator;

import com.sithtermfx.core.ArrayTerminalDataStream;
import com.sithtermfx.core.CursorShape;
import com.sithtermfx.core.HyperlinkStyle;
import com.sithtermfx.core.RequestOrigin;
import com.sithtermfx.core.Terminal;
import com.sithtermfx.core.TerminalOutputStream;
import com.sithtermfx.core.TextStyle;
import com.sithtermfx.core.input.InputEvent;
import com.sithtermfx.core.input.KeyEvent;
import com.sithtermfx.core.model.SithTerminal;
import com.sithtermfx.core.model.StyleState;
import com.sithtermfx.core.model.TerminalTextBuffer;
import com.sithtermfx.core.model.hyperlinks.LinkInfo;
import com.sithtermfx.core.util.BackBufferDisplay;
import com.sithtermfx.core.util.BackBufferTerminal;
import com.sithtermfx.core.util.PixelSize;
import com.sithtermfx.core.util.TestSession;
import com.sithtermfx.core.util.TermSize;
import org.junit.jupiter.api.Test;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.IdentityHashMap;
import java.util.List;

import static org.junit.jupiter.api.Assertions.assertEquals;

/** Records and verifies ANSI cursor motion against the pinned Java core. */
class DecTabReferenceReplayTest {
    private static final List<EmulationType> PROFILES = List.of(
            EmulationType.XTERM, EmulationType.VT100, EmulationType.VT102,
            EmulationType.VT220, EmulationType.VT320, EmulationType.VT420, EmulationType.VT520,
            EmulationType.SUN_CDE, EmulationType.SCOANSI, EmulationType.CTERM);

    @Test
    void screenAlignmentAndColumnModeMatchTheReference() throws IOException {
        var fixture = Path.of(System.getProperty("dec.reference.fixtures"), "ansi-display-alignment.tsv");
        var record = Boolean.getBoolean("dec.reference.record");
        var captured = new ArrayList<String>();
        var hex = HexFormat.of();
        for (var line : Files.readAllLines(fixture)) {
            var fields = line.split("\t", -1);
            int columns = Integer.parseInt(fields[1]);
            var stream = new String(hex.parseHex(fields[2]), StandardCharsets.US_ASCII);
            for (var profile : PROFILES) {
                var session = new TestSession(columns, 5);
                replay(profile, session, stream);
                var buffer = session.getTerminalTextBuffer();
                var snapshot = new StringBuilder(capture(session)).append("wraps=");
                for (int row = 0; row < buffer.getHeight(); row++) {
                    snapshot.append(buffer.getLine(row).isWrapped() ? '1' : '0');
                }
                snapshot.append("\nhistory:\n");
                for (int row = -buffer.getHistoryLinesCount(); row < 0; row++) {
                    snapshot.append(buffer.getLine(row).getText().stripTrailing()).append('\n');
                }
                var actual = hex.formatHex(snapshot.toString().getBytes(StandardCharsets.UTF_8));
                if (record && profile == EmulationType.XTERM) {
                    fields[3] = actual;
                }
                assertEquals(fields[3], actual, profile + " " + fields[0]);
            }
            captured.add(String.join("\t", fields));
        }
        if (record) {
            Files.write(fixture, captured);
        }
    }

    @Test
    void oscTitleUsesItsNumericCommand() throws IOException {
        var fixture = Path.of(System.getProperty("dec.reference.fixtures"), "ansi-osc-title.tsv");
        var cases = Files.readAllLines(fixture);
        for (var profile : PROFILES) {
            var session = new TestSession(40, 5);
            for (var entry : cases) {
                var fields = entry.split("\t", 2);
                replay(profile, session, "\033]" + fields[0] + "\007");
                assertEquals(fields[1], session.getDisplay().getWindowTitle(), profile + " " + fields[0]);
            }
        }
    }

    @Test
    void oscHyperlinksUseTheirNumericCommand() throws IOException {
        var fixture = Path.of(System.getProperty("dec.reference.fixtures"), "ansi-osc-hyperlink.tsv");
        var cases = Files.readAllLines(fixture);
        for (var profile : PROFILES) {
            var session = new TestSession(40, 5);
            var targets = new IdentityHashMap<LinkInfo, String>();
            session.getTextProcessing().setLinkInfoProvider(uri -> {
                var link = new LinkInfo(() -> {});
                targets.put(link, uri);
                return link;
            });
            for (int i = 0; i < cases.size(); i++) {
                var fields = cases.get(i).split("\t", 3);
                var marker = (char) ('A' + i);
                var terminator = fields[0].equals("BEL") ? "\007" : "\033\\";
                replay(profile, session, "\033]" + fields[1] + terminator + marker);
                var buffer = session.getTerminalTextBuffer();
                var style = buffer.getStyleAt(i, 0);
                var target = style instanceof HyperlinkStyle link ? targets.get(link.getLinkInfo()) : null;
                assertEquals(marker, buffer.getCharAt(i, 0), profile + " " + fields[1]);
                assertEquals(fields[2].equals("-") ? null : fields[2], target,
                        profile + " " + fields[1]);
            }
        }
    }

    @Test
    void tabStopsTrackTheFirstHiddenColumnAcrossResize() throws IOException {
        var fixture = Path.of(System.getProperty("dec.reference.fixtures"), "ansi-tab-stop-resize.tsv");
        for (var line : Files.readAllLines(fixture)) {
            var fields = line.split("\\t");
            var setup = new String(HexFormat.of().parseHex(fields[4]), StandardCharsets.US_ASCII);
            for (var profile : PROFILES) {
                var session = new TestSession(Integer.parseInt(fields[1]), 5);
                var terminal = session.getTerminal();
                replay(profile, session, setup);
                for (int step = 0; step < 2; step++) {
                    int width = Integer.parseInt(fields[2 + step]);
                    terminal.resize(new TermSize(width, 6 - step), RequestOrigin.User);
                    replay(profile, session, "\033[H\t\033[6n");
                    assertEquals("\033[1;" + fields[5 + step] + "R",
                            terminal.getOutputAndClear().toString(), profile + " " + fields[0] + " at " + width);
                }
            }
        }
    }

    @Test
    void cursorStyleUsesTheFirstNumericParameter() throws IOException {
        record StyleRequest(String request, CursorShape shape) {}
        var requests = List.of(
                new StyleRequest("", CursorShape.BLINK_BLOCK),
                new StyleRequest("0", CursorShape.BLINK_BLOCK),
                new StyleRequest("1", CursorShape.BLINK_BLOCK),
                new StyleRequest("2", CursorShape.STEADY_BLOCK),
                new StyleRequest("3", CursorShape.BLINK_UNDERLINE),
                new StyleRequest("4", CursorShape.STEADY_UNDERLINE),
                new StyleRequest("5", CursorShape.BLINK_VERTICAL_BAR),
                new StyleRequest(";6", CursorShape.STEADY_VERTICAL_BAR),
                new StyleRequest("0;6", CursorShape.BLINK_BLOCK),
                new StyleRequest("4;6", CursorShape.STEADY_UNDERLINE),
                new StyleRequest(";99", CursorShape.STEADY_UNDERLINE),
                new StyleRequest("7", CursorShape.STEADY_UNDERLINE));
        for (var profile : PROFILES) {
            var styles = new StyleState();
            var buffer = new TerminalTextBuffer(12, 4, styles);
            var terminal = new BackBufferTerminal(buffer, styles) {
                CursorShape observedShape;

                @Override
                public void cursorShape(CursorShape shape) {
                    observedShape = shape;
                }
            };
            for (var request : requests) {
                replay(profile, terminal, "\033[2;1HABCDEFGH\033[2;4H\033[" + request.request() + " q");
                var context = profile + " cursor style " + request.request();
                assertEquals(request.shape(), terminal.observedShape, context);
                // The pinned parser displays the space intermediate before stepping back.
                assertEquals(' ', buffer.getCharAt(3, 1), context);
                assertEquals(4, terminal.getCursorX(), context);
            }
        }
    }

    @Test
    void backspaceAtTheLeftEdgeCrossesTheHardRowWithOrWithoutMode45() throws IOException {
        for (var profile : PROFILES) {
            for (var mode : List.of("", "\033[?45h", "\033[?45l")) {
                var session = new TestSession(12, 5);
                replay(profile, session.getTerminal(), mode + "first\r\n\b");
                session.assertCursorPosition(12, 1);
            }
        }
    }

    @Test
    void backarrowModeLeavesTheJavaBindingAtDelete() throws IOException {
        for (var profile : PROFILES) {
            var terminal = new TestSession(12, 4).getTerminal();
            for (var input : List.of("", "\033[?67h", "\033[?67l")) {
                replay(profile, terminal, input);
                assertEquals("7f", HexFormat.of().formatHex(terminal.getCodeForKey(KeyEvent.VK_BACK_SPACE, 0)),
                        profile + " " + input);
            }
        }
    }

    @Test
    void returnAndBackspaceFollowNewlineAndAltModes() throws IOException {
        var fixture = Path.of(System.getProperty("dec.reference.fixtures"), "ansi-newline-keys.tsv");
        var steps = Files.readAllLines(fixture);
        var hex = HexFormat.of();
        int[] keys = {KeyEvent.VK_ENTER, KeyEvent.VK_BACK_SPACE};
        for (var profile : PROFILES) {
            var input = new StringBuilder();
            for (var step : steps) {
                var fields = step.split("\\t");
                if (!fields[0].equals("-")) {
                    input.append(new String(hex.parseHex(fields[0]), StandardCharsets.US_ASCII));
                }
                var terminal = new TestSession(12, 4).getTerminal();
                replay(profile, terminal, input.toString());
                for (int key = 0; key < keys.length; key++) {
                    var expected = fields[key + 1].split(",");
                    for (int mask = 0; mask < expected.length; mask++) {
                        int modifiers = ((mask & 1) != 0 ? InputEvent.SHIFT_MASK : 0)
                                | ((mask & 2) != 0 ? InputEvent.ALT_MASK : 0)
                                | ((mask & 4) != 0 ? InputEvent.CTRL_MASK : 0);
                        assertEquals(expected[mask], hex.formatHex(terminal.getCodeForKey(keys[key], modifiers)),
                                profile + " " + fields[0] + " key=" + keys[key] + " modifiers=" + mask);
                    }
                }
            }
        }
    }

    @Test
    void heightShrinkRetainsTextAndHeightGrowthKeepsHistoryInPlace() throws IOException {
        for (var profile : PROFILES) {
            for (var last : List.of("", "tail")) {
                int moved = last.isEmpty() ? 1 : 2;
                var rows = List.of("top", "second", "cursor", "lower", "last", last);
                var session = new TestSession(10, 6);
                replay(profile, session, String.join("\r\n", rows) + "\033[3;4H");
                var terminal = session.getTerminal();
                var buffer = session.getTerminalTextBuffer();
                terminal.resize(new TermSize(10, 4), RequestOrigin.User);
                assertEquals(rows.subList(0, moved), buffer.getHistoryBuffer().getLineTexts(), profile.name());
                assertEquals(rows.subList(moved, moved + 4), buffer.getScreenLines().lines()
                        .map(String::stripTrailing).toList(), profile.name());
                session.assertCursorPosition(4, 3 - moved);

                terminal.resize(new TermSize(10, 6), RequestOrigin.User);
                assertEquals(rows.subList(0, moved), buffer.getHistoryBuffer().getLineTexts(), profile.name());
                var expected = new ArrayList<>(rows.subList(moved, moved + 4));
                expected.addAll(List.of("", ""));
                assertEquals(expected, buffer.getScreenLines().lines().map(String::stripTrailing).toList(),
                        profile.name());
                session.assertCursorPosition(4, 3 - moved);
            }
        }
    }

    @Test
    void heightResizePreservesTheAnsiRightMarginCursor() throws IOException {
        for (var profile : PROFILES) {
            for (var page : List.of("", "\033[?1049h")) {
                for (boolean wrap : List.of(true, false)) {
                    for (int height : List.of(3, 5)) {
                        var session = new TestSession(10, 4);
                        var terminal = session.getTerminal();
                        replay(profile, session, page + (wrap ? "\033[?7h" : "\033[?7l") + "0123456789");
                        terminal.resize(new TermSize(10, height), RequestOrigin.User);
                        replay(profile, session, "\033[6n!\033[6n");
                        assertEquals("\033[1;11R" + (wrap ? "\033[2;2R" : "\033[1;2R"),
                                terminal.getOutputAndClear().toString(), profile.name());
                        var screen = session.getTerminalTextBuffer();
                        assertEquals(wrap ? '0' : '!', screen.getCharAt(0, 0), profile.name());
                        assertEquals('9', screen.getCharAt(9, 0), profile.name());
                        if (wrap) {
                            assertEquals('!', screen.getCharAt(0, 1), profile.name());
                        }
                    }
                }
            }
        }
    }

    @Test
    void widthResizeTracksTheAnsiRightMarginCursorThroughReflow() throws IOException {
        for (var profile : PROFILES) {
            for (int[] widths : List.of(new int[] {10, 5}, new int[] {5, 10}, new int[] {10, 12})) {
                var session = new TestSession(widths[0], 4);
                replay(profile, session, "0123456789");
                var terminal = session.getTerminal();
                int columns = widths[1];
                terminal.resize(new TermSize(columns, 4), RequestOrigin.User);
                replay(profile, session, "\033[6n!\033[6n");
                int row = 10 / columns + 1;
                int column = 10 % columns + 1;
                assertEquals("\033[" + row + ";" + column + "R\033[" + row + ";" + (column + 1) + "R",
                        terminal.getOutputAndClear().toString(), profile.name());
                var screen = session.getTerminalTextBuffer();
                for (int digit = 0; digit < 10; digit++) {
                    assertEquals('0' + digit, screen.getCharAt(digit % columns, digit / columns), profile.name());
                }
                assertEquals('!', screen.getCharAt(column - 1, row - 1), profile.name());
            }
        }
    }

    @Test
    void widthReflowRetainsRowsAfterTheCursor() throws IOException {
        var fixtures = Path.of(System.getProperty("dec.reference.fixtures"));
        for (var line : Files.readAllLines(fixtures.resolve("ansi-width-resize.tsv"))) {
            var fields = line.split("\t", -1);
            var source = fields[2].split("\\|", -1);
            for (var profile : PROFILES) {
                var session = new TestSession(10, source.length);
                replay(profile, session, String.join("\r\n", source) + "\033[2;3H");
                session.getTerminal().resize(new TermSize(Integer.parseInt(fields[0]), Integer.parseInt(fields[1])),
                        RequestOrigin.User);
                var buffer = session.getTerminalTextBuffer();
                var history = fields[3].isEmpty() ? List.of() : List.of(fields[3].split("\\|", -1));
                var context = profile + " " + line;
                assertEquals(history, buffer.getHistoryBuffer().getLineTexts(), context);
                assertEquals(List.of(fields[4].split("\\|", -1)),
                        buffer.getScreenLines().lines().map(String::stripTrailing).toList(), context);
                session.assertCursorPosition(3, Integer.parseInt(fields[5]));
            }
        }
    }

    @Test
    void legacyResizeRetainsTextAndScrollRegions() throws IOException {
        var fixtures = Path.of(System.getProperty("dec.reference.fixtures"));
        var expected = fixtures.resolve("legacy-resize.expected.txt");
        var results = new StringBuilder();
        var hex = HexFormat.of();
        for (var line : Files.readAllLines(fixtures.resolve("legacy-resize.tsv"))) {
            var fields = line.split("\t");
            var profiles = switch (fields[1]) {
                case "wyse" -> List.of(EmulationType.WY50, EmulationType.WY60, EmulationType.WY160);
                case "wy160" -> List.of(EmulationType.WY160);
                case "tvi-region" -> List.of(EmulationType.TVI920, EmulationType.TVI925);
                case "all" -> List.of(EmulationType.WY50, EmulationType.WY60, EmulationType.WY160,
                        EmulationType.TVI910, EmulationType.TVI920, EmulationType.TVI925);
                default -> throw new IllegalArgumentException(fields[1]);
            };
            var input = new String(hex.parseHex(fields[7]), StandardCharsets.US_ASCII);
            int columns = Integer.parseInt(fields[4]);
            int rows = Integer.parseInt(fields[5]);
            for (var profile : profiles) {
                var session = new TestSession(Integer.parseInt(fields[2]), Integer.parseInt(fields[3]));
                replay(profile, session, input);
                var terminal = session.getTerminal();
                if (fields[6].equals("desktop")) {
                    terminal.resize(new TermSize(columns, rows), RequestOrigin.User);
                }
                if (!fields[8].equals("-")) {
                    replay(profile, session, new String(hex.parseHex(fields[8]), StandardCharsets.US_ASCII));
                }
                var buffer = session.getTerminalTextBuffer();
                assertEquals(columns, buffer.getWidth(), fields[0]);
                assertEquals(rows, buffer.getHeight(), fields[0]);
                results.append('[').append(fields[0]).append('-').append(profile.getTermName()).append("]\n");
                results.append("cursor=").append(terminal.getCursorX() - 1)
                        .append(',').append(terminal.getCursorY() - 1).append('\n');
                results.append("history=").append(String.join("|",
                        buffer.getHistoryBuffer().getLineTexts().stream().map(String::stripTrailing).toList())).append('\n');
                results.append("visible=").append(String.join("|",
                        buffer.getScreenLines().lines().map(String::stripTrailing).toList())).append('\n');
            }
        }
        if (Boolean.getBoolean("dec.reference.record")) {
            Files.writeString(expected, results);
        }
        assertEquals(Files.readString(expected).replace("\r\n", "\n"), results.toString());
    }

    @Test
    void graphicDesignationsCoverThePrintableRange() throws IOException {
        var fixtures = Path.of(System.getProperty("dec.reference.fixtures"));
        var expected = fixtures.resolve("ansi-charset-designations.tsv");
        var printable = new StringBuilder();
        for (char ch = ' '; ch <= '~'; ch++) {
            printable.append(ch);
        }
        var record = new ArrayList<String>();
        for (char selector : "BA4C5RQ9KYE6ZH7=021`".toCharArray()) {
            var input = "\033(0\033(" + selector + printable;
            var baseline = graphicText(EmulationType.VT220, input);
            record.add(selector + "\t" + baseline);
            for (var profile : PROFILES) {
                assertEquals(baseline, graphicText(profile, input), profile + " designation " + selector);
            }
        }
        if (Boolean.getBoolean("dec.reference.record")) {
            Files.write(expected, record);
        }
        assertEquals(Files.readAllLines(expected), record);
    }

    @Test
    void unknownGraphicDesignationsRestoreAsciiInTheirOwnSlot() throws IOException {
        var fixture = Path.of(System.getProperty("dec.reference.fixtures"), "ansi-unknown-charset.tsv");
        var record = Boolean.getBoolean("dec.reference.record");
        var results = new ArrayList<String>();
        // Match the upstream character-set test's Shift Out configuration.
        var shiftOutProperty = "jediterm.enable.shift_out.character.support";
        var previousShiftOut = System.setProperty(shiftOutProperty, "true");
        try {
            for (var line : Files.readAllLines(fixture)) {
                var fields = line.split("\t", -1);
                int slot = Integer.parseInt(fields[1]);
                var input = new String(HexFormat.of().parseHex(fields[2]), StandardCharsets.US_ASCII);
                var baseline = record ? graphicText(EmulationType.VT220, input) : fields[3];
                for (var profile : PROFILES) {
                    if (slot < 2 || (profile != EmulationType.VT100 && profile != EmulationType.VT102)) {
                        assertEquals(baseline, graphicText(profile, input), profile + " " + fields[0]);
                    }
                }
                results.add(String.join("\t", fields[0], fields[1], fields[2], baseline));
            }
        } finally {
            if (previousShiftOut == null) {
                System.clearProperty(shiftOutProperty);
            } else {
                System.setProperty(shiftOutProperty, previousShiftOut);
            }
        }
        if (record) Files.write(fixture, results);
    }

    @Test
    void singleShiftsAndCursorRestoreMatchTheReferenceRecord() throws IOException {
        var fixtures = Path.of(System.getProperty("dec.reference.fixtures"));
        var path = fixtures.resolve("ansi-single-shifts.tsv");
        var record = Boolean.getBoolean("dec.reference.record");
        var results = new ArrayList<String>();
        for (var line : Files.readAllLines(path)) {
            var fields = line.split("\t", -1);
            var input = new String(HexFormat.of().parseHex(fields[1]), StandardCharsets.US_ASCII);
            var baseline = record ? graphicText(EmulationType.VT220, input) : fields[2];
            for (var profile : PROFILES) {
                if (profile != EmulationType.VT100 && profile != EmulationType.VT102) {
                    assertEquals(baseline, graphicText(profile, input), profile + " " + fields[0]);
                }
            }
            results.add(String.join("\t", fields[0], fields[1], baseline, fields[3]));
        }
        if (record) {
            Files.write(path, results);
        }
    }

    private static String graphicText(EmulationType profile, String input) throws IOException {
        var session = new TestSession(100, 2);
        replay(profile, session, input);
        return session.getTerminalTextBuffer().getScreenLines().lines()
                .findFirst().orElseThrow().stripTrailing();
    }

    @Test
    void windowQueriesReportKnownMetricsAndTheCurrentGrid() throws IOException {
        var fixtures = Path.of(System.getProperty("dec.reference.fixtures"));
        var file = fixtures.resolve("ansi-window-queries.tsv");
        var record = Boolean.getBoolean("dec.reference.record");
        var output = new ArrayList<String>();
        var hex = HexFormat.of();
        for (var line : Files.readAllLines(file)) {
            var fields = line.split("\t", -1);
            int columns = Integer.parseInt(fields[1]);
            int rows = Integer.parseInt(fields[2]);
            var cell = fields[3].equals("measured") ? new PixelSize(9, 18) : null;
            var input = new String(hex.parseHex(fields[4]), StandardCharsets.US_ASCII);
            var expected = fields[5];
            for (var profile : PROFILES) {
                var style = new StyleState();
                var buffer = new TerminalTextBuffer(columns, rows, style);
                var terminal = new BackBufferTerminal(buffer, style) {
                    @Override
                    public PixelSize getCellPixelSize() {
                        return cell;
                    }
                };
                replay(profile, terminal, input);
                var bytes = terminal.getOutputAndClear().getBytes(StandardCharsets.US_ASCII);
                var response = bytes.length == 0 ? "-" : hex.formatHex(bytes);
                if (record && profile == EmulationType.XTERM) {
                    expected = response;
                }
                assertEquals(expected, response, profile + " " + fields[0]);
            }
            fields[5] = expected;
            output.add(String.join("\t", fields));
        }
        if (record) {
            Files.write(file, output);
        }
    }

    @Test
    void attributeQueriesUseTheProfileIdentity() throws IOException {
        var fixtures = Path.of(System.getProperty("dec.reference.fixtures"));
        var hex = HexFormat.of();
        for (var line : Files.readAllLines(fixtures.resolve("ansi-attribute-queries.tsv"))) {
            var fields = line.split("\t", -1);
            var input = new String(hex.parseHex(fields[1]), StandardCharsets.US_ASCII);
            for (var profile : PROFILES) {
                var session = new TestSession(16, 5);
                var terminal = session.getTerminal();
                replay(profile, session, "\033[c");
                var identity = terminal.getOutputAndClear();
                replay(profile, session, input);
                assertEquals(identity.repeat(Integer.parseInt(fields[2])), terminal.getOutputAndClear(),
                        profile + " " + fields[0]);
            }
        }
    }

    @Test
    void modeQueriesMatchThePinnedJavaReplies() throws IOException {
        var fixtures = Path.of(System.getProperty("dec.reference.fixtures"));
        var file = fixtures.resolve("ansi-mode-queries.tsv");
        var record = Boolean.getBoolean("dec.reference.record");
        var results = new ArrayList<String>();
        var hex = HexFormat.of();
        for (var line : Files.readAllLines(file)) {
            var fields = line.split("\t", -1);
            var input = new String(hex.parseHex(fields[1]), StandardCharsets.US_ASCII);
            for (var profile : PROFILES) {
                var session = new TestSession(16, 5);
                replay(profile, session, input);
                var bytes = session.getTerminal().getOutputAndClear().getBytes(StandardCharsets.US_ASCII);
                var reply = bytes.length == 0 ? "-" : hex.formatHex(bytes);
                if (record && profile == EmulationType.XTERM) {
                    fields[2] = reply;
                }
                assertEquals(fields[2], reply, profile + " " + fields[0]);
            }
            results.add(String.join("\t", fields));
        }
        if (record) {
            Files.write(file, results);
        }
    }

    @Test
    void horizontalTabsUseTheActiveStyleAndPreserveExistingCells() throws IOException {
        check("dec-tabs");
    }

    @Test
    void tabClearUsesTheFirstNumericMode() throws IOException {
        check("dec-tab-clear-parameters");
    }

    @Test
    void csiTabMovementPreservesPositionAndPendingWrap() throws IOException {
        check("dec-csi-tab-movement");
    }

    @Test
    void backwardMotionCountsFromTheVirtualRightMargin() throws IOException {
        check("dec-backward-motion");
    }

    @Test
    void cursorLeftAndRightUseTheFirstNumericCount() throws IOException {
        check("dec-cursor-left-right-parameters");
    }

    @Test
    void relativePositionCommandsPreservePositionAndPendingWrap() throws IOException {
        check("dec-relative-position");
    }

    @Test
    void verticalMotionRetainsTheVirtualRightMargin() throws IOException {
        check("dec-vertical-motion");
    }

    @Test
    void cursorUpAndDownPreserveThePendingWrap() throws IOException {
        check("dec-cursor-up-down-wrap");
    }

    @Test
    void cursorUpAndDownUseDirectionalOriginBounds() throws IOException {
        check("dec-cursor-up-down-bounds");
    }

    @Test
    void originModeChangesPreservePositionAndPendingWrap() throws IOException {
        check("dec-origin-mode-cursor");
    }

    @Test
    void originModeUsesTheTopMarginWhenWritingAboveTheRegion() throws IOException {
        check("dec-origin-mode-write");
    }

    @Test
    void cursorMotionAroundSupplementaryCharacters() throws IOException {
        var fixture = Path.of(System.getProperty("dec.reference.fixtures"), "ansi-supplementary-cursor.tsv");
        var record = Boolean.getBoolean("dec.reference.record");
        var captures = new ArrayList<String>();
        var hex = HexFormat.of();
        for (var line : Files.readAllLines(fixture)) {
            var fields = line.split("\t", -1);
            var input = new String(hex.parseHex(fields[1]), StandardCharsets.UTF_8);
            for (var profile : PROFILES) {
                var session = new TestSession(16, 5);
                replay(profile, session, input);
                var actual = hex.formatHex(session.getTerminal().getOutputAndClear().getBytes(StandardCharsets.US_ASCII));
                if (record && profile == EmulationType.XTERM) fields[2] = actual;
                assertEquals(fields[2], actual, profile + " " + fields[0]);
            }
            captures.add(String.join("\t", fields));
        }
        if (record) Files.write(fixture, captures);
    }

    @Test
    void writesAfterExplicitMotionRetirePreviousSoftWraps() throws IOException {
        var fixture = Path.of(System.getProperty("dec.reference.fixtures"), "ansi-explicit-line-wrap.tsv");
        var record = Boolean.getBoolean("dec.reference.record");
        var results = new ArrayList<String>();
        var hex = HexFormat.of();
        for (var line : Files.readAllLines(fixture)) {
            var fields = line.split("\t", -1);
            var input = new String(hex.parseHex(fields[1]), StandardCharsets.US_ASCII);
            var expected = record ? captureLineWraps(EmulationType.VT220, input) : fields[2] + "\t" + fields[3];
            for (var profile : PROFILES) {
                assertEquals(expected, captureLineWraps(profile, input), profile + " " + fields[0]);
            }
            results.add(fields[0] + "\t" + fields[1] + "\t" + expected);
        }
        if (record) {
            Files.write(fixture, results);
        }
    }

    @Test
    void explicitMotionFollowedByTextKeepsRowsSeparateDuringWidthGrowth() throws IOException {
        for (var profile : PROFILES) {
            for (boolean written : List.of(false, true)) {
                var session = new TestSession(16, 5);
                var input = "0123456789ABCDEFxyz\033[1;2H\033[B" + (written ? "D" : "");
                replay(profile, session, input);
                var terminal = session.getTerminal();
                terminal.resize(new TermSize(24, 5), RequestOrigin.User);
                replay(profile, session, "\033[6n");
                var buffer = session.getTerminalTextBuffer();
                var rows = buffer.getScreenLines().lines().map(String::stripTrailing).toList();
                var context = profile + " writing after motion: " + written;
                assertEquals(written ? "0123456789ABCDEF" : "0123456789ABCDEFxyz", rows.get(0), context);
                assertEquals(written ? "xDz" : "", rows.get(1), context);
                assertEquals(written ? "\033[2;3R" : "\033[1;18R", terminal.getOutputAndClear().toString(), context);
            }
        }
    }

    private static String captureLineWraps(EmulationType profile, String input) throws IOException {
        var styles = new StyleState();
        var buffer = new TerminalTextBuffer(16, 5, styles);
        var display = new BackBufferDisplay(buffer) {
            @Override
            public boolean isKittyGraphicsEnabled() {
                return true;
            }
        };
        var terminal = new SithTerminal(display, buffer, styles);
        var replies = new ByteArrayOutputStream();
        terminal.setTerminalOutput(new TerminalOutputStream() {
            @Override
            public void sendBytes(byte[] response, boolean userInput) {
                replies.writeBytes(response);
            }

            @Override
            public void sendString(String response, boolean userInput) {
                replies.writeBytes(response.getBytes(StandardCharsets.US_ASCII));
            }
        });
        replay(profile, terminal, input);
        var wrapped = new StringBuilder();
        for (int row = 0; row < buffer.getHeight(); row++) {
            wrapped.append(buffer.getLine(row).isWrapped() ? '1' : '0');
        }
        var snapshot = capture(terminal, buffer, replies.toByteArray());
        return wrapped + "\t" + HexFormat.of().formatHex(snapshot.getBytes(StandardCharsets.UTF_8));
    }

    @Test
    void alternatePagesCarryPositionAndPendingWrap() throws IOException {
        check("dec-alternate-cursor");
    }

    @Test
    void alternatePagesShareTheSavedCursor() throws IOException {
        check("dec-alternate-saved-cursor");
    }

    @Test
    void softResetRetainsCustomAndClearedTabStops() throws IOException {
        check("dec-soft-reset-tabs");
    }

    @Test
    void eraseToEndRespectsTheVirtualRightMargin() throws IOException {
        check("dec-erase-right-margin");
    }

    @Test
    void characterEditsRespectTheVirtualRightMargin() throws IOException {
        check("dec-character-edit-right-margin");
    }

    @Test
    void characterEditsApplyAtAnExplicitLastColumn() throws IOException {
        check("dec-character-edit-last-column");
    }

    @Test
    void characterEditsUseTheFirstNumericCount() throws IOException {
        check("dec-character-edit-parameters");
    }

    @Test
    void autowrapOffRestartsTheRowUntilReenabled() throws IOException {
        check("dec-autowrap-toggle");
    }

    @Test
    void cursorReportsDistinguishThePendingAndAddressedColumns() throws IOException {
        check("dec-cursor-report-wrap");
    }

    @Test
    void cursorReportsUseThePhysicalRowInOriginMode() throws IOException {
        check("dec-cursor-report-origin");
    }

    @Test
    void deviceStatusRepliesOnlyToStandardRequests() throws IOException {
        check("dec-device-status");
    }

    @Test
    void deviceStatusUsesTheFirstNumericParameter() throws IOException {
        check("dec-device-status-parameters");
    }

    @Test
    void indexAndReverseIndexScrollOnlyTheSelectedRow() throws IOException {
        check("dec-single-row-region");
    }

    @Test
    void verticalPositionAbsoluteUsesPhysicalRowsAndPreservesPendingWrap() throws IOException {
        check("dec-absolute-row");
    }

    @Test
    void columnAddressAndLineStepsReapplyTheOrigin() throws IOException {
        check("dec-absolute-column");
    }

    @Test
    void cursorAddressingSkipsEmptyFields() throws IOException {
        check("dec-cursor-position-parameters");
    }

    @Test
    void scrollingMarginsSkipEmptyFields() throws IOException {
        check("dec-scroll-region-parameters");
    }

    @Test
    void graphicRenditionSkipsInteriorEmptyFields() throws IOException {
        check("ansi-sgr-empty-parameters");
    }

    @Test
    void graphicRenditionRecoversAfterMalformedColor() throws IOException {
        check("ansi-sgr-malformed-colors");
    }

    @Test
    void lineEditPreservesTheCursorColumn() throws IOException {
        check("dec-line-edit-columns");
    }

    @Test
    void lineEditPreservesPendingWrap() throws IOException {
        check("dec-line-edit-wrap");
    }

    @Test
    void lineEditRespectsTheBottomMarginAndExplicitZero() throws IOException {
        check("dec-line-edit-bounds");
    }

    @Test
    void lineEditUsesTheFirstNumericParameter() throws IOException {
        check("dec-line-edit-parameters");
    }

    @Test
    void resizingPreservesTheVerticalScrollingRegion() throws IOException {
        var fixtures = Path.of(System.getProperty("dec.reference.fixtures"));
        var input = Files.readString(fixtures.resolve("dec-resize-margins.bin"), StandardCharsets.US_ASCII);
        var expected = fixtures.resolve("dec-resize-margins.expected.txt");
        if (Boolean.getBoolean("dec.reference.record")) {
            Files.writeString(expected, captureAfterResize(EmulationType.VT220, input, 16, 5));
        }
        var snapshot = Files.readString(expected).replace("\r\n", "\n");
        for (var profile : PROFILES) {
            assertEquals(snapshot, captureAfterResize(profile, input, 16, 5), profile + " width growth");
            assertEquals(snapshot, captureAfterResize(profile, input, 20, 4), profile + " height growth");
            assertEquals(snapshot, captureAfterResize(profile, input, 20, 7), profile + " height shrink");
        }
    }

    private static void check(String name) throws IOException {
        var fixtures = Path.of(System.getProperty("dec.reference.fixtures"));
        var input = Files.readString(fixtures.resolve(name + ".bin"), StandardCharsets.US_ASCII);
        var expected = fixtures.resolve(name + ".expected.txt");
        if (Boolean.getBoolean("dec.reference.record")) {
            Files.writeString(expected, capture(EmulationType.VT220, input));
        }
        var snapshot = Files.readString(expected).replace("\r\n", "\n");
        for (var profile : PROFILES) {
            assertEquals(snapshot, capture(profile, input), profile.name());
        }
    }

    private static String capture(EmulationType profile, String input) throws IOException {
        var session = new TestSession(16, 5);
        replay(profile, session, input);
        return capture(session);
    }

    private static String captureAfterResize(EmulationType profile, String input, int columns, int rows)
            throws IOException {
        var session = new TestSession(columns, rows);
        replay(profile, session, "\033[2;" + (rows - 1) + "r");
        session.getTerminal().resize(new TermSize(20, 5), RequestOrigin.User);
        replay(profile, session, input);
        return capture(session);
    }

    private static void replay(EmulationType profile, TestSession session, String input) throws IOException {
        replay(profile, session.getTerminal(), input);
    }

    private static void replay(EmulationType profile, Terminal terminal, String input) throws IOException {
        var emulator = EmulatorFactory.createEmulator(profile,
                new ArrayTerminalDataStream(input.toCharArray()), terminal);
        while (emulator.hasNext()) {
            emulator.next();
        }
    }

    private static String capture(TestSession session) {
        var terminal = session.getTerminal();
        var replies = terminal.getOutputAndClear().getBytes(StandardCharsets.US_ASCII);
        return capture(terminal, session.getTerminalTextBuffer(), replies);
    }

    private static String capture(Terminal terminal, TerminalTextBuffer buffer, byte[] replies) {
        var snapshot = new StringBuilder("cursor=").append(terminal.getCursorX() - 1)
                .append(',').append(terminal.getCursorY() - 1).append("\nreply=")
                .append(HexFormat.of().formatHex(replies)).append("\nscreen:\n");
        for (int row = 0; row < buffer.getHeight(); row++) {
            var line = new StringBuilder();
            for (int column = 0; column < buffer.getWidth(); column++) {
                char cell = buffer.getCharAt(column, row);
                line.append(cell == '\0' ? ' ' : cell);
            }
            snapshot.append(line.toString().stripTrailing()).append('\n');
        }
        snapshot.append("attributes:\n");
        for (int row = 0; row < buffer.getHeight(); row++) {
            for (int column = 0; column < buffer.getWidth(); column++) {
                var style = buffer.getStyleAt(column, row);
                boolean inverse = style != null && style.hasOption(TextStyle.Option.INVERSE);
                boolean underline = style != null && style.hasOption(TextStyle.Option.UNDERLINED);
                snapshot.append(inverse ? (underline ? 'B' : 'I') : (underline ? 'U' : '.'));
            }
            snapshot.append('\n');
        }
        return snapshot.toString();
    }
}
