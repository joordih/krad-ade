package dev.getkrad.domain.connection;

import java.util.Set;

public sealed interface LinkStatus {
    LinkStatus IDLE = new Idle();
    LinkStatus CONNECTING = new Connecting();

    record Idle() implements LinkStatus {}

    record Connecting() implements LinkStatus {}

    record Open(Set<Permission> permissions) implements LinkStatus {
        public Open {
            permissions = Set.copyOf(permissions);
        }
    }

    record Waiting(long seconds) implements LinkStatus {}

    record Refused(String message) implements LinkStatus {}

    record Incompatible(String message) implements LinkStatus {}

    record Unresponsive(String message) implements LinkStatus {}

    default boolean allows(Permission permission) {
        return this instanceof Open open && open.permissions().contains(permission);
    }

    default boolean isFinal() {
        return this instanceof Refused || this instanceof Incompatible || this instanceof Unresponsive;
    }
}
