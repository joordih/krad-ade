package dev.getkrad.domain.sessions;

import java.util.List;

public record Session(long id, Long project, String name, List<Long> terminals, Long lastChat, boolean muted) {
    public Session {
        terminals = List.copyOf(terminals);
    }
}
