package dev.getkrad.domain.connection;

import java.util.Arrays;
import java.util.Optional;

public record PairingLink(Computer computer, String code) {
    private static final String APP_SCHEME = "krad://";
    private static final String CODE_KEY = "pair=";
    private static final String MACHINE_KEY = "at=";

    public static Optional<PairingLink> parse(String scanned) {
        String text = scanned.strip();
        int cut = text.indexOf('#');
        if (cut < 0) {
            return Optional.empty();
        }
        String address = text.startsWith(APP_SCHEME)
                ? text.substring(APP_SCHEME.length(), cut) : text.substring(0, cut);
        String[] pairs = text.substring(cut + 1).split("&");
        Optional<PairingCode> code = value(pairs, CODE_KEY).flatMap(PairingCode::parse);
        return Computer.parse(address).flatMap(computer -> code.map(known -> new PairingLink(
                computer.at(value(pairs, MACHINE_KEY).orElse(null)), known.value())));
    }

    private static Optional<String> value(String[] pairs, String key) {
        return Arrays.stream(pairs)
                .filter(pair -> pair.startsWith(key))
                .map(pair -> pair.substring(key.length()))
                .findFirst();
    }

    @Override
    public String toString() {
        return "PairingLink[" + computer.origin() + "]";
    }
}
