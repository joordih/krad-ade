package dev.getkrad.domain.themes;

import dev.getkrad.domain.support.Lists;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;

public record ThemeCatalog(
        List<Theme> builtIn,
        Map<String, Palette> paintedPalettes,
        List<Theme> imported,
        Map<String, ComputerThemes> computers,
        Map<String, ThemeKey> chosen) {

    public static final String LIGHT = "krad-light";
    public static final String DARK = "krad-dark";
    public static final String NO_COMPUTER = "";

    public ThemeCatalog {
        builtIn = List.copyOf(builtIn);
        paintedPalettes = Map.copyOf(paintedPalettes);
        imported = List.copyOf(imported);
        computers = Map.copyOf(computers);
        chosen = Map.copyOf(chosen);
    }

    public record Resolved(ThemeKey key, Theme theme) {}

    public Optional<Theme> find(ThemeKey key) {
        List<Theme> from = switch (key.source()) {
            case BUILT_IN -> builtIn;
            case IMPORTED -> imported;
            case COMPUTER -> personal(key.computer());
        };
        return from.stream().filter(theme -> theme.id().equals(key.id())).findFirst();
    }

    public List<Theme> personal(String computer) {
        ComputerThemes known = computer == null ? null : computers.get(computer);
        return known == null ? List.of() : known.themes();
    }

    public Optional<ThemeKey> choice(String computer) {
        return Optional.ofNullable(chosen.get(slot(computer)));
    }

    public Resolved resolve(String computer, boolean systemDark, boolean followsComputer) {
        return choice(computer)
                .filter(key -> key.computer() == null || key.computer().equals(computer))
                .flatMap(this::resolved)
                .or(() -> followsComputer ? followed(computer) : Optional.empty())
                .orElseGet(() -> fallback(systemDark));
    }

    private Optional<Resolved> followed(String computer) {
        String active = computer == null || !computers.containsKey(computer)
                ? null : computers.get(computer).active();
        return active == null
                ? Optional.empty()
                : resolved(ThemeKey.of(computer, active)).or(() -> resolved(ThemeKey.builtIn(active)));
    }

    private Optional<Resolved> resolved(ThemeKey key) {
        return find(key).map(theme -> new Resolved(key, theme));
    }

    private Resolved fallback(boolean dark) {
        String id = dark ? DARK : LIGHT;
        return resolved(ThemeKey.builtIn(id))
                .orElseThrow(() -> new IllegalStateException("the built-in catalog always holds " + id));
    }

    public Palette palette(Resolved resolved) {
        Palette painted = resolved.key().source() == ThemeKey.Source.BUILT_IN
                ? paintedPalettes.get(resolved.key().id()) : null;
        return painted == null ? Palette.of(resolved.theme()) : painted;
    }

    public ThemeCatalog choosing(String computer, ThemeKey key) {
        Map<String, ThemeKey> next = new HashMap<>(chosen);
        if (key == null) {
            next.remove(slot(computer));
        } else {
            next.put(slot(computer), key);
        }
        return new ThemeCatalog(builtIn, paintedPalettes, imported, computers, next);
    }

    public ThemeCatalog importing(Theme theme) {
        List<Theme> next = Lists.with(Lists.without(imported, known -> known.id().equals(theme.id())), theme);
        return new ThemeCatalog(builtIn, paintedPalettes, next, computers, chosen);
    }

    public ThemeCatalog receiving(String computer, ComputerThemes themes) {
        Map<String, ComputerThemes> next = new HashMap<>(computers);
        next.put(computer, themes);
        return new ThemeCatalog(builtIn, paintedPalettes, imported, next, chosen);
    }

    public ThemeCatalog forgetting(String computer) {
        Map<String, ComputerThemes> themes = new HashMap<>(computers);
        Map<String, ThemeKey> choices = new HashMap<>(chosen);
        themes.remove(computer);
        choices.remove(computer);
        return new ThemeCatalog(builtIn, paintedPalettes, imported, themes, choices);
    }

    private static String slot(String computer) {
        return computer == null ? NO_COMPUTER : computer;
    }
}
