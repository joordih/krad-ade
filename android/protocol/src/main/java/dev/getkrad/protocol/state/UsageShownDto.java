package dev.getkrad.protocol.state;

import com.fasterxml.jackson.annotation.JsonProperty;
import com.fasterxml.jackson.databind.DeserializationContext;
import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.annotation.JsonDeserialize;
import dev.getkrad.protocol.json.Absent;
import dev.getkrad.protocol.json.TaggedDeserializer;
import java.util.List;

public record UsageShownDto(
        @JsonProperty("host") JsonNode host,
        @JsonProperty(value = "harness", required = true) String harness,
        @JsonProperty("reading") Reading reading,
        @JsonProperty("note") Tag note) {

    public record Reading(@JsonProperty("fresh") Plan fresh, @JsonProperty("failed") Failed failed) {}

    public record Failed(@JsonProperty("last") Plan last, @JsonProperty("reason") Tag reason) {}

    public record Plan(@JsonProperty("plan") String plan, @JsonProperty("windows") List<Window> windows) {
        public Plan {
            windows = Absent.list(windows);
        }
    }

    public record Window(
            @JsonProperty("span") Tag span,
            @JsonProperty("scope") String scope,
            @JsonProperty("used") double used,
            @JsonProperty("resets_at") Double resetsAt,
            @JsonProperty("limited") boolean limited) {}

    @JsonDeserialize(using = TagReader.class)
    public record Tag(String name, JsonNode value) {}

    public static final class TagReader extends TaggedDeserializer<Tag> {
        @Override
        protected Tag read(String tag, JsonNode value, DeserializationContext context) {
            return new Tag(tag, value);
        }
    }
}
