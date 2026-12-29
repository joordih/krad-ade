package dev.getkrad.presentation.usage;

import dagger.hilt.android.lifecycle.HiltViewModel;
import dev.getkrad.domain.connection.Permission;
import dev.getkrad.domain.runtime.Action;
import dev.getkrad.domain.runtime.RuntimeRepository;
import dev.getkrad.domain.runtime.RuntimeState;
import dev.getkrad.presentation.shell.LinkView;
import dev.getkrad.presentation.support.ScreenModel;
import dev.getkrad.presentation.support.Threads;
import java.util.stream.Collectors;
import javax.inject.Inject;

@HiltViewModel
public final class UsageViewModel extends ScreenModel<UsageState> {
    private final RuntimeRepository runtime;

    @Inject
    public UsageViewModel(Threads threads, RuntimeRepository runtime) {
        super(threads);
        this.runtime = runtime;
        begin(runtime.state());
    }

    @Override
    protected UsageState render() {
        RuntimeState state = runtime.state().current();
        return new UsageState(
                LinkView.of(state),
                state.contents().usage().stream().map(shown -> UsageRow.of(state.contents().settings(), shown))
                        .collect(Collectors.toList()),
                state.allows(Permission.DRIVE));
    }

    public void reload() {
        runtime.perform(runtime.state().current().generation(), new Action.RefreshUsage());
    }
}
