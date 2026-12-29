package dev.getkrad.protocol.theme;

import com.fasterxml.jackson.annotation.JsonProperty;
import dev.getkrad.protocol.json.Absent;
import java.util.List;
import java.util.Map;

public record BuiltInCatalogDto(
        @JsonProperty(value = "version", required = true) int version,
        @JsonProperty(value = "palettes", required = true) Map<String, Map<String, String>> palettes,
        @JsonProperty(value = "themes", required = true) List<ThemeDto> themes) {
    public BuiltInCatalogDto {
        palettes = Absent.map(palettes);
        themes = Absent.list(themes);
    }
}
