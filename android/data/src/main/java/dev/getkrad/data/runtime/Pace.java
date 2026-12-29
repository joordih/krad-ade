package dev.getkrad.data.runtime;

import java.time.Duration;

public record Pace(
        Duration firstRetry, Duration longestRetry, Duration reply, Duration linger, Duration publish) {
    public static final Pace NORMAL = new Pace(
            Duration.ofSeconds(1), Duration.ofSeconds(30), Duration.ofSeconds(20), Duration.ofSeconds(20),
            Duration.ofMillis(50));
}
