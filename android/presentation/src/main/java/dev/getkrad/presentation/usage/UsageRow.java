package dev.getkrad.presentation.usage;

import dev.getkrad.domain.agents.Harness;
import dev.getkrad.domain.runtime.AgentSettings;
import dev.getkrad.domain.usage.UsageShown;
import dev.getkrad.domain.usage.UsageWindow;
import dev.getkrad.presentation.support.Times;
import java.util.List;
import java.util.stream.Collectors;

public record UsageRow(Harness harness, String agent, String plan, List<Window> windows, String problem) {
    public enum Level { PLENTY, LOW, NONE }

    public UsageRow {
        windows = List.copyOf(windows);
    }

    public record Window(String name, int left, Level level, String resets) {
        private static final int LOW_FROM = 20;

        static Window of(UsageWindow window) {
            String at = Times.shown(window.resetsAt());
            int left = window.left();
            Level level = left == 0 ? Level.NONE : left <= LOW_FROM ? Level.LOW : Level.PLENTY;
            return new Window(window.name(), left, level, at.isEmpty() ? "" : "Resets " + at);
        }
    }

    public static UsageRow of(AgentSettings settings, UsageShown shown) {
        return new UsageRow(
                shown.harness(), settings.label(shown.harness()), shown.plan() == null ? "" : shown.plan(),
                shown.windows().stream().map(Window::of).collect(Collectors.toList()), shown.problem());
    }
}
