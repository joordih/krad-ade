package dev.getkrad.presentation.home;

import dev.getkrad.presentation.inbox.RequestRow;
import dev.getkrad.presentation.sessions.ChatRow;
import dev.getkrad.presentation.shell.LinkView;
import java.util.List;

public record HomeState(
        LinkView link, List<RequestRow> waiting, List<ChatRow> working, Capacity capacity, List<ChatRow> recent,
        int sessions) {
    public HomeState {
        waiting = List.copyOf(waiting);
        working = List.copyOf(working);
        recent = List.copyOf(recent);
    }

    public record Capacity(String source, int left) {}

    public boolean hasMore() {
        return sessions > recent.size();
    }
}
