package dev.getkrad.protocol.chat;

import com.fasterxml.jackson.annotation.JsonProperty;
import dev.getkrad.protocol.json.Absent;
import java.util.List;

public record ChatPageDto(
        @JsonProperty(value = "chat", required = true) AgentRefDto chat,
        @JsonProperty("len") int length,
        @JsonProperty("from") int from,
        @JsonProperty("messages") List<MessageDto> messages) {
    public ChatPageDto {
        messages = Absent.list(messages);
    }
}
