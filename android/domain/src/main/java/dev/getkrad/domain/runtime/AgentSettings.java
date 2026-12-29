package dev.getkrad.domain.runtime;

import dev.getkrad.domain.agents.AgentChoice;
import dev.getkrad.domain.agents.Harness;
import java.util.List;
import java.util.Map;

public record AgentSettings(
        Harness preferred,
        boolean prefersAcp,
        List<Harness> custom,
        Map<Harness, AgentChoice> defaults,
        Map<Harness, List<String>> typedModels,
        Map<Harness, String> customNames) {

    public static final AgentSettings DEFAULT =
            new AgentSettings(Harness.CLAUDE_CODE, false, List.of(), Map.of(), Map.of(), Map.of());

    public AgentSettings {
        custom = List.copyOf(custom);
        defaults = Map.copyOf(defaults);
        typedModels = Map.copyOf(typedModels);
        customNames = Map.copyOf(customNames);
    }

    public AgentChoice startingWith(Harness harness) {
        return defaults.getOrDefault(harness, AgentChoice.of(harness));
    }

    public String label(Harness harness) {
        return customNames.getOrDefault(harness, harness.label());
    }
}
