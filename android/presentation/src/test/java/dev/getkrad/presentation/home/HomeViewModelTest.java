package dev.getkrad.presentation.home;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertTrue;

import androidx.arch.core.executor.testing.InstantTaskExecutorRule;
import dev.getkrad.domain.agents.Harness;
import dev.getkrad.domain.inbox.AskStrategies;
import dev.getkrad.domain.usage.UsageShown;
import dev.getkrad.domain.usage.UsageWindow;
import dev.getkrad.presentation.FakeRuntime;
import dev.getkrad.presentation.inbox.Requests;
import dev.getkrad.presentation.navigation.Navigator;
import dev.getkrad.presentation.navigation.Section;
import dev.getkrad.presentation.navigation.Tool;
import dev.getkrad.presentation.support.Threads;
import java.util.List;
import java.util.Map;
import org.junit.Rule;
import org.junit.Test;

public final class HomeViewModelTest {
    private static final UsageShown USAGE = new UsageShown(null, Harness.CLAUDE_CODE, "Max", List.of(
            new UsageWindow("5 hours", null, 38, null, false), new UsageWindow("Weekly", null, 61, null, false)), null);

    @Rule public final InstantTaskExecutorRule instant = new InstantTaskExecutorRule();

    private final FakeRuntime runtime = new FakeRuntime();
    private final Navigator navigator = new Navigator();

    @Test
    public void showsTheLimitThatRunsOutFirstAndOpensTheUsage() {
        HomeViewModel model = new HomeViewModel(
                new Threads(Runnable::run, Runnable::run), runtime, navigator,
                new Requests(new AskStrategies(Map.of())));
        assertNull(model.state().getValue().capacity());
        runtime.change(known -> known.withContents(known.contents().withUsage(USAGE)));
        assertEquals(39, model.state().getValue().capacity().left());
        model.openUsage();
        assertEquals(Section.HOME, navigator.place().current().section());
        assertEquals(Tool.USAGE, navigator.place().current().tool().orElseThrow());
        navigator.back();
        assertTrue(navigator.place().current().tool().isEmpty());
    }
}
