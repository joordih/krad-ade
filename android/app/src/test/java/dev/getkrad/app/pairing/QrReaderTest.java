package dev.getkrad.app.pairing;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertTrue;

import com.google.zxing.BarcodeFormat;
import com.google.zxing.WriterException;
import com.google.zxing.common.BitMatrix;
import com.google.zxing.qrcode.QRCodeWriter;
import java.nio.ByteBuffer;
import org.junit.Test;

public final class QrReaderTest {
    private static final String LINK = "krad://pair?address=https%3A%2F%2Fstudio.example&code=ABCD2345";
    private static final int SIDE = 240;
    private static final int PADDING = 16;
    private static final byte WHITE = (byte) 0xFF;

    private static ByteBuffer drawn(boolean inverted) throws WriterException {
        BitMatrix code = new QRCodeWriter().encode(LINK, BarcodeFormat.QR_CODE, SIDE, SIDE);
        byte[] light = new byte[(SIDE + PADDING) * SIDE];
        for (int y = 0; y < SIDE; y++) {
            for (int x = 0; x < SIDE; x++) {
                light[y * (SIDE + PADDING) + x] = code.get(x, y) == inverted ? WHITE : 0;
            }
        }
        return ByteBuffer.wrap(light);
    }

    @Test
    public void readsACodeWithPaddedRowsAndInvertedColours() throws WriterException {
        QrReader reader = new QrReader();
        assertEquals(LINK, reader.read(drawn(false), SIDE + PADDING, SIDE, SIDE).orElseThrow());
        assertEquals(LINK, reader.read(drawn(true), SIDE + PADDING, SIDE, SIDE).orElseThrow());
    }

    @Test
    public void ignoresAFrameWithoutACode() {
        assertTrue(new QrReader().read(ByteBuffer.allocate(SIDE * SIDE), SIDE, SIDE, SIDE).isEmpty());
    }
}
