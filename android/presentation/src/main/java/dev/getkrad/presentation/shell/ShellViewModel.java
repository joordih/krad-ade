package dev.getkrad.presentation.shell;

import androidx.lifecycle.LiveData;
import androidx.lifecycle.MutableLiveData;
import dagger.hilt.android.lifecycle.HiltViewModel;
import dev.getkrad.domain.connection.Computer;
import dev.getkrad.domain.connection.ComputerRepository;
import dev.getkrad.domain.connection.PairComputer;
import dev.getkrad.domain.preferences.Preferences;
import dev.getkrad.domain.preferences.PreferencesRepository;
import dev.getkrad.domain.preferences.Toggle;
import dev.getkrad.domain.runtime.RuntimeRepository;
import dev.getkrad.domain.runtime.RuntimeState;
import dev.getkrad.domain.support.Subscription;
import dev.getkrad.domain.themes.Palette;
import dev.getkrad.domain.themes.ThemeCatalog;
import dev.getkrad.domain.themes.ThemeRepository;
import dev.getkrad.presentation.inbox.RequestRow;
import dev.getkrad.presentation.inbox.Requests;
import dev.getkrad.presentation.navigation.Navigator;
import dev.getkrad.presentation.navigation.Route;
import dev.getkrad.presentation.navigation.Section;
import dev.getkrad.presentation.navigation.Tool;
import dev.getkrad.presentation.sessions.ChatRow;
import dev.getkrad.presentation.sessions.SessionRows;
import dev.getkrad.presentation.sessions.Status;
import dev.getkrad.presentation.support.ScreenModel;
import dev.getkrad.presentation.support.Threads;
import java.util.List;
import java.util.stream.Collectors;
import javax.inject.Inject;

@HiltViewModel
public final class ShellViewModel extends ScreenModel<ShellState> {
    private final RuntimeRepository runtime;
    private final ComputerRepository computers;
    private final ThemeRepository themes;
    private final Navigator navigator;
    private final Requests requests;
    private final PreferencesRepository preferences;
    private final MutableLiveData<Preferences> chosen = new MutableLiveData<>();
    private final MutableLiveData<Palette> palette = new MutableLiveData<>();
    private final Subscription painting;
    private final Subscription following;
    private final Subscription choosing;
    private volatile String dismissedProblem;
    private volatile boolean systemDark;
    private long routedGeneration;
    private boolean wasSynced;

    @Inject
    public ShellViewModel(
            Threads threads,
            RuntimeRepository runtime,
            ComputerRepository computers,
            ThemeRepository themes,
            PairComputer pairing,
            Navigator navigator,
            Requests requests,
            PreferencesRepository preferences) {
        super(threads);
        this.runtime = runtime;
        this.computers = computers;
        this.themes = themes;
        this.navigator = navigator;
        this.requests = requests;
        this.preferences = preferences;
        chosen.setValue(preferences.current());
        if (runtime.state().current().computer() == null) {
            computers.book().current().current().ifPresent(pairing::use);
        }
        begin(runtime.state(), computers.book(), navigator.place());
        paint();
        painting = themes.catalog().observe(changed -> threads.main().execute(this::paint));
        following = runtime.state().observe(changed -> threads.main().execute(() -> follow(changed)));
        choosing = preferences.preferences().observe(changed -> threads.main().execute(this::choose));
    }

    @Override
    protected ShellState render() {
        RuntimeState state = runtime.state().current();
        String problem = state.contents().problem();
        List<RequestRow> waiting = requests.waiting(state);
        List<ChatRow> working = SessionRows.all(state.contents()).stream()
                .filter(row -> row.status() == Status.WORKING).collect(Collectors.toList());
        return new ShellState(
                !computers.book().current().computers().isEmpty(),
                state.computer() == null ? "" : state.computer().name(),
                LinkView.of(state),
                waiting.size(),
                live(state.generation(), waiting, working),
                !working.isEmpty(),
                navigator.place().current(),
                problem == null || problem.equals(dismissedProblem) ? null : problem);
    }

    private static LiveChat live(long generation, List<RequestRow> waiting, List<ChatRow> working) {
        return waiting.stream().filter(RequestRow::asks).findFirst()
                .map(row -> new LiveChat(
                        row.route(generation), row.harness(), row.title(),
                        row.preview().isEmpty() ? row.place() : row.preview(), true))
                .or(() -> working.stream().findFirst().map(row -> new LiveChat(
                        new Route.Chat(generation, row.chat()), row.harness(), row.title(), row.detail(), false)))
                .orElse(null);
    }

    private void choose() {
        chosen.setValue(preferences.current());
        paint();
    }

    private void follow(RuntimeState state) {
        if (state.generation() < routedGeneration) {
            return;
        }
        if (state.generation() != routedGeneration) {
            routedGeneration = state.generation();
            wasSynced = false;
            navigator.forgetRoutes();
            paint();
        }
        if (state.synced() && !wasSynced) {
            themes.refresh(state.computer());
        }
        wasSynced = state.synced();
    }

    private void paint() {
        ThemeCatalog catalog = themes.catalog().current();
        Computer computer = runtime.state().current().computer();
        Palette next = catalog.palette(catalog.resolve(
                computer == null ? null : computer.id(), systemDark,
                preferences.current().has(Toggle.COMPUTER_THEME)));
        if (!next.equals(palette.getValue())) {
            palette.setValue(next);
        }
    }

    public LiveData<Palette> palette() {
        return palette;
    }

    public LiveData<Preferences> preferences() {
        return chosen;
    }

    public void systemIsDark(boolean dark) {
        systemDark = dark;
        paint();
    }

    public void open(LiveChat live) {
        navigator.show(live.route());
    }

    public void go(Section section) {
        navigator.go(section);
    }

    public void use(Tool tool) {
        navigator.use(tool);
    }

    public void back() {
        navigator.back();
    }

    public void retry() {
        runtime.reconnect();
    }

    public void dismissProblem() {
        dismissedProblem = runtime.state().current().contents().problem();
        refresh();
    }

    @Override
    protected void onCleared() {
        painting.close();
        following.close();
        choosing.close();
        super.onCleared();
    }
}
