package com.sithtermfx.core;

import com.sithtermfx.core.emulator.EmulationType;
import com.sithtermfx.core.emulator.EmulatorFactory;
import com.sithtermfx.core.input.MouseEvent;
import com.sithtermfx.core.input.MouseWheelEvent;
import com.sithtermfx.core.util.TestSession;
import org.junit.jupiter.api.Test;

import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.List;

import static com.sithtermfx.core.emulator.mouse.MouseButtonCodes.*;
import static com.sithtermfx.core.emulator.mouse.MouseButtonModifierFlags.*;
import static org.junit.jupiter.api.Assertions.assertEquals;

class MouseReferenceCaptureTest {
    private static final List<EmulationType> PROFILES = List.of(
            EmulationType.XTERM, EmulationType.VT100, EmulationType.VT102,
            EmulationType.VT220, EmulationType.VT320, EmulationType.VT420,
            EmulationType.VT520, EmulationType.SUN_CDE, EmulationType.SCOANSI, EmulationType.CTERM);
    private static final HexFormat HEX = HexFormat.of();

    @Test
    void captureAnsiMouseInput() throws Exception {
        List<String> rows = new ArrayList<>();
        for (int tracking : new int[]{1000, 1001, 1002, 1003}) {
            for (int format : new int[]{0, 1005, 1006, 1015}) {
                String modes = set(tracking) + (format == 0 ? "" : set(format));
                for (String action : List.of("press-left", "release-middle", "drag-right", "move", "wheel-first", "wheel-second")) {
                    for (int flags : new int[]{0, MOUSE_BUTTON_SHIFT_FLAG | MOUSE_BUTTON_META_FLAG | MOUSE_BUTTON_CTRL_FLAG}) {
                        add(rows, modes, action, flags, 2, 4);
                        add(rows, modes, action, flags, 221, 110);
                    }
                }
            }
        }
        for (int format : new int[]{0, 1005, 1006, 1015}) {
            String modes = set(1000) + (format == 0 ? "" : set(format));
            for (int column : new int[]{222, 223, 250, 2014, 2015}) {
                add(rows, modes, "press-left", 0, column, 4);
            }
        }
        add(rows, set(1003) + set(1006) + reset(1000), "move", 0, 2, 4);
        add(rows, set(1000) + set(1006) + reset(1005), "press-left", 0, 2, 4);
        add(rows, set(1003) + set(1006) + "\033c", "move", 0, 2, 4);
        add(rows, set(1003) + set(1006) + "\033[!p", "move", 0, 2, 4);
        assertEquals(408, rows.size());
        Files.writeString(Path.of(System.getProperty("kortty.capture")), String.join("\n", rows) + "\n");
    }

    private static String set(int mode) {
        return "\033[?" + mode + "h";
    }

    private static String reset(int mode) {
        return "\033[?" + mode + "l";
    }

    private static void add(List<String> rows, String request, String event,
                            int flags, int column, int row) throws Exception {
        var baseline = capture(PROFILES.get(0), request, event, flags, column, row);
        for (var profile : PROFILES.subList(1, PROFILES.size())) {
            assertEquals(HEX.formatHex(baseline), HEX.formatHex(capture(profile, request, event, flags, column, row)),
                    profile + ": " + event + " " + HEX.formatHex(request.getBytes(StandardCharsets.US_ASCII)));
        }
        rows.add(String.join("\t", HEX.formatHex(request.getBytes(StandardCharsets.US_ASCII)), event,
                Integer.toString(flags), Integer.toString(column), Integer.toString(row),
                baseline.length == 0 ? "-" : HEX.formatHex(baseline)));
    }

    private static byte[] capture(EmulationType profile, String request, String event,
                                  int flags, int column, int row) throws Exception {
        var terminal = new TestSession(256, 150).getTerminal();
        var output = new ByteArrayOutputStream();
        terminal.setTerminalOutput(new TerminalOutputStream() {
            @Override
            public void sendBytes(byte[] bytes, boolean userInput) {
                output.writeBytes(bytes);
            }

            @Override
            public void sendString(String value, boolean userInput) {
                output.writeBytes(value.getBytes(StandardCharsets.UTF_8));
            }
        });
        var emulator = EmulatorFactory.createEmulator(profile, new ArrayTerminalDataStream(request.toCharArray()), terminal);
        while (emulator.hasNext()) {
            emulator.next();
        }
        assertEquals(0, output.size());
        switch (event) {
            case "press-left" -> terminal.mousePressed(column, row, new MouseEvent(LEFT, flags));
            case "release-middle" -> terminal.mouseReleased(column, row, new MouseEvent(MIDDLE, flags));
            case "drag-right" -> terminal.mouseDragged(column, row, new MouseEvent(RIGHT, flags));
            case "move" -> terminal.mouseMoved(column, row, new MouseEvent(NONE, flags));
            case "wheel-first" -> terminal.mouseWheelMoved(column, row, new MouseWheelEvent(SCROLLDOWN, flags));
            case "wheel-second" -> terminal.mouseWheelMoved(column, row, new MouseWheelEvent(SCROLLUP, flags));
            default -> throw new IllegalArgumentException(event);
        }
        return output.toByteArray();
    }
}
