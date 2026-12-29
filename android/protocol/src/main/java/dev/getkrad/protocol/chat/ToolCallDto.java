package dev.getkrad.protocol.chat;

import com.fasterxml.jackson.annotation.JsonProperty;
import dev.getkrad.protocol.json.Absent;
import java.util.List;

public record ToolCallDto(
        @JsonProperty("id") String id,
        @JsonProperty("name") String name,
        @JsonProperty("kind") String kind,
        @JsonProperty("summary") String summary,
        @JsonProperty("edits") List<FileEditDto> edits) {
    public ToolCallDto {
        name = Absent.text(name);
        summary = Absent.text(summary);
        edits = Absent.list(edits);
    }
}
