package dev.getkrad.presentation.inbox;

import dev.getkrad.presentation.navigation.Route;
import dev.getkrad.presentation.shell.LinkView;
import java.util.List;

public record InboxState(
        LinkView link, List<RequestRow> waiting, List<RequestRow> history, Route selected, boolean canClear) {
    public InboxState {
        waiting = List.copyOf(waiting);
        history = List.copyOf(history);
    }
}
