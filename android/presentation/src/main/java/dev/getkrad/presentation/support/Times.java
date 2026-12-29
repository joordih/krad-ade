package dev.getkrad.presentation.support;

import java.time.Instant;
import java.time.ZoneId;
import java.time.format.DateTimeFormatter;
import java.util.Locale;

public final class Times {
    private static final DateTimeFormatter SHORT = DateTimeFormatter.ofPattern("d MMM, HH:mm", Locale.ENGLISH);

    private Times() {}

    public static String shown(Instant instant) {
        return instant == null ? "" : SHORT.format(instant.atZone(ZoneId.systemDefault()));
    }
}
