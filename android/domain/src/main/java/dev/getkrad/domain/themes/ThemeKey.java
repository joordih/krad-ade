package dev.getkrad.domain.themes;

public record ThemeKey(Source source, String computer, String id) {
    public enum Source { BUILT_IN, IMPORTED, COMPUTER }

    public static ThemeKey builtIn(String id) {
        return new ThemeKey(Source.BUILT_IN, null, id);
    }

    public static ThemeKey imported(String id) {
        return new ThemeKey(Source.IMPORTED, null, id);
    }

    public static ThemeKey of(String computer, String id) {
        return new ThemeKey(Source.COMPUTER, computer, id);
    }
}
