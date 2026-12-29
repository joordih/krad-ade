package dev.getkrad.app.themes;

import android.content.ContentResolver;
import android.net.Uri;
import dev.getkrad.data.support.Bytes;
import dev.getkrad.data.themes.ThemeReader;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.Optional;

public final class ThemeFile {
    private ThemeFile() {}

    public static Optional<String> read(ContentResolver files, Uri file) {
        try (InputStream input = files.openInputStream(file)) {
            return input == null ? Optional.empty() : Optional.of(
                    new String(Bytes.read(input, ThemeReader.LARGEST_FILE + 1), StandardCharsets.UTF_8));
        } catch (IOException | SecurityException unreadable) {
            return Optional.empty();
        }
    }
}
