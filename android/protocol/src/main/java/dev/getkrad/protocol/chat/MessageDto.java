package dev.getkrad.protocol.chat;

import com.fasterxml.jackson.annotation.JsonProperty;
import dev.getkrad.protocol.json.Absent;
import java.util.List;
import java.util.Map;

public record MessageDto(
        @JsonProperty("speaker") String speaker,
        @JsonProperty("text") String text,
        @JsonProperty("parts") List<AnswerPartDto> parts,
        @JsonProperty("error") String error,
        @JsonProperty("running") boolean running,
        @JsonProperty("checklist") List<Item> checklist,
        @JsonProperty("tool_outputs") Map<String, Output> outputs) {

    private static final String USER = "user";

    public MessageDto {
        text = Absent.text(text);
        parts = Absent.list(parts);
        checklist = Absent.list(checklist);
        outputs = Absent.map(outputs);
    }

    public boolean isFromUser() {
        return USER.equalsIgnoreCase(speaker);
    }

    public record Item(@JsonProperty("text") String text, @JsonProperty("status") String status) {
        public Item {
            text = Absent.text(text);
        }
    }

    public record Output(@JsonProperty("text") String text, @JsonProperty("failure") String failure) {
        public Output {
            text = Absent.text(text);
        }
    }
}
