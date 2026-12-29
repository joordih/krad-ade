package dev.getkrad.data.storage;

import android.content.SharedPreferences;
import dev.getkrad.domain.agents.PermissionMode;
import dev.getkrad.domain.arcade.ArcadeGame;
import dev.getkrad.domain.preferences.Preferences;
import dev.getkrad.domain.preferences.PreferencesRepository;
import dev.getkrad.domain.preferences.TextSize;
import dev.getkrad.domain.preferences.Toggle;
import dev.getkrad.domain.support.Observable;
import dev.getkrad.domain.support.ObservableValue;
import java.util.EnumMap;
import java.util.EnumSet;
import java.util.HashMap;
import java.util.Map;
import java.util.Set;
import java.util.function.UnaryOperator;

public final class StoredPreferences implements PreferencesRepository {
    private static final String TEXT = "text";
    private static final String MODE = "mode";
    private static final String GAME = "game";
    private static final String PROJECT = "project/";
    private static final String BEST = "best/";

    private final SharedPreferences store;
    private final ObservableValue<Preferences> preferences;

    public StoredPreferences(SharedPreferences store) {
        this.store = store;
        preferences = new ObservableValue<>(read());
    }

    @Override
    public Observable<Preferences> preferences() {
        return preferences;
    }

    @Override
    public synchronized void change(UnaryOperator<Preferences> edit) {
        Preferences next = edit.apply(preferences.current());
        if (next.equals(preferences.current())) {
            return;
        }
        write(next);
        preferences.set(next);
    }

    private void write(Preferences next) {
        SharedPreferences.Editor editor = store.edit().clear();
        for (Toggle toggle : Toggle.values()) {
            editor.putBoolean(toggle.key, next.has(toggle));
        }
        editor.putString(TEXT, next.text().id)
                .putString(MODE, next.mode() == null ? null : next.mode().wire)
                .putString(GAME, next.game().id);
        next.projects().forEach((computer, project) -> editor.putString(PROJECT + computer, project));
        next.best().forEach((game, points) -> editor.putInt(BEST + game.id, points));
        editor.apply();
    }

    private Preferences read() {
        Set<Toggle> on = EnumSet.noneOf(Toggle.class);
        for (Toggle toggle : Toggle.values()) {
            if (store.getBoolean(toggle.key, toggle.initial)) {
                on.add(toggle);
            }
        }
        Map<ArcadeGame, Integer> best = new EnumMap<>(ArcadeGame.class);
        for (ArcadeGame game : ArcadeGame.values()) {
            int points = store.getInt(BEST + game.id, 0);
            if (points > 0) {
                best.put(game, points);
            }
        }
        Map<String, String> projects = new HashMap<>();
        store.getAll().forEach((key, value) -> {
            if (key.startsWith(PROJECT) && value instanceof String project) {
                projects.put(key.substring(PROJECT.length()), project);
            }
        });
        Preferences initial = Preferences.INITIAL;
        return new Preferences(
                on, TextSize.of(store.getString(TEXT, null)).orElse(initial.text()),
                PermissionMode.of(store.getString(MODE, null)).orElse(null),
                ArcadeGame.of(store.getString(GAME, null)).orElse(initial.game()),
                projects, best);
    }
}
