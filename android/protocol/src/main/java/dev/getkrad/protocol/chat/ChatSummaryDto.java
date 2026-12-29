package dev.getkrad.protocol.chat;

import com.fasterxml.jackson.annotation.JsonProperty;
import dev.getkrad.protocol.json.Absent;
import java.util.List;

public record ChatSummaryDto(
        @JsonProperty(value = "state", required = true) ChatStateDto state,
        @JsonProperty(value = "tail", required = true) ChatPageDto tail,
        @JsonProperty("asks") List<AskDto> asks) {
    public ChatSummaryDto {
        asks = Absent.list(asks);
    }
}
