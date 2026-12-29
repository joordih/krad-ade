package dev.getkrad.presentation.lock;

import androidx.lifecycle.LiveData;
import androidx.lifecycle.MutableLiveData;
import androidx.lifecycle.ViewModel;
import dagger.hilt.android.lifecycle.HiltViewModel;
import dev.getkrad.domain.preferences.PreferencesRepository;
import dev.getkrad.domain.preferences.Toggle;
import dev.getkrad.presentation.inbox.Authentication;
import javax.inject.Inject;

@HiltViewModel
public final class LockViewModel extends ViewModel {
    public static final long GRACE_MILLIS = 30_000;

    private final PreferencesRepository preferences;
    private final Authentication authentication;
    private final MutableLiveData<Boolean> locked;
    private long leftAt = Long.MAX_VALUE;

    @Inject
    public LockViewModel(PreferencesRepository preferences, Authentication authentication) {
        this.preferences = preferences;
        this.authentication = authentication;
        locked = new MutableLiveData<>(locks());
    }

    private boolean locks() {
        return preferences.current().has(Toggle.APP_LOCK) && authentication.isAvailable();
    }

    public LiveData<Boolean> locked() {
        return locked;
    }

    public boolean isLocked() {
        return Boolean.TRUE.equals(locked.getValue());
    }

    public void left(long millis) {
        leftAt = millis;
    }

    public void returned(long millis) {
        if (!isLocked() && leftAt != Long.MAX_VALUE && millis - leftAt >= GRACE_MILLIS && locks()) {
            locked.setValue(true);
        }
        if (isLocked() && !authentication.isAvailable()) {
            locked.setValue(false);
        }
        leftAt = Long.MAX_VALUE;
    }

    public void unlock() {
        locked.setValue(false);
    }
}
