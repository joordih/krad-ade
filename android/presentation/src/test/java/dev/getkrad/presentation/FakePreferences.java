package dev.getkrad.presentation;

import dev.getkrad.domain.preferences.Preferences;
import dev.getkrad.domain.preferences.PreferencesRepository;
import dev.getkrad.domain.support.Observable;
import dev.getkrad.domain.support.ObservableValue;
import java.util.function.UnaryOperator;

public final class FakePreferences implements PreferencesRepository {
    private final ObservableValue<Preferences> kept = new ObservableValue<>(Preferences.INITIAL);

    @Override
    public Observable<Preferences> preferences() {
        return kept;
    }

    @Override
    public void change(UnaryOperator<Preferences> edit) {
        kept.set(edit.apply(kept.current()));
    }
}
