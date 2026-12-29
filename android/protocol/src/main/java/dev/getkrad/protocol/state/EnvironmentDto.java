package dev.getkrad.protocol.state;

import com.fasterxml.jackson.annotation.JsonProperty;
import com.fasterxml.jackson.databind.JsonNode;
import dev.getkrad.protocol.json.Absent;
import java.util.List;

public record EnvironmentDto(
        @JsonProperty(value = "name", required = true) String name,
        @JsonProperty("title") String title,
        @JsonProperty("host") JsonNode host,
        @JsonProperty("nodes") List<NodeDto> nodes,
        @JsonProperty("groups") List<GroupDto> groups,
        @JsonProperty("sessions") List<SessionDto> sessions,
        @JsonProperty("next_id") long nextId) {
    public EnvironmentDto {
        nodes = Absent.list(nodes);
        groups = Absent.list(groups);
        sessions = Absent.list(sessions);
    }
}
