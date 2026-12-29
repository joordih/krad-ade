package dev.getkrad.domain.preferences;

import dev.getkrad.domain.support.Observable;
import java.util.function.UnaryOperator;

public interface PreferencesRepository {
    Observable<Preferences> preferences();

    void change(UnaryOperator<Preferences> edit);

    default Preferences current() {
        return preferences().current();
    }
}
