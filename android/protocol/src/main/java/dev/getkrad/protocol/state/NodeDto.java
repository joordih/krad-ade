package dev.getkrad.protocol.state;

import com.fasterxml.jackson.annotation.JsonProperty;
import dev.getkrad.protocol.json.Absent;

public record NodeDto(
        @JsonProperty(value = "id", required = true) long id,
        @JsonProperty("title") String title,
        @JsonProperty("state") String state,
        @JsonProperty("harness") String harness,
        @JsonProperty("resume") String resume,
        @JsonProperty("group") Long group,
        @JsonProperty("kind") String kind) {
    public NodeDto {
        title = Absent.text(title);
    }
}
