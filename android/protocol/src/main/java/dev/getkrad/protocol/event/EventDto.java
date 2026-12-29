package dev.getkrad.protocol.event;

import com.fasterxml.jackson.annotation.JsonProperty;
import com.fasterxml.jackson.annotation.JsonSubTypes;
import com.fasterxml.jackson.annotation.JsonTypeInfo;
import com.fasterxml.jackson.databind.JsonNode;
import dev.getkrad.protocol.chat.AgentRefDto;
import dev.getkrad.protocol.chat.AskKindDto;
import dev.getkrad.protocol.chat.ChatStateDto;
import dev.getkrad.protocol.chat.MessageDto;
import dev.getkrad.protocol.json.Absent;
import dev.getkrad.protocol.state.ChangeDto;
import dev.getkrad.protocol.state.EnvironmentDto;
import dev.getkrad.protocol.state.GatewayDto;
import dev.getkrad.protocol.state.ListedModelsDto;
import dev.getkrad.protocol.state.SettingsDto;
import dev.getkrad.protocol.state.SnapshotDto;
import dev.getkrad.protocol.state.UsageShownDto;
import java.util.List;

@JsonTypeInfo(use = JsonTypeInfo.Id.NAME, property = "type", defaultImpl = EventDto.Unknown.class)
@JsonSubTypes({
    @JsonSubTypes.Type(value = EventDto.Pong.class, name = "pong"),
    @JsonSubTypes.Type(value = EventDto.ChatOpened.class, name = "chat_opened"),
    @JsonSubTypes.Type(value = EventDto.ChatStateChanged.class, name = "chat_state"),
    @JsonSubTypes.Type(value = EventDto.MessageAdded.class, name = "chat_message_added"),
    @JsonSubTypes.Type(value = EventDto.MessageChanged.class, name = "chat_message_changed"),
    @JsonSubTypes.Type(value = EventDto.MessageAppended.class, name = "chat_message_appended"),
    @JsonSubTypes.Type(value = EventDto.MessagesCut.class, name = "chat_messages_cut"),
    @JsonSubTypes.Type(value = EventDto.MessagesPrepended.class, name = "chat_messages_prepended"),
    @JsonSubTypes.Type(value = EventDto.Asked.class, name = "chat_ask"),
    @JsonSubTypes.Type(value = EventDto.AskSettled.class, name = "chat_ask_settled"),
    @JsonSubTypes.Type(value = EventDto.ChatClosed.class, name = "chat_closed"),
    @JsonSubTypes.Type(value = EventDto.EnvironmentOpened.class, name = "environment_opened"),
    @JsonSubTypes.Type(value = EventDto.EnvironmentClosed.class, name = "environment_closed"),
    @JsonSubTypes.Type(value = EventDto.EnvironmentsOrdered.class, name = "environments_ordered"),
    @JsonSubTypes.Type(value = EventDto.EnvironmentChanged.class, name = "environment_changed"),
    @JsonSubTypes.Type(value = EventDto.SettingsChanged.class, name = "settings_changed"),
    @JsonSubTypes.Type(value = EventDto.ModelsListed.class, name = "models_listed"),
    @JsonSubTypes.Type(value = EventDto.LocalAgentsFound.class, name = "local_agents_found"),
    @JsonSubTypes.Type(value = EventDto.HostAgentsFound.class, name = "host_agents_found"),
    @JsonSubTypes.Type(value = EventDto.GatewayChanged.class, name = "gateway_changed"),
    @JsonSubTypes.Type(value = EventDto.AttentionRaised.class, name = "attention_raised"),
    @JsonSubTypes.Type(value = EventDto.AttentionLeft.class, name = "attention_left"),
    @JsonSubTypes.Type(value = EventDto.AttentionCleared.class, name = "attention_history_cleared"),
    @JsonSubTypes.Type(value = EventDto.UsageChanged.class, name = "usage_shown"),
    @JsonSubTypes.Type(value = EventDto.ProblemRaised.class, name = "problem"),
})
public sealed interface EventDto {
    record Pong(@JsonProperty("request") long request) implements EventDto {}

    record ChatOpened(
            @JsonProperty(value = "chat", required = true) AgentRefDto chat,
            @JsonProperty(value = "state", required = true) ChatStateDto state) implements EventDto {}

