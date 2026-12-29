package dev.getkrad.domain.agents;

import java.util.List;
import java.util.Map;

public final class Effort {
    public static final List<String> CLAUDE = List.of("low", "medium", "high", "xhigh", "max");

    private static final String DEFAULT = "Default effort";
    private static final Map<String, String> LABELS = Map.of(
            "minimal", "Minimal", "low", "Low", "medium", "Medium", "high", "High",
            "xhigh", "Extra high", "max", "Max", "ultra", "Ultra");

    private Effort() {}

    public static String label(String effort) {
        return effort == null ? DEFAULT : LABELS.getOrDefault(effort, effort);
    }
}
