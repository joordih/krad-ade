package dev.getkrad.protocol.state;

import com.fasterxml.jackson.annotation.JsonAlias;
import com.fasterxml.jackson.annotation.JsonProperty;
import dev.getkrad.protocol.chat.AgentRefDto;
import dev.getkrad.protocol.json.Absent;
import java.util.List;

public record AttentionDto(
        @JsonProperty("waiting") List<Entry> waiting, @JsonProperty("history") List<Entry> history) {
    public AttentionDto {
        waiting = Absent.list(waiting);
        history = Absent.list(history);
    }

    public record Entry(
            @JsonProperty(value = "target", required = true) AgentRefDto target,
            @JsonProperty("kind") String kind,
            @JsonProperty("title") String title,
            @JsonProperty("at") @JsonAlias("since") String at) {
        public Entry {
            title = Absent.text(title);
        }
    }
}
