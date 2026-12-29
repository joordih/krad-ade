package dev.getkrad.presentation.settings;

import static org.junit.Assert.assertEquals;

import androidx.arch.core.executor.testing.InstantTaskExecutorRule;
import dev.getkrad.domain.connection.Computer;
import dev.getkrad.domain.connection.ComputerBook;
import dev.getkrad.domain.connection.ComputerRepository;
import dev.getkrad.domain.connection.PairComputer;
import dev.getkrad.domain.support.Observable;
import dev.getkrad.domain.support.ObservableValue;
import dev.getkrad.domain.themes.Theme;
import dev.getkrad.domain.themes.ThemeCatalog;
import dev.getkrad.domain.themes.ThemeKey;
import dev.getkrad.domain.themes.ThemeRepository;
import dev.getkrad.presentation.FakePreferences;
import dev.getkrad.presentation.FakeRuntime;
import dev.getkrad.presentation.navigation.Navigator;
import dev.getkrad.presentation.support.Threads;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import org.junit.Before;
import org.junit.Rule;
import org.junit.Test;

public final class SettingsViewModelTest {
    @Rule public final InstantTaskExecutorRule instant = new InstantTaskExecutorRule();

    private final FakeRuntime runtime = new FakeRuntime();
    private final ObservableValue<ThemeCatalog> catalog = new ObservableValue<>(
            new ThemeCatalog(List.of(), Map.of(), List.of(), Map.of(), Map.of()));
    private SettingsViewModel model;

    @Before
    public void open() {
        ComputerRepository computers = new ComputerRepository() {
            private final ObservableValue<ComputerBook> book = new ObservableValue<>(ComputerBook.EMPTY);

            @Override
            public Observable<ComputerBook> book() {
                return book;
            }

            @Override
            public void save(ComputerBook next) {
                book.set(next);
            }
        };
        model = new SettingsViewModel(
                new Threads(Runnable::run, Runnable::run), runtime, computers,
                new PairComputer(null, computers, runtime), new ChosenThemes(), new Navigator(),
                new FakePreferences(), () -> true, new AppVersion("1"));
    }

    private final class ChosenThemes implements ThemeRepository {
        @Override
        public Observable<ThemeCatalog> catalog() {
            return catalog;
        }

        @Override
        public Theme read(String json) {
            throw new UnsupportedOperationException();
        }

        @Override
        public void keep(Theme theme) {
            throw new UnsupportedOperationException();
        }

        @Override
        public void choose(String computer, ThemeKey key) {
            catalog.set(catalog.current().choosing(computer, key));
        }

        @Override
        public CompletableFuture<Sync> refresh(Computer computer) {
            throw new UnsupportedOperationException();
        }

        @Override
        public void forget(Computer computer) {
            throw new UnsupportedOperationException();
        }
    }

    private ThemeMode mode() {
        return model.state().getValue().themeMode();
    }

    @Test
    public void theAppearanceFollowsTheChosenTheme() {
        assertEquals(ThemeMode.SYSTEM, mode());
        model.paint(ThemeMode.DARK);
        assertEquals(ThemeMode.DARK, mode());
        model.paint(ThemeMode.LIGHT);
        assertEquals(ThemeMode.LIGHT, mode());
        String computer = runtime.state().current().computer().id();
        catalog.set(catalog.current().choosing(computer, ThemeKey.builtIn("nord")));
        assertEquals(ThemeMode.CHOSEN, mode());
        model.paint(ThemeMode.SYSTEM);
        assertEquals(ThemeMode.SYSTEM, mode());
    }
}
