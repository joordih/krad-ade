package dev.getkrad.domain.themes;

import dev.getkrad.domain.connection.Computer;
import dev.getkrad.domain.support.Observable;
import java.util.concurrent.CompletableFuture;

public interface ThemeRepository {
    enum Sync { UPDATED, UNAVAILABLE, FORBIDDEN }

    Observable<ThemeCatalog> catalog();

    Theme read(String json) throws InvalidTheme;

    void keep(Theme theme);

    void choose(String computer, ThemeKey key);

    CompletableFuture<Sync> refresh(Computer computer);

    void forget(Computer computer);
}
