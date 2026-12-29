package dev.getkrad.data.convert;

import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.agents.Harness;
import dev.getkrad.domain.chat.ChatLog;
import dev.getkrad.domain.runtime.Contents;
import dev.getkrad.protocol.state.SnapshotDto;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Function;
import java.util.stream.Collectors;

public final class SnapshotConverter {
    private SnapshotConverter() {}

    public static Contents contents(SnapshotDto dto) {
        Map<AgentRef, ChatLog> chats = dto.chats().stream().map(ChatConverter::log)
                .collect(Collectors.toMap(ChatLog::ref, Function.identity(), (first, last) -> last));
        return new Contents(
                dto.environments().stream().map(EnvironmentConverter::environment).collect(Collectors.toList()),
                chats,
                CatalogConverter.attention(dto.attention()),
                dto.usage() == null
                        ? List.of() : dto.usage().shown().stream().map(CatalogConverter::usage)
                                .collect(Collectors.toList()),
                dto.models() == null
                        ? List.of() : dto.models().listed().stream().map(CatalogConverter::models)
                                .collect(Collectors.toList()),
                detected(dto.hosts()),
                CatalogConverter.settings(dto.settings()),
                dto.gateway() != null && dto.gateway().isReady(),
                null);
    }

    private static Map<String, List<Harness>> detected(SnapshotDto.Hosts hosts) {
        Map<String, List<Harness>> detected = new HashMap<>();
        if (hosts == null) {
            return detected;
        }
        hosts.hosts().stream().filter(host -> host.environment() != null)
                .forEach(host -> detected.put(host.environment(), CatalogConverter.harnesses(host.agents())));
        hosts.local().stream().filter(SnapshotDto.LocalAgents::isNative)
                .forEach(local -> detected.put(
                        Contents.THIS_COMPUTER, CatalogConverter.harnesses(local.agents())));
        return detected;
    }
}
