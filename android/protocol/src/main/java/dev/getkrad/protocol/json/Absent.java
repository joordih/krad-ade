package dev.getkrad.protocol.json;

import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.stream.Collectors;

public final class Absent {
    private Absent() {}

    public static <T> List<T> list(List<T> items) {
        return items == null ? List.of() : items.stream().filter(Objects::nonNull).collect(Collectors.toList());
    }

    public static <K, V> Map<K, V> map(Map<K, V> fields) {
        Map<K, V> known = new HashMap<>();
        if (fields != null) {
            fields.forEach((key, value) -> {
                if (value != null) {
                    known.put(key, value);
                }
            });
        }
        return Map.copyOf(known);
    }

    public static String text(String value) {
        return value == null ? "" : value;
    }
}
