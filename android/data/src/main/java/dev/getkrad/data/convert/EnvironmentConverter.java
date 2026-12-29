package dev.getkrad.data.convert;

import com.fasterxml.jackson.databind.JsonNode;
import dev.getkrad.domain.agents.Harness;
import dev.getkrad.domain.sessions.AgentState;
import dev.getkrad.domain.sessions.Environment;
import dev.getkrad.domain.sessions.Node;
import dev.getkrad.domain.sessions.NodeKind;
import dev.getkrad.domain.sessions.Project;
import dev.getkrad.domain.sessions.Session;
import dev.getkrad.domain.support.Lists;
import dev.getkrad.protocol.state.ChangeDto;
import dev.getkrad.protocol.state.EnvironmentDto;
import dev.getkrad.protocol.state.GroupDto;
import dev.getkrad.protocol.state.NodeDto;
import dev.getkrad.protocol.state.SessionDto;
import java.util.Map;
import java.util.stream.Collectors;

public final class EnvironmentConverter {
    private static final String LOCAL = "local";
    private static final String LOCAL_HOST = "{\"kind\":\"local\"}";
    private static final Map<String, AgentState> STATES = Map.of(
            "Working", AgentState.WORKING, "WaitingForInput", AgentState.WAITING, "Done", AgentState.DONE);

    private EnvironmentConverter() {}

    public static String host(JsonNode host) {
        return host == null || host.isNull() ? LOCAL_HOST : host.toString();
    }

    private static boolean isLocal(JsonNode host) {
        return host == null || host.isNull() || LOCAL.equals(host.path("kind").asText());
    }

    public static Environment environment(EnvironmentDto dto) {
        return new Environment(
                dto.name(),
                dto.title(),
                host(dto.host()),
                isLocal(dto.host()),
                dto.nodes().stream().map(EnvironmentConverter::node).collect(Collectors.toList()),
                dto.groups().stream().map(EnvironmentConverter::project).collect(Collectors.toList()),
                dto.sessions().stream().map(EnvironmentConverter::session).collect(Collectors.toList()),
                Math.max(dto.nextId(), 1));
    }

    private static Node node(NodeDto dto) {
        return new Node(
                dto.id(),
                dto.title(),
                STATES.getOrDefault(dto.state() == null ? "" : dto.state(), AgentState.IDLE),
                dto.harness() == null ? null : new Harness(dto.harness()),
                dto.resume(),
                dto.group(),
                Enums.named(NodeKind.class, dto.kind(), NodeKind.TERMINAL));
    }

    private static Project project(GroupDto dto) {
        return new Project(dto.id(), dto.name(), dto.root());
    }

    private static Session session(SessionDto dto) {
        return new Session(dto.id(), dto.group(), dto.name(), dto.terminals(), dto.lastChat(), dto.isMuted());
    }

    public static Environment apply(Environment environment, ChangeDto change) {
        if (change instanceof ChangeDto.Node placed) {
            return environment.placing(node(placed.node()), placed.index());
        }
        if (change instanceof ChangeDto.NodeRemoved removed) {
            return environment.withNodes(Lists.without(environment.nodes(), node -> node.id() == removed.id()));
        }
        if (change instanceof ChangeDto.Group placed) {
            return environment.placing(project(placed.group()), placed.index());
        }
        if (change instanceof ChangeDto.GroupRemoved removed) {
            return environment.withProjects(
                    Lists.without(environment.projects(), project -> project.id() == removed.id()));
        }
        if (change instanceof ChangeDto.Session placed) {
            return environment.placing(session(placed.session()), placed.index());
        }
        if (change instanceof ChangeDto.SessionRemoved removed) {
            return environment.withSessions(
                    Lists.without(environment.sessions(), session -> session.id() == removed.id()));
        }
        if (change instanceof ChangeDto.NextId next) {
            return environment.withNextNode(next.next());
        }
        if (change instanceof ChangeDto.Title title) {
            return environment.withTitle(title.title());
        }
        if (change instanceof ChangeDto.Host host) {
            return environment.withHost(host(host.host()), isLocal(host.host()));
        }
        return environment;
    }
}
