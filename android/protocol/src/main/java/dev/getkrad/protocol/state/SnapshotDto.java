package dev.getkrad.protocol.state;

import com.fasterxml.jackson.annotation.JsonProperty;
import dev.getkrad.protocol.chat.ChatSummaryDto;
import dev.getkrad.protocol.json.Absent;
import java.util.List;

public record SnapshotDto(
        @JsonProperty("environments") List<EnvironmentDto> environments,
        @JsonProperty("chats") List<ChatSummaryDto> chats,
        @JsonProperty("attention") AttentionDto attention,
        @JsonProperty("usage") Usage usage,
        @JsonProperty("models") Models models,
        @JsonProperty("hosts") Hosts hosts,
        @JsonProperty("gateway") GatewayDto gateway,
        @JsonProperty("settings") SettingsDto settings) {

    public SnapshotDto {
        environments = Absent.list(environments);
        chats = Absent.list(chats);
    }

    public record Usage(@JsonProperty("shown") List<UsageShownDto> shown) {
        public Usage {
            shown = Absent.list(shown);
        }
    }

    public record Models(@JsonProperty("listed") List<ListedModelsDto> listed) {
        public Models {
            listed = Absent.list(listed);
        }
    }

    public record Hosts(
            @JsonProperty("hosts") List<HostAgents> hosts, @JsonProperty("local") List<LocalAgents> local) {
        public Hosts {
            hosts = Absent.list(hosts);
            local = Absent.list(local);
        }
    }

    public record HostAgents(
            @JsonProperty("environment") String environment, @JsonProperty("agents") List<String> agents) {
        public HostAgents {
            agents = Absent.list(agents);
        }
    }

    public record LocalAgents(@JsonProperty("place") Place place, @JsonProperty("agents") List<String> agents) {
        private static final String NATIVE = "native";

        public LocalAgents {
            agents = Absent.list(agents);
        }

        public boolean isNative() {
            return place != null && NATIVE.equals(place.place());
        }
    }

    public record Place(@JsonProperty("place") String place) {}
}
