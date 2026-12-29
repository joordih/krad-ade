package dev.getkrad.domain.usage;

import dev.getkrad.domain.agents.Harness;
import java.util.List;
import java.util.Objects;

public record UsageShown(String host, Harness harness, String plan, List<UsageWindow> windows, String problem) {
    public UsageShown {
        windows = List.copyOf(windows);
    }

    public boolean isSameSource(UsageShown other) {
        return harness.equals(other.harness) && Objects.equals(host, other.host);
    }
}
