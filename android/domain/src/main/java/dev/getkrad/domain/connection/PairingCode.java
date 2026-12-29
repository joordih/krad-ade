package dev.getkrad.domain.connection;

import java.util.Locale;
import java.util.Optional;

public record PairingCode(String value) {
    public static final int LENGTH = 8;

    public static String clean(String typed) {
        StringBuilder kept = new StringBuilder(LENGTH);
        typed.toUpperCase(Locale.ROOT).chars()
                .filter(letter -> letter < 128 && Character.isLetterOrDigit(letter))
                .limit(LENGTH)
                .forEach(letter -> kept.append((char) letter));
        return kept.toString();
    }

    public static Optional<PairingCode> parse(String typed) {
        String code = clean(typed);
        return code.length() == LENGTH ? Optional.of(new PairingCode(code)) : Optional.empty();
    }

    @Override
    public String toString() {
        return "PairingCode[REDACTED]";
    }
}
