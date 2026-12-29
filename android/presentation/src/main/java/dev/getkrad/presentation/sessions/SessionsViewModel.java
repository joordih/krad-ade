package dev.getkrad.presentation.sessions;

import dagger.hilt.android.lifecycle.HiltViewModel;
import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.connection.Permission;
import dev.getkrad.domain.runtime.Action;
import dev.getkrad.domain.runtime.RuntimeRepository;
import dev.getkrad.domain.runtime.RuntimeState;
import dev.getkrad.presentation.navigation.Navigator;
import dev.getkrad.presentation.navigation.Route;
import dev.getkrad.presentation.shell.LinkView;
import dev.getkrad.presentation.support.ScreenModel;
import dev.getkrad.presentation.support.Threads;
import javax.inject.Inject;

@HiltViewModel
public final class SessionsViewModel extends ScreenModel<SessionsState> {
    private final RuntimeRepository runtime;
    private final Navigator navigator;

    @Inject
    public SessionsViewModel(Threads threads, RuntimeRepository runtime, Navigator navigator) {
        super(threads);
        this.runtime = runtime;
        this.navigator = navigator;
        begin(runtime.state(), navigator.place());
    }

    @Override
    protected SessionsState render() {
        RuntimeState state = runtime.state().current();
        AgentRef selected = navigator.place().current().route()
                .filter(route -> route instanceof Route.Chat)
                .map(route -> ((Route.Chat) route).chat()).orElse(null);
        return new SessionsState(
                LinkView.of(state), SessionRows.groups(state.contents()), selected, state.allows(Permission.DRIVE));
    }

    public void open(AgentRef chat) {
        navigator.show(new Route.Chat(runtime.state().current().generation(), chat));
    }

    public void rename(ChatRow row, String name) {
        String next = name.strip();
        if (!next.isEmpty() && !next.equals(row.title())) {
            perform(new Action.RenameSession(row.chat().environment(), row.session(), next));
        }
    }

    public void toggleMute(ChatRow row) {
        perform(new Action.ToggleSessionMute(row.chat().environment(), row.session()));
    }

    private void perform(Action action) {
        runtime.perform(runtime.state().current().generation(), action);
    }

    public void start(String environment, Long project) {
        navigator.show(new Route.NewChat(runtime.state().current().generation(), environment, project));
    }
}
