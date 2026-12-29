package dev.getkrad.protocol.chat;

import com.fasterxml.jackson.annotation.JsonProperty;
import dev.getkrad.protocol.json.Absent;
import java.util.List;

public record ChatStateDto(
        @JsonProperty("harness") String harness,
        @JsonProperty("working") boolean working,
        @JsonProperty("alive") boolean alive,
        @JsonProperty("resume") String resume,
        @JsonProperty("model") String model,
        @JsonProperty("chosen_model") String chosenModel,
        @JsonProperty("effort") String effort,
        @JsonProperty("permission_mode") String permissionMode,
        @JsonProperty("context") Context context,
        @JsonProperty("queued") List<Prompt> queued,
        @JsonProperty("problem") String problem,
        @JsonProperty("notices") List<String> notices,
        @JsonProperty("earlier") boolean earlier,
        @JsonProperty("acp") Acp acp,
        @JsonProperty("launch") String launch) {

    private static final String STARTING = "starting";

    public ChatStateDto {
        queued = Absent.list(queued);
        notices = Absent.list(notices);
    }

    public boolean isStarting() {
        return STARTING.equals(launch);
    }

    public record Context(@JsonProperty("tokens") Long tokens, @JsonProperty("window") Long window) {}

    public record Prompt(@JsonProperty("text") String text) {
        public Prompt {
            text = Absent.text(text);
        }
    }

    public record Acp(@JsonProperty("modes") Modes modes) {}

    public record Modes(@JsonProperty("current") String current, @JsonProperty("available") List<Mode> available) {
        public Modes {
            available = Absent.list(available);
        }
    }

    public record Mode(@JsonProperty("id") String id, @JsonProperty("name") String name) {}
}