    record ChatStateChanged(
            @JsonProperty(value = "chat", required = true) AgentRefDto chat,
            @JsonProperty(value = "state", required = true) ChatStateDto state) implements EventDto {}

    record MessageAdded(
            @JsonProperty(value = "chat", required = true) AgentRefDto chat,
            @JsonProperty("index") int index,
            @JsonProperty(value = "message", required = true) MessageDto message) implements EventDto {}

    record MessageChanged(
            @JsonProperty(value = "chat", required = true) AgentRefDto chat,
            @JsonProperty("index") int index,
            @JsonProperty(value = "message", required = true) MessageDto message) implements EventDto {}

    record MessageAppended(
            @JsonProperty(value = "chat", required = true) AgentRefDto chat,
            @JsonProperty("index") int index,
            @JsonProperty("text") String text) implements EventDto {
        public MessageAppended {
            text = Absent.text(text);
        }
    }

    record MessagesCut(
            @JsonProperty(value = "chat", required = true) AgentRefDto chat,
            @JsonProperty("len") int length) implements EventDto {}

    record MessagesPrepended(
            @JsonProperty(value = "chat", required = true) AgentRefDto chat,
            @JsonProperty("count") int count) implements EventDto {}

    record Asked(
            @JsonProperty(value = "chat", required = true) AgentRefDto chat,
            @JsonProperty(value = "ask", required = true) long ask,
            @JsonProperty(value = "kind", required = true) AskKindDto kind) implements EventDto {}

    record AskSettled(
            @JsonProperty(value = "chat", required = true) AgentRefDto chat,
            @JsonProperty(value = "ask", required = true) long ask) implements EventDto {}

    record ChatClosed(@JsonProperty(value = "chat", required = true) AgentRefDto chat) implements EventDto {}

    record EnvironmentOpened(@JsonProperty(value = "environment", required = true) EnvironmentDto environment)
            implements EventDto {}

    record EnvironmentClosed(@JsonProperty("environment") String environment) implements EventDto {}

    record EnvironmentsOrdered(@JsonProperty("order") List<String> order) implements EventDto {
        public EnvironmentsOrdered {
            order = Absent.list(order);
        }
    }

    record EnvironmentChanged(
            @JsonProperty("environment") String environment,
            @JsonProperty("changes") List<ChangeDto> changes) implements EventDto {
        public EnvironmentChanged {
            changes = Absent.list(changes);
        }
    }

    record SettingsChanged(@JsonProperty(value = "settings", required = true) SettingsDto settings)
            implements EventDto {}

    record ModelsListed(@JsonProperty(value = "listed", required = true) ListedModelsDto listed)
            implements EventDto {}

    record LocalAgentsFound(
            @JsonProperty("place") SnapshotDto.Place place,
            @JsonProperty("agents") List<String> agents) implements EventDto {
        public SnapshotDto.LocalAgents found() {
            return new SnapshotDto.LocalAgents(place, agents);
        }
    }

    record HostAgentsFound(
            @JsonProperty("environment") String environment,
            @JsonProperty("agents") List<String> agents) implements EventDto {
        public HostAgentsFound {
            agents = Absent.list(agents);
        }
    }

    record GatewayChanged(@JsonProperty(value = "state", required = true) GatewayDto state) implements EventDto {}

    record AttentionRaised(
            @JsonProperty(value = "target", required = true) AgentRefDto target,
            @JsonProperty("kind") String kind,
            @JsonProperty("title") String title,
            @JsonProperty("at") String at) implements EventDto {}

    record AttentionLeft(@JsonProperty(value = "target", required = true) AgentRefDto target) implements EventDto {}

    record AttentionCleared() implements EventDto {}

    record UsageChanged(
            @JsonProperty("host") JsonNode host,
            @JsonProperty(value = "harness", required = true) String harness,
            @JsonProperty("reading") UsageShownDto.Reading reading,
            @JsonProperty("note") UsageShownDto.Tag note) implements EventDto {
        public UsageShownDto shown() {
            return new UsageShownDto(host, harness, reading, note);
        }
    }

    record ProblemRaised(@JsonProperty("message") String message) implements EventDto {
        public ProblemRaised {
            message = Absent.text(message);
        }
    }

    record Unknown() implements EventDto {}
}
