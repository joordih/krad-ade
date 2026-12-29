package dev.getkrad.presentation.inbox;

import dagger.hilt.android.lifecycle.HiltViewModel;
import dev.getkrad.domain.connection.Permission;
import dev.getkrad.domain.runtime.Action;
import dev.getkrad.domain.runtime.RuntimeRepository;
import dev.getkrad.domain.runtime.RuntimeState;
import dev.getkrad.presentation.navigation.Navigator;
import dev.getkrad.presentation.shell.LinkView;
import dev.getkrad.presentation.support.ScreenModel;
import dev.getkrad.presentation.support.Threads;
import java.util.List;
import javax.inject.Inject;

@HiltViewModel
public final class InboxViewModel extends ScreenModel<InboxState> {
    private final RuntimeRepository runtime;
    private final Navigator navigator;
    private final Requests requests;

    @Inject
    public InboxViewModel(Threads threads, RuntimeRepository runtime, Navigator navigator, Requests requests) {
        super(threads);
        this.runtime = runtime;
        this.navigator = navigator;
        this.requests = requests;
        begin(runtime.state(), navigator.place());
    }

    @Override
    protected InboxState render() {
        RuntimeState state = runtime.state().current();
        List<RequestRow> history = requests.history(state);
        return new InboxState(
                LinkView.of(state), requests.waiting(state), history,
                navigator.place().current().route().orElse(null),
                !history.isEmpty() && state.allows(Permission.DRIVE));
    }

    public void open(RequestRow request) {
        navigator.show(request.route(generation()));
    }

    public void dismiss(RequestRow request) {
        runtime.perform(generation(), new Action.Dismiss(request.chat()));
    }

    public void clearHistory() {
        runtime.perform(generation(), new Action.ClearHistory());
    }

    public long generation() {
        return runtime.state().current().generation();
    }
}
