package dev.getkrad.presentation.chat;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertTrue;

import androidx.arch.core.executor.testing.InstantTaskExecutorRule;
import dev.getkrad.domain.agents.Harness;
import dev.getkrad.domain.agents.PermissionMode;
import dev.getkrad.domain.connection.Outcome;
import dev.getkrad.domain.runtime.Action;
import dev.getkrad.domain.runtime.Contents;
import dev.getkrad.domain.runtime.RuntimeState;
import dev.getkrad.domain.sessions.Environment;
import dev.getkrad.domain.sessions.Project;
import dev.getkrad.domain.sessions.StartChat;
import dev.getkrad.presentation.FakePreferences;
import dev.getkrad.presentation.FakeRuntime;
import dev.getkrad.presentation.navigation.Navigator;
import dev.getkrad.presentation.sessions.ProjectGroup;
import dev.getkrad.presentation.support.Threads;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;
import org.junit.Before;
import org.junit.Rule;
import org.junit.Test;

public final class NewChatViewModelTest {
    @Rule public final InstantTaskExecutorRule instant = new InstantTaskExecutorRule();

    private final FakeRuntime runtime = new FakeRuntime();
    private final FakePreferences preferences = new FakePreferences();
    private final Navigator navigator = new Navigator();

    @Before
    public void addAnAgentAndAProject() {
        runtime.change(known -> {
            Environment home = known.contents().environments().get(0);
            Environment both = new Environment(
                    home.name(), home.title(), home.host(), true, home.nodes(),
                    List.of(new Project(1, "krad", "/krad"), new Project(2, "website", "/website")),
                    home.sessions(), home.nextNode());
            return known.withContents(known.contents().withEnvironments(List.of(both))
                    .withDetected(Contents.THIS_COMPUTER, List.of(Harness.CLAUDE_CODE)));
        });
    }

    private NewChatViewModel open() {
        return open(Runnable::run);
    }

    private NewChatViewModel open(Executor main) {
        return new NewChatViewModel(
                new Threads(main, Runnable::run), runtime, navigator, new StartChat(runtime), preferences);
    }

    private void useAnother() {
        runtime.connect(2, "https://two.example");
        addAnAgentAndAProject();
    }

    private Action.OpenChat opened() {
        return runtime.performed.stream().filter(action -> action instanceof Action.OpenChat)
                .map(action -> (Action.OpenChat) action).findFirst().orElseThrow();
    }

    @Test
    public void remembersTheProjectOnHome() {
        NewChatViewModel first = open();
        assertEquals("krad", first.state().getValue().project().name());
        first.chooseProject(first.state().getValue().projects().get(1));
        assertEquals("website", open().state().getValue().project().name());
    }

    @Test
    public void startsInTheModeOfTheSettings() {
        preferences.change(known -> known.withMode(PermissionMode.PLAN));
        NewChatViewModel model = open();
        model.type("Fix it");
        model.start();
        assertEquals(PermissionMode.PLAN, opened().choice().mode());
        assertEquals("", model.prompt().getValue());
    }

    @Test
    public void aSuggestionNeverReplacesWhatWasTyped() {
        NewChatViewModel model = open();
        model.suggest(Suggestion.TESTS);
        model.suggest(Suggestion.REVIEW);
        assertEquals(Suggestion.REVIEW.prompt, model.prompt().getValue());
        model.type("My own words");
        model.suggest(Suggestion.TESTS);
        assertEquals("My own words", model.prompt().getValue());
        assertTrue(runtime.performed.isEmpty());
    }

    @Test
    public void anotherComputerGetsNeitherTheDraftNorTheChoices() {
        NewChatViewModel model = open();
        model.type("For one");
        model.chooseModel("opus");
        useAnother();
        assertEquals("", model.prompt().getValue());
        model.start();
        assertTrue(runtime.performed.isEmpty());
        model.type("For two");
        model.start();
        assertNull(opened().choice().model());
        runtime.connect(3, "https://one.example");
        addAnAgentAndAProject();
        assertEquals("For one", model.prompt().getValue());
    }

    @Test
    public void eachProjectKeepsItsOwnDraft() {
        NewChatViewModel model = open();
        List<ProjectGroup> projects = model.state().getValue().projects();
        model.type("For krad");
        model.chooseProject(projects.get(1));
        assertEquals("", model.prompt().getValue());
        model.chooseProject(projects.get(0));
        assertEquals("For krad", model.prompt().getValue());
    }

    @Test
    public void nothingIsSentToAComputerThatIsNotOnScreen() {
        List<Runnable> waiting = new ArrayList<>();
        NewChatViewModel model = open(waiting::add);
        List.copyOf(waiting).forEach(Runnable::run);
        model.type("For one");
        useAnother();
        model.start();
        assertTrue(runtime.performed.isEmpty());
    }

    @Test
    public void aLateResultLeavesTheOtherComputerAlone() {
        runtime.answer = new CompletableFuture<>();
        NewChatViewModel model = open();
        model.type("For one");
        model.start();
        useAnother();
        model.type("For two");
        assertTrue(model.state().getValue().canStart());
        runtime.answer.complete(new Outcome.Refused("failed", "No"));
        assertEquals("For two", model.prompt().getValue());
        assertNull(model.state().getValue().notice());
        assertTrue(navigator.place().current().route().isEmpty());
    }

    @Test
    public void eachComputerRemembersItsOwnProject() {
        NewChatViewModel model = open();
        model.chooseProject(model.state().getValue().projects().get(1));
        useAnother();
        assertEquals("krad", model.state().getValue().project().name());
    }

    @Test
    public void saysToLookFirstWhenOnlyPartOfTheChatWasMade() {
        runtime.next.addAll(List.of(Outcome.ACCEPTED, Outcome.OFFLINE));
        NewChatViewModel model = open();
        model.type("Fix it");
        model.start();
        assertEquals(2, runtime.performed.size());
        assertTrue(model.state().getValue().notice().contains("Look at Sessions"));
        assertEquals("Fix it", model.prompt().getValue());
    }

    @Test
    public void whatWasTypedBeforeTheProjectsArrivedIsKept() {
        RuntimeState full = runtime.state().current();
        runtime.change(known -> known.withContents(Contents.EMPTY));
        NewChatViewModel model = open();
        model.type("Early");
        runtime.change(known -> full);
        assertEquals("Early", model.prompt().getValue());
        assertEquals("krad", model.state().getValue().project().name());
    }
}
