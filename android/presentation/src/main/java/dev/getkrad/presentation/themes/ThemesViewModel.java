package dev.getkrad.presentation.themes;

import dagger.hilt.android.lifecycle.HiltViewModel;
import dev.getkrad.domain.connection.Computer;
import dev.getkrad.domain.runtime.RuntimeRepository;
import dev.getkrad.domain.themes.Appearance;
import dev.getkrad.domain.themes.InvalidTheme;
import dev.getkrad.domain.themes.Palette;
import dev.getkrad.domain.themes.Theme;
import dev.getkrad.domain.themes.ThemeCatalog;
import dev.getkrad.domain.themes.ThemeKey;
import dev.getkrad.domain.themes.ThemeRepository;
import dev.getkrad.presentation.support.ScreenModel;
import dev.getkrad.presentation.support.Threads;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Function;
import java.util.stream.Collectors;
import javax.inject.Inject;

@HiltViewModel
public final class ThemesViewModel extends ScreenModel<ThemesState> {
    private static final String UNREADABLE = "This file could not be read.";
    private static final String UPDATED = "Themes updated from your computer.";
    private static final String UNAVAILABLE =
            "This computer does not offer its themes. Update Krad there, or connect and try again.";
    private static final String FORBIDDEN = "This device is not allowed to read the themes of this computer.";

    private final RuntimeRepository runtime;
    private final ThemeRepository themes;
    private volatile Theme importing;
    private volatile String notice;
    private volatile boolean refreshing;

    @Inject
    public ThemesViewModel(Threads threads, RuntimeRepository runtime, ThemeRepository themes) {
        super(threads);
        this.runtime = runtime;
        this.themes = themes;
        begin(runtime.state(), themes.catalog());
    }

    @Override
    protected ThemesState render() {
        ThemeCatalog catalog = themes.catalog().current();
        Computer computer = runtime.state().current().computer();
        String id = computer == null ? null : computer.id();
        ThemeKey chosen = catalog.choice(id).orElse(null);
        List<ThemesState.Group> groups = new ArrayList<>();
        if (id != null) {
            add(groups, "From " + computer.name(), catalog, catalog.personal(id), chosen,
                    theme -> ThemeKey.of(id, theme.id()));
        }
        add(groups, "Imported", catalog, catalog.imported(), chosen, theme -> ThemeKey.imported(theme.id()));
        add(groups, "Dark", catalog, built(catalog, Appearance.DARK), chosen, theme -> ThemeKey.builtIn(theme.id()));
        add(groups, "Light", catalog, built(catalog, Appearance.LIGHT), chosen, theme -> ThemeKey.builtIn(theme.id()));
        return new ThemesState(
                computer == null ? "" : computer.name(), chosen == null, groups, preview(catalog), notice, refreshing);
    }

    private static List<Theme> built(ThemeCatalog catalog, Appearance appearance) {
        return catalog.builtIn().stream().filter(theme -> theme.appearance() == appearance)
                .collect(Collectors.toList());
    }

    private static void add(
            List<ThemesState.Group> groups, String title, ThemeCatalog catalog, List<Theme> themes, ThemeKey chosen,
            Function<Theme, ThemeKey> key) {
        if (!themes.isEmpty()) {
            groups.add(new ThemesState.Group(title, themes.stream().map(theme -> {
                ThemeKey known = key.apply(theme);
                Palette palette = catalog.palette(new ThemeCatalog.Resolved(known, theme));
                return new ThemeRow(known, theme.name(), credit(theme), palette, known.equals(chosen));
            }).collect(Collectors.toList())));
        }
    }

    private static String credit(Theme theme) {
        return theme.credit() == null ? "" : theme.credit().author() + " · " + theme.credit().license();
    }

    private ThemesState.Preview preview(ThemeCatalog catalog) {
        Theme theme = importing;
        return theme == null ? null : new ThemesState.Preview(
                theme.name(), credit(theme), Palette.of(theme),
                catalog.imported().stream().anyMatch(known -> known.id().equals(theme.id())));
    }

    public void choose(ThemeKey key) {
        themes.choose(computer(), key);
    }

    public void followComputer() {
        themes.choose(computer(), null);
    }

    private String computer() {
        Computer computer = runtime.state().current().computer();
        return computer == null ? null : computer.id();
    }

    public void preview(String json) {
        threads.work().execute(() -> {
            try {
                importing = themes.read(json);
                notice = null;
            } catch (InvalidTheme invalid) {
                importing = null;
                notice = invalid.getMessage();
            }
            refresh();
        });
    }

    public void unreadable() {
        importing = null;
        notice = UNREADABLE;
        refresh();
    }

    public void keepPreview() {
        Theme theme = importing;
        importing = null;
        if (theme != null) {
            themes.keep(theme);
            themes.choose(computer(), ThemeKey.imported(theme.id()));
        }
        refresh();
    }

    public void dropPreview() {
        importing = null;
        refresh();
    }

    public void reload() {
        Computer computer = runtime.state().current().computer();
        if (computer == null || refreshing) {
            return;
        }
        refreshing = true;
        refresh();
        themes.refresh(computer).thenAccept(sync -> {
            refreshing = false;
            notice = switch (sync) {
                case UPDATED -> UPDATED;
                case UNAVAILABLE -> UNAVAILABLE;
                case FORBIDDEN -> FORBIDDEN;
            };
            refresh();
        });
    }
}
