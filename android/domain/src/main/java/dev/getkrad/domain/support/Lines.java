package dev.getkrad.domain.support;

import java.util.Arrays;
import java.util.function.Predicate;

public final class Lines {
    private static final String BREAK = "\\R";

    private Lines() {}

    public static String first(String text, Predicate<String> wanted) {
        return Arrays.stream(text.split(BREAK)).map(String::strip)
                .filter(line -> !line.isEmpty() && wanted.test(line)).findFirst().orElse("");
    }
}
