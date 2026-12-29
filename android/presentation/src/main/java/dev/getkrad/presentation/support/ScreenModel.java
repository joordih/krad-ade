package dev.getkrad.presentation.support;

import androidx.lifecycle.LiveData;
import androidx.lifecycle.MutableLiveData;
import androidx.lifecycle.ViewModel;
import dev.getkrad.domain.support.Observable;
import dev.getkrad.domain.support.Subscription;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.atomic.AtomicBoolean;

public abstract class ScreenModel<S> extends ViewModel {
    protected final Threads threads;

    private final MutableLiveData<S> shown = new MutableLiveData<>();
    private final AtomicBoolean asked = new AtomicBoolean();
    private final List<Subscription> followed = new ArrayList<>();
    private S last;

    protected ScreenModel(Threads threads) {
        this.threads = threads;
    }

    protected abstract S render();

    protected final void begin(Observable<?>... sources) {
        last = render();
        shown.setValue(last);
        for (Observable<?> source : sources) {
            followed.add(source.observe(changed -> refresh()));
        }
    }

    public final LiveData<S> state() {
        return shown;
    }

    protected final void refresh() {
        if (asked.compareAndSet(false, true)) {
            threads.work().execute(this::renderAgain);
        }
    }

    private void renderAgain() {
        asked.set(false);
        S next = render();
        if (!next.equals(last)) {
            last = next;
            shown.postValue(next);
        }
    }

    @Override
    protected void onCleared() {
        followed.forEach(Subscription::close);
        followed.clear();
    }
}
