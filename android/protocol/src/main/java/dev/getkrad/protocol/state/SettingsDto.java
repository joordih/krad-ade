package dev.getkrad.protocol.state;

import com.fasterxml.jackson.annotation.JsonProperty;
import dev.getkrad.protocol.json.Absent;
import java.util.List;
import java.util.Map;

public record SettingsDto(
        @JsonProperty("default_harness") String defaultHarness,
        @JsonProperty("offered_twin") String offeredTwin,
        @JsonProperty("harness_models") Map<String, List<String>> harnessModels,
        @JsonProperty("chat_defaults") Map<String, Choice> chatDefaults,
        @JsonProperty("model_preferences") Preferences preferences,
        @JsonProperty("acp") Acp acp) {

    private static final String ACP_TWIN = "Acp";

    public SettingsDto {
        harnessModels = Absent.map(harnessModels);
        chatDefaults = Absent.map(chatDefaults);
    }

    public boolean prefersAcp() {
        return ACP_TWIN.equals(offeredTwin);
    }

    public record Choice(
            @JsonProperty("model") String model,
            @JsonProperty("effort") String effort,
            @JsonProperty("mode") String mode) {}

    public record Preferences(@JsonProperty("defaults") Map<String, String> defaults) {
        public Preferences {
            defaults = Absent.map(defaults);
        }
    }

    public record Acp(@JsonProperty("agents") List<Agent> agents) {
        public Acp {
            agents = Absent.list(agents);
        }
    }

    public record Agent(@JsonProperty("id") String id, @JsonProperty("name") String name) {}
}
