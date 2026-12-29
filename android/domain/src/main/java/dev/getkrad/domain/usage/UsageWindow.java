package dev.getkrad.domain.usage;

import java.time.Instant;

public record UsageWindow(String span, String scope, int used, Instant resetsAt, boolean limited) {
    private static final int FULL = 100;

    public int left() {
        return limited ? 0 : Math.max(FULL - used, 0);
    }

    public String name() {
        return scope == null ? span : span + " · " + scope;
    }
}
