package dev.getkrad.protocol.state;

import com.fasterxml.jackson.annotation.JsonProperty;
import dev.getkrad.protocol.json.Absent;
import java.util.List;
import java.util.stream.Collectors;

public record SessionDto(
        @JsonProperty(value = "id", required = true) long id,
        @JsonProperty("group") Long group,
        @JsonProperty("name") String name,
        @JsonProperty("tabs") Mosaic mosaic,
        @JsonProperty("last_chat") Long lastChat,
        @JsonProperty("attention") String attention) {

    private static final String MUTED = "muted";

    public SessionDto {
        name = Absent.text(name);
    }

    public boolean isMuted() {
        return MUTED.equals(attention);
    }

    public List<Long> terminals() {
        return mosaic == null ? List.of() : mosaic.tabs().stream()
                .flatMap(tab -> tab.tiles().stream()).map(Tile::id).collect(Collectors.toList());
    }

    public record Mosaic(@JsonProperty("tabs") List<Tab> tabs) {
        public Mosaic {
            tabs = Absent.list(tabs);
        }
    }

    public record Tab(@JsonProperty("tiles") List<Tile> tiles) {
        public Tab {
            tiles = Absent.list(tiles);
        }
    }

    public record Tile(@JsonProperty("id") long id) {}
}
