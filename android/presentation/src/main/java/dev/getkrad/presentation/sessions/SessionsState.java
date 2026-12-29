package dev.getkrad.presentation.sessions;

import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.presentation.shell.LinkView;
import java.util.List;

public record SessionsState(LinkView link, List<ProjectGroup> groups, AgentRef selected, boolean canStart) {
    public SessionsState {
        groups = List.copyOf(groups);
    }
}
