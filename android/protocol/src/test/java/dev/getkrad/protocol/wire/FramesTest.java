package dev.getkrad.protocol.wire;

import static org.junit.Assert.assertThrows;
import static org.junit.Assert.assertTrue;

import dev.getkrad.protocol.json.JsonCodec;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import org.junit.Test;

public final class FramesTest {
    private final Frames frames = new Frames(new JsonCodec());

    private static byte[] frame(int kind, String body) {
        byte[] text = body.getBytes(StandardCharsets.UTF_8);
        byte[] frame = new byte[text.length + 1];
        frame[0] = (byte) kind;
        System.arraycopy(text, 0, frame, 1, text.length);
        return frame;
    }

    @Test
    public void ignoresTerminalOutput() throws IOException {
        assertTrue(frames.decode(frame(2, "raw")).isEmpty());
        assertTrue(frames.decode(frame(3, "raw")).isEmpty());
    }

    @Test
    public void refusesWhatIsNotAWholeMessage() {
        assertThrows(IOException.class, () -> frames.decode(new byte[0]));
        assertThrows(IOException.class, () -> frames.decode(frame(9, "{}")));
        assertThrows(IOException.class, () -> frames.decode(frame(1, "{\"type\":\"wel")));
        assertThrows(IOException.class, () -> frames.decode(frame(1, "{} {}")));
        assertThrows(IOException.class, () -> frames.decode(new byte[Frames.LARGEST + 1]));
        assertThrows(IOException.class, () -> frames.decode(frame(1, "[".repeat(500) + "]".repeat(500))));
    }

    @Test
    public void refusesAnEventWithoutItsPlace() {
        assertThrows(IOException.class, () -> frames.decode(
                frame(1, "{\"type\":\"feed\",\"feed\":\"event\",\"kind\":{\"type\":\"pong\",\"request\":1}}")));
    }
}
