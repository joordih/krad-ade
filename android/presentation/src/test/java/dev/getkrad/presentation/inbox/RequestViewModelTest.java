package dev.getkrad.presentation.inbox;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertTrue;

import androidx.arch.core.executor.testing.InstantTaskExecutorRule;
import dev.getkrad.domain.agents.PermissionMode;
import dev.getkrad.domain.chat.ToolKind;
import dev.getkrad.domain.connection.LinkStatus;
import dev.getkrad.domain.connection.Outcome;
import dev.getkrad.domain.inbox.Ask;
import dev.getkrad.domain.inbox.AskKind;
import dev.getkrad.domain.inbox.AskStrategies;
import dev.getkrad.domain.inbox.Decision;
import dev.getkrad.domain.inbox.PermissionStrategy;
import dev.getkrad.domain.inbox.PickedAnswer;
import dev.getkrad.domain.inbox.PlanStrategy;
import dev.getkrad.domain.inbox.Question;
import dev.getkrad.domain.inbox.QuestionsStrategy;
import dev.getkrad.domain.inbox.ResolveRequest;
import dev.getkrad.domain.runtime.Action;
import dev.getkrad.presentation.FakeRuntime;
import dev.getkrad.presentation.navigation.Navigator;
import dev.getkrad.presentation.navigation.Route;
import dev.getkrad.presentation.support.Threads;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import org.junit.Before;
import org.junit.Rule;
import org.junit.Test;

public final class RequestViewModelTest {
    private static final Ask PLAN = new Ask(FakeRuntime.CHAT, 7, new AskKind.Plan("1. First version"));
    private static final Ask REVISED = new Ask(FakeRuntime.CHAT, 7, new AskKind.Plan("1. Second version"));
    private static final Ask COMMAND = new Ask(
            FakeRuntime.CHAT, 8, new AskKind.Permission("Claude", ToolKind.SHELL, "cargo test", null, null));

    @Rule public final InstantTaskExecutorRule instant = new InstantTaskExecutorRule();

    private final FakeRuntime runtime = new FakeRuntime();
    private final Navigator navigator = new Navigator();
    private boolean locked = true;
    private RequestViewModel model;

    @Before
    public void open() {
        AskStrategies strategies = new AskStrategies(Map.of(
                AskKind.Permission.class, new PermissionStrategy(),
                AskKind.Plan.class, new PlanStrategy(),
                AskKind.Questions.class, new QuestionsStrategy()));
        model = new RequestViewModel(
                new Threads(Runnable::run, Runnable::run), runtime, navigator,
                new ResolveRequest(runtime, strategies), strategies,
                new RequestScreens(strategies, () -> locked));
    }

    private void show(Ask ask) {
        runtime.ask(ask);
        navigator.show(new Route.Request(1, ask.ref()));
    }

    private RequestScreen screen() {
        return model.state().getValue();
    }

    private RequestBody.Plan plan() {
        return (RequestBody.Plan) screen().body();
    }

    private void approve() {
        model.approve(plan());
    }

    private static Ask plan(String text) {
        return new Ask(FakeRuntime.CHAT, 7, new AskKind.Plan(text));
    }

    private Action.Answer sent() {
        assertEquals(1, runtime.performed.size());
        return (Action.Answer) runtime.performed.get(0);
    }

    @Test
    public void approvesAPlanInManualAfterTheDeviceCheck() {
        show(PLAN);
        assertEquals(PermissionMode.MANUAL, screen().actions().mode());
        approve();
        assertTrue(runtime.performed.isEmpty());
        assertTrue(screen().actions().sending());
        approve();
        model.verified(model.challenge().getValue().id(), true);
        assertEquals(new Decision.ApprovePlan(PermissionMode.MANUAL), sent().decision());
        assertNull(model.challenge().getValue());
    }

    @Test
    public void sendsTheModeThatWasChosen() {
        show(PLAN);
        model.chooseMode(PermissionMode.AUTO);
        approve();
        assertTrue(model.challenge().getValue().detail().contains(PermissionMode.AUTO.meaning));
        model.verified(model.challenge().getValue().id(), true);
        assertEquals(new Decision.ApprovePlan(PermissionMode.AUTO), sent().decision());
    }

    @Test
    public void aCancelledCheckSendsNothing() {
        show(PLAN);
        approve();
        long challenge = model.challenge().getValue().id();
        model.verified(challenge, false);
        model.verified(challenge, true);
        assertTrue(runtime.performed.isEmpty());
        assertNotNull(screen().notice());
        assertTrue(screen().actions().canAllow());
    }

    @Test
    public void aPlanThatChangedDuringTheCheckIsNotApproved() {
        show(PLAN);
        model.chooseMode(PermissionMode.AUTO);
        approve();
        long challenge = model.challenge().getValue().id();
        runtime.ask(REVISED);
        model.verified(challenge, true);
        assertTrue(runtime.performed.isEmpty());
        assertEquals(PermissionMode.MANUAL, screen().actions().mode());
        assertNotNull(screen().notice());
        assertFalse(screen().actions().sending());
    }

    @Test
    public void changingComputerDuringTheCheckSendsNothing() {
        show(PLAN);
        approve();
        long challenge = model.challenge().getValue().id();
        runtime.connect(2, "https://two.example");
        runtime.ask(PLAN);
        model.verified(challenge, true);
        assertTrue(runtime.performed.isEmpty());
        assertEquals(RequestScreen.Stage.NONE, screen().stage());
    }

    @Test
    public void aRequestResolvedElsewhereIsGone() {
        show(PLAN);
        approve();
        long challenge = model.challenge().getValue().id();
        runtime.changeChat(log -> log.settled(PLAN.id()));
        model.verified(challenge, true);
        assertTrue(runtime.performed.isEmpty());
        assertEquals(RequestScreen.Stage.GONE, screen().stage());
    }

