package dev.getkrad.protocol.wire;

import com.fasterxml.jackson.databind.JsonNode;
import dev.getkrad.protocol.json.JsonCodec;
import java.io.IOException;
import java.util.Optional;

public final class Frames {
    public static final int LARGEST = 8 * 1024 * 1024;

    private static final byte MESSAGE = 1;
    private static final byte TERMINAL = 2;
    private static final byte RUNNER_TERMINAL = 3;

    private final JsonCodec codec;

    public Frames(JsonCodec codec) {
        this.codec = codec;
    }

    public byte[] encode(JsonNode message) throws IOException {
        byte[] body = codec.write(message);
        if (body.length >= LARGEST) {
            throw new FrameException("the message is too large to send");
        }
        byte[] frame = new byte[body.length + 1];
        frame[0] = MESSAGE;
        System.arraycopy(body, 0, frame, 1, body.length);
        return frame;
    }

    public Optional<ServerMessage> decode(byte[] frame) throws IOException {
        if (frame.length == 0) {
            throw new FrameException("a frame has no kind");
        }
        if (frame.length > LARGEST) {
            throw new FrameException("a frame is over the size limit");
        }
        return switch (frame[0]) {
            case MESSAGE -> Optional.of(ServerMessage.read(codec, codec.tree(frame, 1, frame.length - 1)));
            case TERMINAL, RUNNER_TERMINAL -> Optional.empty();
            default -> throw new FrameException("unknown frame kind " + frame[0]);
        };
    }
}
