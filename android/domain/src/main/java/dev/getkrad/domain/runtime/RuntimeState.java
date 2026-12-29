package dev.getkrad.domain.runtime;

import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.chat.ChatLog;
import dev.getkrad.domain.connection.Computer;
import dev.getkrad.domain.connection.LinkStatus;
import dev.getkrad.domain.connection.Permission;
import dev.getkrad.domain.sessions.Environment;
import dev.getkrad.domain.sessions.Node;
import java.util.Optional;

public record RuntimeState(
        long generation, long link, Computer computer, LinkStatus status, boolean synced, Contents contents) {
    public static final RuntimeState EMPTY = new RuntimeState(0, 0, null, LinkStatus.IDLE, false, Contents.EMPTY);

    public boolean allows(Permission permission) {
        return synced && status.allows(permission);
    }

    public boolean isCurrent(long wanted) {
        return generation == wanted;
    }

    public boolean isSameLink(long wanted) {
        return synced && link == wanted;
    }

    public Optional<ChatLog> chat(AgentRef ref) {
        return Optional.ofNullable(contents.chats().get(ref));
    }

    public Optional<Environment> environment(String name) {
        return contents.environments().stream().filter(known -> known.name().equals(name)).findFirst();
    }

    public Optional<Node> node(AgentRef ref) {
        return environment(ref.environment()).flatMap(environment -> environment.node(ref.terminal()));
    }

    public RuntimeState connecting(long nextLink) {
        return new RuntimeState(generation, nextLink, computer, LinkStatus.CONNECTING, false, contents);
    }

    public RuntimeState withStatus(LinkStatus next) {
        return new RuntimeState(generation, link, computer, next, synced && next instanceof LinkStatus.Open, contents);
    }

    public RuntimeState withContents(Contents next) {
        return new RuntimeState(generation, link, computer, status, synced, next);
    }

    public RuntimeState synced(Contents next) {
        return new RuntimeState(generation, link, computer, status, true, next);
    }
}
