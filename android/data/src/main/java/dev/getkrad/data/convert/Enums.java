package dev.getkrad.data.convert;

import java.util.Locale;

final class Enums {
    private Enums() {}

    static <E extends Enum<E>> E named(Class<E> type, String wire, E otherwise) {
        if (wire == null) {
            return otherwise;
        }
        String wanted = wire.toUpperCase(Locale.ROOT);
        for (E known : type.getEnumConstants()) {
            if (known.name().equals(wanted)) {
                return known;
            }
        }
        return otherwise;
    }
}
