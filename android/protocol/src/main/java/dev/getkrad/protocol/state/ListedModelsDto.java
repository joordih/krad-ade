package dev.getkrad.protocol.state;

import com.fasterxml.jackson.annotation.JsonProperty;
import com.fasterxml.jackson.databind.JsonNode;
import dev.getkrad.protocol.json.Absent;
import java.util.List;

public record ListedModelsDto(
        @JsonProperty("host") JsonNode host,
        @JsonProperty(value = "harness", required = true) String harness,
        @JsonProperty("models") List<Offer> models) {
    public ListedModelsDto {
        models = Absent.list(models);
    }

    public record Offer(
            @JsonProperty(value = "value", required = true) String value,
            @JsonProperty("name") String name,
            @JsonProperty("description") String description,
            @JsonProperty("efforts") List<String> efforts,
            @JsonProperty("default_effort") String defaultEffort,
            @JsonProperty("recommended") boolean recommended,
            @JsonProperty("aliases") List<String> aliases) {
        public Offer {
            efforts = Absent.list(efforts);
            aliases = Absent.list(aliases);
        }
    }
}
