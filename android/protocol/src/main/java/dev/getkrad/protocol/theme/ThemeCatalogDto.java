package dev.getkrad.protocol.theme;

import com.fasterxml.jackson.annotation.JsonProperty;
import dev.getkrad.protocol.json.Absent;
import java.util.List;

public record ThemeCatalogDto(
        @JsonProperty(value = "version", required = true) int version,
        @JsonProperty("active") String active,
        @JsonProperty(value = "themes", required = true) List<ThemeDto> themes) {
    public static final int VERSION = 1;

    public ThemeCatalogDto {
        themes = Absent.list(themes);
    }
}
