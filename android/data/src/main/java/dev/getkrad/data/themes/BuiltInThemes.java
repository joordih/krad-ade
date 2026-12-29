package dev.getkrad.data.themes;

import dev.getkrad.domain.themes.Appearance;
import dev.getkrad.domain.themes.InvalidTheme;
import dev.getkrad.domain.themes.Palette;
import dev.getkrad.domain.themes.Theme;
import dev.getkrad.protocol.json.JsonCodec;
import dev.getkrad.protocol.theme.BuiltInCatalogDto;
import dev.getkrad.protocol.theme.ThemeDto;
import java.io.IOException;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

public record BuiltInThemes(List<Theme> themes, Map<String, Palette> palettes) {
    public static final String ASSET = "themes.json";

    public static BuiltInThemes read(JsonCodec codec, byte[] json) {
        try {
            BuiltInCatalogDto catalog = codec.read(json, BuiltInCatalogDto.class);
            ThemeReader reader = new ThemeReader(codec);
            List<Theme> themes = new ArrayList<>();
            Map<String, Palette> palettes = new HashMap<>();
            for (ThemeDto dto : catalog.themes()) {
                Theme theme = reader.theme(dto);
                themes.add(theme);
                palettes.put(theme.id(), ThemeReader.palette(
                        theme.appearance() == Appearance.DARK, catalog.palettes().get(theme.id())));
            }
            return new BuiltInThemes(themes, palettes);
        } catch (IOException | InvalidTheme broken) {
            throw new IllegalStateException("the shipped theme catalog cannot be read", broken);
        }
    }
}
