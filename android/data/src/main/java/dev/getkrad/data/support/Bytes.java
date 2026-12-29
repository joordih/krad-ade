package dev.getkrad.data.support;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;

public final class Bytes {
    private static final int CHUNK = 8192;

    private Bytes() {}

    public static byte[] read(InputStream input, int most) throws IOException {
        ByteArrayOutputStream read = new ByteArrayOutputStream();
        byte[] chunk = new byte[CHUNK];
        int count = 0;
        while (read.size() < most && count >= 0) {
            read.write(chunk, 0, count);
            count = input.read(chunk, 0, Math.min(CHUNK, most - read.size()));
        }
        return read.toByteArray();
    }
}
