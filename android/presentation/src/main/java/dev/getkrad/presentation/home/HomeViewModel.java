package dev.getkrad.presentation.home;

import dagger.hilt.android.lifecycle.HiltViewModel;
import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.runtime.Contents;
import dev.getkrad.domain.runtime.RuntimeRepository;
import dev.getkrad.domain.runtime.RuntimeState;
import dev.getkrad.presentation.inbox.RequestRow;
import dev.getkrad.presentation.inbox.Requests;
import dev.getkrad.presentation.navigation.Navigator;
import dev.getkrad.presentation.navigation.Route;
import dev.getkrad.presentation.navigation.Section;
import dev.getkrad.presentation.navigation.Tool;
import dev.getkrad.presentation.sessions.ChatRow;
import dev.getkrad.presentation.sessions.SessionRows;
import dev.getkrad.presentation.sessions.Status;
import dev.getkrad.presentation.shell.LinkView;
import dev.getkrad.presentation.support.ScreenModel;
import dev.getkrad.presentation.support.Threads;
import dev.getkrad.presentation.usage.UsageRow;
import java.util.Comparator;
import java.util.List;
import java.util.stream.Collectors;
import javax.inject.Inject;

@HiltViewModel
public final class HomeViewModel extends ScreenModel<HomeState> {
    private static final int RECENT = 5;
    private static final Comparator<ChatRow> BUSY_FIRST = Comparator.comparing(row -> rank(row.status()));

    private final RuntimeRepository runtime;
    private final Navigator navigator;
    private final Requests requests;

    @Inject
    public HomeViewModel(Threads threads, RuntimeRepository runtime, Navigator navigator, Requests requests) {
        super(threads);
        this.runtime = runtime;
        this.navigator = navigator;
        this.requests = requests;
        begin(runtime.state());
    }

    private static int rank(Status status) {
        return switch (status) {
            case NEEDS_YOU, FAILED -> 0;
            case WORKING -> 1;
            case FINISHED, IDLE -> 2;
        };
    }

    @Override
    protected HomeState render() {
        RuntimeState state = runtime.state().current();
        List<ChatRow> mains = SessionRows.mains(state.contents());
        return new HomeState(
                LinkView.of(state), requests.waiting(state),
                SessionRows.all(state.contents()).stream().filter(row -> row.status() == Status.WORKING)
                        .collect(Collectors.toList()),
                capacity(state.contents()),
                mains.stream().sorted(BUSY_FIRST).limit(RECENT).collect(Collectors.toList()), mains.size());
    }

    private static HomeState.Capacity capacity(Contents contents) {
        return contents.usage().stream().map(shown -> UsageRow.of(contents.settings(), shown))
                .flatMap(row -> row.windows().stream()
                        .map(window -> new HomeState.Capacity(row.agent() + " · " + window.name(), window.left())))
                .min(Comparator.comparingInt(HomeState.Capacity::left)).orElse(null);
    }

    public void open(AgentRef chat) {
        navigator.show(new Route.Chat(runtime.state().current().generation(), chat));
    }

    public void open(RequestRow request) {
        navigator.show(request.route(runtime.state().current().generation()));
    }

    public void openInbox() {
        navigator.go(Section.INBOX);
    }

    public void openUsage() {
        navigator.use(Tool.USAGE);
    }

    public void openSessions() {
        navigator.go(Section.SESSIONS);
    }
}
