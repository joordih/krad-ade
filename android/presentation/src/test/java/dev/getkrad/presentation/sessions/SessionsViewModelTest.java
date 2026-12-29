package dev.getkrad.presentation.sessions;

import static org.junit.Assert.assertEquals;

import androidx.arch.core.executor.testing.InstantTaskExecutorRule;
import dev.getkrad.domain.runtime.Action;
import dev.getkrad.presentation.FakeRuntime;
import dev.getkrad.presentation.navigation.Navigator;
import dev.getkrad.presentation.support.Threads;
import java.util.List;
import org.junit.Before;
import org.junit.Rule;
import org.junit.Test;

public final class SessionsViewModelTest {
    private static final long SESSION = 1;

    @Rule public final InstantTaskExecutorRule instant = new InstantTaskExecutorRule();

    private final FakeRuntime runtime = new FakeRuntime();
    private SessionsViewModel model;

    @Before
    public void open() {
        model = new SessionsViewModel(new Threads(Runnable::run, Runnable::run), runtime, new Navigator());
    }

    private ChatRow row() {
        return SessionRows.all(runtime.state().current().contents()).get(0);
    }

    @Test
    public void renamesOnlyToANewName() {
        model.rename(row(), "  ");
        model.rename(row(), " " + row().title() + " ");
        model.rename(row(), " Parser ");
        assertEquals(
                List.of(new Action.RenameSession(FakeRuntime.CHAT.environment(), SESSION, "Parser")),
                runtime.performed);
    }

    @Test
    public void mutesTheSessionOfTheChat() {
        model.toggleMute(row());
        assertEquals(
                List.of(new Action.ToggleSessionMute(FakeRuntime.CHAT.environment(), SESSION)), runtime.performed);
    }
}
