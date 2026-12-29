package dev.getkrad.presentation.usage;

import dev.getkrad.presentation.shell.LinkView;
import java.util.List;

public record UsageState(LinkView link, List<UsageRow> agents, boolean canRefresh) {
    public UsageState {
        agents = List.copyOf(agents);
    }
}
