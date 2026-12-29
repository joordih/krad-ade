package dev.getkrad.domain.themes;

import java.util.List;

public record Theme(
        String id,
        String name,
        Appearance appearance,
        Credit credit,
        Interface colors,
        Terminal terminal,
        Syntax syntax) {

    public static final int ANSI_COLORS = 16;

    public record Credit(String author, String license, String url) {}

    public record Interface(
            ThemeColor background, ThemeColor surface, ThemeColor panel, ThemeColor text, ThemeColor mutedText,
            ThemeColor accent, ThemeColor onAccent, ThemeColor success, ThemeColor warning, ThemeColor error,
            ThemeColor info) {}

    public record Terminal(
            ThemeColor background, ThemeColor foreground, ThemeColor cursor, ThemeColor selection,
            List<ThemeColor> ansi) {
        public Terminal {
            ansi = List.copyOf(ansi);
            if (ansi.size() != ANSI_COLORS) {
                throw new IllegalArgumentException("a terminal has " + ANSI_COLORS + " ANSI colors");
            }
        }
    }

    public record Syntax(
            ThemeColor comment, ThemeColor keyword, ThemeColor string, ThemeColor escape, ThemeColor number,
            ThemeColor constant, ThemeColor attribute, ThemeColor type, ThemeColor operator, ThemeColor function,
            ThemeColor property, ThemeColor tag, ThemeColor variable, ThemeColor punctuation) {}
}
