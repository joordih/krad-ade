package dev.getkrad.presentation.chat;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertSame;
import static org.junit.Assert.assertTrue;

import androidx.arch.core.executor.testing.InstantTaskExecutorRule;
import dev.getkrad.domain.chat.AnswerPart;
import dev.getkrad.domain.chat.ChatMessage;
import dev.getkrad.domain.chat.ChatState;
import dev.getkrad.domain.chat.SendMessage;
import dev.getkrad.domain.connection.Outcome;
import dev.getkrad.domain.inbox.AskStrategies;
import dev.getkrad.domain.runtime.Action;
import dev.getkrad.presentation.FakeRuntime;
import dev.getkrad.presentation.inbox.Requests;
import dev.getkrad.presentation.navigation.Navigator;
import dev.getkrad.presentation.navigation.Route;
import dev.getkrad.presentation.navigation.Section;
import dev.getkrad.presentation.support.Threads;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import org.junit.Before;
import org.junit.Rule;
import org.junit.Test;

public final class ChatViewModelTest {
    @Rule public final InstantTaskExecutorRule instant = new InstantTaskExecutorRule();

    private final FakeRuntime runtime = new FakeRuntime();
    private final Navigator navigator = new Navigator();
    private ChatViewModel model;

    @Before
    public void open() {
        model = new ChatViewModel(
                new Threads(Runnable::run, Runnable::run), runtime, navigator, new SendMessage(runtime),
                new ChatScreens(new Requests(new AskStrategies(Map.of()))));
        navigator.show(new Route.Chat(1, FakeRuntime.CHAT));
    }

    private static ChatMessage message(String text) {
        return new ChatMessage(
                false, text, List.of(new AnswerPart.Text(text)), null, false, List.of(), Map.of());
    }

    @Test
    public void clearsTheDraftOnlyOnceItArrived() {
        runtime.answer = new CompletableFuture<>();
        model.type("Hello");
        model.send();
        model.send();
        assertEquals(1, runtime.performed.size());
        assertEquals("Hello", model.draft().getValue());
        assertFalse(model.state().getValue().composer().canSend());
        runtime.answer.complete(Outcome.ACCEPTED);
        assertEquals("", model.draft().getValue());
        assertTrue(model.state().getValue().composer().canSend());
    }

    @Test
    public void keepsTheDraftWhenTheResultIsUncertain() {
        runtime.answer = CompletableFuture.completedFuture(Outcome.UNCERTAIN);
        model.type("Hello");
        model.send();
        assertEquals("Hello", model.draft().getValue());
        assertNotNull(model.state().getValue().notice());
        assertEquals(1, runtime.performed.size());
    }

    @Test
    public void eachComputerKeepsItsOwnDraft() {
        model.type("For one");
        runtime.connect(2, "https://two.example");
        assertFalse(model.state().getValue().isOpen());
        navigator.show(new Route.Chat(2, FakeRuntime.CHAT));
        assertEquals("", model.draft().getValue());
        model.type("For two");
        runtime.connect(3, "https://one.example");
        navigator.show(new Route.Chat(3, FakeRuntime.CHAT));
        assertEquals("For one", model.draft().getValue());
    }

    @Test
    public void movingAroundKeepsTheDraft() {
        model.type("Half a thought");
        navigator.go(Section.INBOX);
        navigator.go(Section.HOME);
        assertEquals("Half a thought", model.draft().getValue());
    }

    @Test
    public void queuesWhileTheAgentWorks() {
        runtime.changeChat(log -> log.withState(working(log.state())));
        model.type("Then this");
        model.send();
        assertTrue(runtime.performed.get(0) instanceof Action.Queue);
    }

    private static ChatState working(ChatState state) {
        return new ChatState(
                state.harness(), true, true, null, null, null, null, null, null, null, List.of(), null, List.of(),
                false, List.of(), null);
    }

    @Test
    public void readsOnlyTheMessageThatChanged() {
        runtime.changeChat(log -> log.withMessage(0, message("First")).withMessage(1, message("Sec")));
        List<MessageView> before = model.state().getValue().messages();
        runtime.changeChat(log -> log.appending(1, "ond"));
        List<MessageView> after = model.state().getValue().messages();
        assertSame(before.get(0), after.get(0));
        assertEquals("Second", after.get(1).text());
        assertEquals(before.get(1).key(), after.get(1).key());
    }
}
