package dev.getkrad.protocol.wire;

import java.io.IOException;

public final class FrameException extends IOException {
    private static final long serialVersionUID = 1L;

    public FrameException(String message) {
        super(message);
    }
}
