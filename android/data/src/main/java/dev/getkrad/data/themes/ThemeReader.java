package dev.getkrad.data.themes;

import dev.getkrad.domain.themes.Appearance;
import dev.getkrad.domain.themes.InvalidTheme;
import dev.getkrad.domain.themes.Palette;
import dev.getkrad.domain.themes.Theme;
import dev.getkrad.domain.themes.ThemeColor;
import dev.getkrad.protocol.json.JsonCodec;
import dev.getkrad.protocol.theme.ThemeDto;
import java.io.IOException;
import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;

public final class ThemeReader {
    public static final int LARGEST_FILE = 256 * 1024;

    private static final int LONGEST_TEXT = 200;
    private static final String LIGHT = "light";
    private static final String DARK = "dark";

    private final JsonCodec codec;

    public ThemeReader(JsonCodec codec) {
        this.codec = codec;
    }

    public Theme read(byte[] json) throws InvalidTheme {
        if (json.length > LARGEST_FILE) {
            throw new InvalidTheme("This file is too large to be a theme.");
        }
        try {
            return theme(codec.read(json, ThemeDto.class));
        } catch (IOException unreadable) {
            throw new InvalidTheme("This file is not a Krad theme.");
        }
    }

    public Theme theme(ThemeDto dto) throws InvalidTheme {
        if (dto.colors() == null || dto.terminal() == null || dto.syntax() == null) {
            throw new InvalidTheme("A theme needs interface, terminal and syntax colors.");
        }
        return new Theme(
                text("id", dto.id()),
                text("name", dto.name()),
                appearance(dto.appearance()),
                credit(dto.credit()),
                colors(dto.colors()),
                terminal(dto.terminal()),
                syntax(dto.syntax()));
    }

    private static String text(String field, String value) throws InvalidTheme {
        boolean usable = value != null && !value.isBlank() && value.length() <= LONGEST_TEXT
                && value.chars().noneMatch(Character::isISOControl);
        if (!usable) {
            throw new InvalidTheme("The " + field + " of this theme is missing or not valid.");
        }
        return value;
    }

    private static Appearance appearance(String value) throws InvalidTheme {
        if (LIGHT.equals(value)) {
            return Appearance.LIGHT;
        }
        if (DARK.equals(value)) {
            return Appearance.DARK;
        }
        throw new InvalidTheme("The appearance of a theme is light or dark.");
    }

    private static Theme.Credit credit(ThemeDto.Credit dto) throws InvalidTheme {
        return dto == null ? null : new Theme.Credit(
                text("credit", dto.author()), text("license", dto.license()), text("credit link", dto.url()));
    }

    static ThemeColor color(String field, String value) throws InvalidTheme {
        return ThemeColor.parse(value)
                .orElseThrow(() -> new InvalidTheme("The color " + field + " is missing or not #rrggbb."));
    }

    private static Theme.Interface colors(ThemeDto.Interface dto) throws InvalidTheme {
        return new Theme.Interface(
                color("background", dto.background()),
                color("surface", dto.surface()),
                color("panel", dto.panel()),
                color("text", dto.text()),
                color("muted_text", dto.mutedText()),
                color("accent", dto.accent()),
                color("on_accent", dto.onAccent()),
                color("success", dto.success()),
                color("warning", dto.warning()),
                color("error", dto.error()),
                color("info", dto.info()));
    }

    private static Theme.Terminal terminal(ThemeDto.Terminal dto) throws InvalidTheme {
        List<String> ansi = dto.ansi();
        if (ansi == null || ansi.size() != Theme.ANSI_COLORS) {
            throw new InvalidTheme("A theme needs " + Theme.ANSI_COLORS + " ANSI colors.");
        }
        ThemeColor[] colors = new ThemeColor[Theme.ANSI_COLORS];
        for (int index = 0; index < colors.length; index++) {
            colors[index] = color("ansi " + index, ansi.get(index));
        }
        return new Theme.Terminal(
                color("terminal background", dto.background()),
                color("terminal foreground", dto.foreground()),
                color("cursor", dto.cursor()),
                color("selection", dto.selection()),
                List.of(colors));
    }

    private static Theme.Syntax syntax(ThemeDto.Syntax dto) throws InvalidTheme {
        return new Theme.Syntax(
                color("comment", dto.comment()),
                color("keyword", dto.keyword()),
                color("string", dto.string()),
                color("escape", dto.escape()),
                color("number", dto.number()),
                color("constant", dto.constant()),
                color("attribute", dto.attribute()),
                color("type", dto.type()),
                color("operator", dto.operator()),
                color("function", dto.function()),
                color("property", dto.property()),
                color("tag", dto.tag()),
                color("variable", dto.variable()),
                color("punctuation", dto.punctuation()));
    }

    public static Palette palette(boolean dark, Map<String, String> painted) throws InvalidTheme {
        return new Palette(
                dark,
                painted(painted, "backdrop"),
                painted(painted, "backdrop_end"),
                painted(painted, "text_strong"),
                painted(painted, "text"),
                painted(painted, "text_subtle"),
                painted(painted, "text_muted"),
                painted(painted, "text_disabled"),
                painted(painted, "surface"),
                painted(painted, "selected_row"),
                painted(painted, "panel"),
                painted(painted, "chip"),
                painted(painted, "chip_text"),
                painted(painted, "accent"),
                painted(painted, "accent_pressed"),
                painted(painted, "on_accent"),
                painted(painted, "attention"),
                painted(painted, "success"),
                painted(painted, "warning"),
                painted(painted, "error"),
                painted(painted, "info"),
                new Palette.Code(
                        painted(painted, "keyword"),
                        painted(painted, "string"),
                        painted(painted, "comment"),
                        painted(painted, "number"),
                        painted(painted, "type")));
    }

    private static ThemeColor painted(Map<String, String> painted, String name) throws InvalidTheme {
        return color(name, painted.get(name));
    }

    static ThemeDto write(Theme theme) {
        Theme.Interface ui = theme.colors();
        Theme.Terminal terminal = theme.terminal();
        Theme.Syntax syntax = theme.syntax();
        Theme.Credit credit = theme.credit();
        return new ThemeDto(
                theme.id(),
                theme.name(),
                theme.appearance() == Appearance.LIGHT ? LIGHT : DARK,
                credit == null ? null : new ThemeDto.Credit(credit.author(), credit.license(), credit.url()),
                new ThemeDto.Interface(
                        ui.background().hex(), ui.surface().hex(), ui.panel().hex(), ui.text().hex(),
                        ui.mutedText().hex(), ui.accent().hex(), ui.onAccent().hex(), ui.success().hex(),
                        ui.warning().hex(), ui.error().hex(), ui.info().hex()),
                new ThemeDto.Terminal(
                        terminal.background().hex(), terminal.foreground().hex(), terminal.cursor().hex(),
                        terminal.selection().hex(), terminal.ansi().stream().map(ThemeColor::hex)
                                .collect(Collectors.toList())),
                new ThemeDto.Syntax(
                        syntax.comment().hex(), syntax.keyword().hex(), syntax.string().hex(), syntax.escape().hex(),
                        syntax.number().hex(), syntax.constant().hex(), syntax.attribute().hex(),
                        syntax.type().hex(), syntax.operator().hex(), syntax.function().hex(),
                        syntax.property().hex(), syntax.tag().hex(), syntax.variable().hex(),
                        syntax.punctuation().hex()));
    }
}
