package dev.getkrad.data.pairing;

import java.util.Optional;
import java.util.regex.Pattern;

public record PairingToken(String value) {
    private static final Pattern COOKIE = Pattern.compile("[A-Za-z0-9._-]{1,512}");

    public static Optional<PairingToken> parse(String value) {
        return value != null && COOKIE.matcher(value).matches()
                ? Optional.of(new PairingToken(value)) : Optional.empty();
    }

    @Override
    public String toString() {
        return "PairingToken[REDACTED]";
    }
}
