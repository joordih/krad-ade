package dev.getkrad.protocol.state;

import com.fasterxml.jackson.annotation.JsonProperty;
import dev.getkrad.protocol.json.Absent;

public record GroupDto(
        @JsonProperty(value = "id", required = true) long id,
        @JsonProperty("name") String name,
        @JsonProperty("root") String root) {
    public GroupDto {
        name = Absent.text(name);
        root = Absent.text(root);
    }
}
