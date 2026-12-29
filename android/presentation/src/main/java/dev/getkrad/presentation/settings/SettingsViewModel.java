package dev.getkrad.presentation.settings;

import dagger.hilt.android.lifecycle.HiltViewModel;
import dev.getkrad.domain.agents.PermissionMode;
import dev.getkrad.domain.arcade.ArcadeGame;
import dev.getkrad.domain.connection.Computer;
import dev.getkrad.domain.connection.ComputerRepository;
import dev.getkrad.domain.connection.PairComputer;
import dev.getkrad.domain.connection.Permission;
import dev.getkrad.domain.preferences.Preferences;
import dev.getkrad.domain.preferences.PreferencesRepository;
import dev.getkrad.domain.preferences.TextSize;
import dev.getkrad.domain.preferences.Toggle;
import dev.getkrad.domain.runtime.RuntimeRepository;
import dev.getkrad.domain.runtime.RuntimeState;
import dev.getkrad.domain.themes.Theme;
import dev.getkrad.domain.themes.ThemeCatalog;
import dev.getkrad.domain.themes.ThemeKey;
import dev.getkrad.domain.themes.ThemeRepository;
import dev.getkrad.presentation.inbox.Authentication;
import dev.getkrad.presentation.navigation.Navigator;
import dev.getkrad.presentation.navigation.Tool;
import dev.getkrad.presentation.shell.LinkView;
import dev.getkrad.presentation.support.ScreenModel;
import dev.getkrad.presentation.support.Threads;
import java.util.Arrays;
import java.util.Set;
import java.util.stream.Collectors;
import javax.inject.Inject;

@HiltViewModel
public final class SettingsViewModel extends ScreenModel<SettingsState> {
    private static final String LOCAL_ONLY =
            " was removed from this device only. Its pairing still exists: remove it in Krad Connect on your computer.";

    private final RuntimeRepository runtime;
    private final ComputerRepository computers;
    private final PairComputer pairing;
    private final ThemeRepository themes;
    private final Navigator navigator;
    private final PreferencesRepository preferences;
    private final Authentication authentication;
    private final AppVersion version;
    private volatile Computer forgetting;
    private volatile String notice;

    @Inject
    public SettingsViewModel(
            Threads threads,
            RuntimeRepository runtime,
            ComputerRepository computers,
            PairComputer pairing,
            ThemeRepository themes,
            Navigator navigator,
            PreferencesRepository preferences,
            Authentication authentication,
            AppVersion version) {
        super(threads);
        this.runtime = runtime;
        this.computers = computers;
        this.pairing = pairing;
        this.themes = themes;
        this.navigator = navigator;
        this.preferences = preferences;
        this.authentication = authentication;
        this.version = version;
        begin(runtime.state(), computers.book(), themes.catalog(), preferences.preferences());
    }

    @Override
    protected SettingsState render() {
        RuntimeState state = runtime.state().current();
        String active = state.computer() == null ? null : state.computer().id();
        ThemeCatalog catalog = themes.catalog().current();
        Set<Permission> permissions = Arrays.stream(Permission.values())
                .filter(state.status()::allows).collect(Collectors.toSet());
        return new SettingsState(
                computers.book().current().computers(), active, LinkView.of(state), permissions, forgetting, notice,
                mode(catalog, active), catalog.choice(active).flatMap(catalog::find).map(Theme::name).orElse(""),
                preferences.current(), authentication.isAvailable(), version.name());
    }

    private static ThemeMode mode(ThemeCatalog catalog, String active) {
        ThemeKey chosen = catalog.choice(active).orElse(null);
        if (chosen == null) {
            return ThemeMode.SYSTEM;
        }
        if (chosen.equals(ThemeKey.builtIn(ThemeCatalog.LIGHT))) {
            return ThemeMode.LIGHT;
        }
        return chosen.equals(ThemeKey.builtIn(ThemeCatalog.DARK)) ? ThemeMode.DARK : ThemeMode.CHOSEN;
    }

    public void paint(ThemeMode mode) {
        Computer computer = runtime.state().current().computer();
        ThemeKey key = switch (mode) {
            case LIGHT -> ThemeKey.builtIn(ThemeCatalog.LIGHT);
            case DARK -> ThemeKey.builtIn(ThemeCatalog.DARK);
            case SYSTEM, CHOSEN -> null;
        };
        themes.choose(computer == null ? null : computer.id(), key);
    }

    public void set(Toggle toggle, boolean on) {
        preferences.change(known -> known.with(toggle, on));
    }

    public void sizeText(TextSize size) {
        preferences.change(known -> known.withText(size));
    }

    public void startIn(PermissionMode mode) {
        preferences.change(known -> known.withMode(mode));
    }

    public void play(ArcadeGame game) {
        preferences.change(known -> known.withGame(game));
    }

    public void clearScores() {
        preferences.change(Preferences::withoutScores);
    }

    public void use(Computer computer) {
        notice = null;
        RuntimeState state = runtime.state().current();
        if (computer.equals(state.computer())) {
            runtime.reconnect();
        } else {
            pairing.use(computer);
        }
        refresh();
    }

    public void askToForget(Computer computer) {
        forgetting = computer;
        refresh();
    }

    public void forget() {
        Computer computer = forgetting;
        forgetting = null;
        if (computer == null) {
            return;
        }
        pairing.forget(computer);
        themes.forget(computer);
        preferences.change(known -> known.withoutComputer(computer.id()));
        notice = computer.name() + LOCAL_ONLY;
        refresh();
    }

    public void pairAnother() {
        navigator.use(Tool.PAIRING);
    }

    public void openThemes() {
        navigator.use(Tool.THEMES);
    }
}
