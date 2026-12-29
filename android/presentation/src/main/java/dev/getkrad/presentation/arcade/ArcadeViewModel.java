package dev.getkrad.presentation.arcade;

import androidx.lifecycle.LiveData;
import androidx.lifecycle.MutableLiveData;
import androidx.lifecycle.ViewModel;
import dagger.hilt.android.lifecycle.HiltViewModel;
import dev.getkrad.domain.arcade.ArcadeGame;
import dev.getkrad.domain.arcade.Cabinet;
import dev.getkrad.domain.arcade.Play;
import dev.getkrad.domain.preferences.PreferencesRepository;
import dev.getkrad.domain.support.Subscription;
import dev.getkrad.presentation.support.Threads;
import javax.inject.Inject;

@HiltViewModel
public final class ArcadeViewModel extends ViewModel {
    private final PreferencesRepository preferences;
    private final Cabinet cabinet;
    private final MutableLiveData<ArcadeState> shown = new MutableLiveData<>();
    private final Subscription following;

    @Inject
    public ArcadeViewModel(Threads threads, PreferencesRepository preferences) {
        this.preferences = preferences;
        cabinet = new Cabinet(preferences.current().game(), System.nanoTime());
        publish();
        following = preferences.preferences().observe(changed -> threads.main().execute(this::follow));
    }

    private void follow() {
        ArcadeGame wanted = preferences.current().game();
        if (wanted != cabinet.game()) {
            cabinet.show(wanted);
        }
        publish();
    }

    private void publish() {
        ArcadeState next = new ArcadeState(
                cabinet.game(), cabinet.play(), cabinet.points(), preferences.current().bestOf(cabinet.game()));
        if (!next.equals(shown.getValue())) {
            shown.setValue(next);
        }
    }

    public LiveData<ArcadeState> state() {
        return shown;
    }

    public Cabinet cabinet() {
        return cabinet;
    }

    public void frame(float seconds) {
        Play before = cabinet.play();
        cabinet.step(seconds);
        if (before == Play.PLAYING && cabinet.play() == Play.CRASHED) {
            int points = cabinet.points();
            preferences.change(known -> known.scoring(cabinet.game(), points));
        }
        publish();
    }

    public void start() {
        cabinet.start();
        publish();
    }

    public void leave() {
        if (cabinet.play() != Play.DEMO) {
            cabinet.leave();
            publish();
        }
    }

    public void next() {
        ArcadeGame next = cabinet.game().next();
        preferences.change(known -> known.withGame(next));
    }

    @Override
    protected void onCleared() {
        following.close();
    }
}
