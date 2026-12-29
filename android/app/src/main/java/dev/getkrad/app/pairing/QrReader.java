package dev.getkrad.app.pairing;

import com.google.zxing.BarcodeFormat;
import com.google.zxing.BinaryBitmap;
import com.google.zxing.DecodeHintType;
import com.google.zxing.LuminanceSource;
import com.google.zxing.MultiFormatReader;
import com.google.zxing.NotFoundException;
import com.google.zxing.PlanarYUVLuminanceSource;
import com.google.zxing.common.HybridBinarizer;
import java.nio.ByteBuffer;
import java.util.List;
import java.util.Map;
import java.util.Optional;

public final class QrReader {
    private final MultiFormatReader reader = new MultiFormatReader();

    public QrReader() {
        reader.setHints(Map.of(DecodeHintType.POSSIBLE_FORMATS, List.of(BarcodeFormat.QR_CODE)));
    }

    public Optional<String> read(ByteBuffer light, int stride, int width, int height) {
        byte[] bytes = new byte[stride * height];
        light.get(bytes, 0, Math.min(bytes.length, light.remaining()));
        LuminanceSource source = new PlanarYUVLuminanceSource(bytes, stride, height, 0, 0, width, height, false);
        Optional<String> plain = decode(source);
        return plain.isPresent() ? plain : decode(source.invert());
    }

    private Optional<String> decode(LuminanceSource source) {
        try {
            return Optional.of(reader.decodeWithState(new BinaryBitmap(new HybridBinarizer(source))).getText());
        } catch (NotFoundException none) {
            return Optional.empty();
        } finally {
            reader.reset();
        }
    }
}