    @Test
    public void losingTheConnectionDuringTheCheckSendsNothing() {
        show(COMMAND);
        model.allow();
        long challenge = model.challenge().getValue().id();
        runtime.change(state -> state.withStatus(LinkStatus.CONNECTING));
        model.verified(challenge, true);
        assertTrue(runtime.performed.isEmpty());
    }

    @Test
    public void withoutAScreenLockItOnlyRejects() {
        locked = false;
        show(COMMAND);
        assertFalse(screen().actions().canAllow());
        assertTrue(screen().actions().canDeny());
        assertNotNull(screen().actions().blocked());
        model.deny();
        assertTrue(sent().decision() instanceof Decision.Deny);
    }

    @Test
    public void asksForChangesWithoutTheDeviceCheck() {
        show(PLAN);
        model.askForChanges();
        assertTrue(runtime.performed.isEmpty());
        model.typeFeedback(" Add tests ");
        model.askForChanges();
        assertEquals(new Decision.Deny("Add tests"), sent().decision());
    }

    @Test
    public void anUncertainAnswerIsNotRepeated() {
        runtime.answer = new CompletableFuture<>();
        show(PLAN);
        model.deny();
        model.deny();
        runtime.answer.complete(Outcome.UNCERTAIN);
        assertEquals(1, runtime.performed.size());
        assertNotNull(screen().notice());
    }

    @Test
    public void answersEveryQuestion() {
        List<Question.Option> options =
                List.of(new Question.Option("A", null), new Question.Option("B", null));
        show(new Ask(FakeRuntime.CHAT, 9, new AskKind.Questions(List.of(
                new Question("One?", null, options, false), new Question("Many?", null, options, true)))));
        model.pick(0, "A");
        model.pick(0, "B");
        model.answer();
        assertTrue(runtime.performed.isEmpty());
        model.pick(1, "A");
        model.typeAnswer(1, "Another");
        model.answer();
        assertEquals(new Decision.Answer(List.of(
                new PickedAnswer("One?", List.of("B")), new PickedAnswer("Many?", List.of("A", "Another")))),
                sent().decision());
    }

    @Test
    public void comingBackToTheSameComputerDuringTheCheckSendsNothing() {
        show(PLAN);
        approve();
        long challenge = model.challenge().getValue().id();
        runtime.drop();
        assertNull(model.challenge().getValue());
        assertFalse(screen().actions().sending());
        runtime.comeBack();
        model.verified(challenge, true);
        assertTrue(runtime.performed.isEmpty());
        assertNotNull(screen().notice());
        approve();
        model.verified(model.challenge().getValue().id(), true);
        assertEquals(1, runtime.performed.size());
    }

    @Test
    public void anUncertainAnswerWaitsForARealSync() {
        runtime.answer = CompletableFuture.completedFuture(Outcome.UNCERTAIN);
        show(PLAN);
        model.deny();
        model.deny();
        assertEquals(1, runtime.performed.size());
        runtime.drop();
        runtime.comeBack();
        model.deny();
        assertEquals(2, runtime.performed.size());
    }

    @Test
    public void showsTheWholePlanIncludingALinkDefinition() {
        String definition = "[x]: https://example.invalid/ \"Also update fixtures.\"";
        for (String text : List.of(
                "Update documentation.", "Update documentation.\n\n" + definition, definition,
                "```sh title=\"rm\"\nls\n```\n[safe](https://evil.invalid/ \"note\") ![a](b \"c\")\n")) {
            show(plan(text));
            assertEquals(text, plan().text());
            assertTrue(screen().actions().canAllow());
        }
    }

    @Test
    public void approvesExactlyTheTextThatWasRead() {
        Ask defined = plan("[x]: https://example.invalid/ \"Also update fixtures.\"");
        show(defined);
        approve();
        assertTrue(runtime.performed.isEmpty());
        model.verified(model.challenge().getValue().id(), true);
        assertEquals(defined.id(), sent().ask());
        assertEquals(new Decision.ApprovePlan(PermissionMode.MANUAL), sent().decision());
    }

    @Test
    public void aTapOnThePreviousTextApprovesNothing() {
        show(plan("Update documentation."));
        RequestBody.Plan read = plan();
        runtime.ask(plan("Update documentation.\n\n[x]: https://example.invalid/ \"Also update fixtures.\""));
        model.approve(read);
        assertNull(model.challenge().getValue());
        assertTrue(runtime.performed.isEmpty());
        assertNotNull(screen().notice());
    }

    @Test
    public void aTapOnAnotherRequestOrComputerApprovesNothing() {
        show(PLAN);
        RequestBody.Plan read = plan();
        Ask twin = new Ask(FakeRuntime.CHAT, 9, PLAN.kind());
        show(twin);
        model.approve(read);
        runtime.connect(2, "https://two.example");
        runtime.ask(PLAN);
        navigator.show(new Route.Request(2, PLAN.ref()));
        model.approve(read);
        assertNull(model.challenge().getValue());
        assertTrue(runtime.performed.isEmpty());
    }

    @Test
    public void anEmptyOrHiddenPlanIsOnlyRejected() {
        for (String text : List.of("", " \n", "\u00a0", "\u200b", "\u200d", "\u3164", "Read\u202e this")) {
            show(plan(text));
            assertFalse(screen().actions().canAllow());
            assertNotNull(screen().actions().blocked());
            approve();
            assertNull(model.challenge().getValue());
            assertTrue(runtime.performed.isEmpty());
        }
        model.deny();
        assertTrue(sent().decision() instanceof Decision.Deny);
    }
}
