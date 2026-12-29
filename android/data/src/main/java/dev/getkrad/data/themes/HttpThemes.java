package dev.getkrad.data.themes;

import dev.getkrad.data.pairing.ComputerHttp;
import dev.getkrad.domain.connection.Computer;
import dev.getkrad.domain.themes.ComputerThemes;
import dev.getkrad.domain.themes.InvalidTheme;
import dev.getkrad.domain.themes.Theme;
import dev.getkrad.protocol.json.JsonCodec;
import dev.getkrad.protocol.theme.ThemeCatalogDto;
import dev.getkrad.protocol.theme.ThemeDto;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import okhttp3.MediaType;
import okhttp3.Request;
import okhttp3.Response;
import okio.BufferedSource;

public final class HttpThemes implements ThemeSource {
    private static final String PATH = "/themes";
    private static final String JSON = "json";
    private static final int UNAUTHORIZED = 401;
    private static final int FORBIDDEN = 403;
    private static final long LARGEST = 4L * 1024 * 1024;

    private final ComputerHttp http;
    private final JsonCodec codec;
    private final ThemeReader reader;

    public HttpThemes(ComputerHttp http, JsonCodec codec) {
        this.http = http;
        this.codec = codec;
        reader = new ThemeReader(codec);
    }

    @Override
    public Answer fetch(Computer computer) throws IOException {
        Request request = http.signed(computer, PATH).build();
        try (Response response = http.client(computer).newCall(request).execute()) {
            if (response.code() == UNAUTHORIZED || response.code() == FORBIDDEN) {
                return new Answer.Forbidden();
            }
            MediaType type = response.body().contentType();
            if (!response.isSuccessful() || type == null || !type.subtype().equals(JSON)) {
                return new Answer.Unavailable();
            }
            BufferedSource body = response.body().source();
            if (body.request(LARGEST + 1)) {
                return new Answer.Unavailable();
            }
            return read(body.readByteArray());
        }
    }

    private Answer read(byte[] json) {
        try {
            ThemeCatalogDto catalog = codec.read(json, ThemeCatalogDto.class);
            return catalog.version() == ThemeCatalogDto.VERSION
                    ? new Answer.Found(new ComputerThemes(catalog.active(), valid(catalog.themes())))
                    : new Answer.Unavailable();
        } catch (IOException unreadable) {
            return new Answer.Unavailable();
        }
    }

    private List<Theme> valid(List<ThemeDto> themes) {
        List<Theme> valid = new ArrayList<>();
        for (ThemeDto theme : themes) {
            try {
                valid.add(reader.theme(theme));
            } catch (InvalidTheme skipped) {
                continue;
            }
        }
        return valid;
    }
}
