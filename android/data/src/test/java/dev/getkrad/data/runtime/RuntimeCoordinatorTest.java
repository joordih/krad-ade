package dev.getkrad.data.runtime;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertTrue;

import dev.getkrad.data.convert.ActionConverter;
import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.chat.ChatMessage;
import dev.getkrad.domain.connection.Computer;
import dev.getkrad.domain.connection.LinkStatus;
import dev.getkrad.domain.connection.Outcome;
import dev.getkrad.domain.connection.Permission;
import dev.getkrad.domain.inbox.Decision;
import dev.getkrad.domain.runtime.Action;
import dev.getkrad.domain.runtime.RuntimeState;
import dev.getkrad.protocol.json.JsonCodec;
import java.time.Duration;
import java.util.List;
import java.util.Set;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.function.BooleanSupplier;
import org.junit.After;
import org.junit.Before;
import org.junit.Test;

public final class RuntimeCoordinatorTest {
    private static final Computer FIRST = Computer.parse("https://one.example").orElseThrow();
    private static final Computer SECOND = Computer.parse("https://two.example").orElseThrow();
    private static final AgentRef CHAT = new AgentRef("demo", 1);
    private static final Pace FAST = new Pace(
            Duration.ofMillis(10), Duration.ofMillis(40), Duration.ofSeconds(2), Duration.ofMillis(30),
            Duration.ofMillis(1));
    private static final String[] ALL = {"read", "drive", "answer"};
    private static final long PATIENCE = 5_000;
    private static final int BURST = 5_000;
    private static final int TURNS = 40;

    private final FakeServer server = new FakeServer();
    private ScheduledExecutorService loop;
    private RuntimeCoordinator runtime;

    @Before
    public void start() {
        loop = Executors.newSingleThreadScheduledExecutor();
        runtime = coordinator(FAST);
    }

    private RuntimeCoordinator coordinator(Pace pace) {
        JsonCodec codec = new JsonCodec();
        return new RuntimeCoordinator(
                loop, server, codec, new ActionConverter(codec),
                Set.of(new ChatEvents(), new EnvironmentEvents(), new AttentionEvents(), new CatalogEvents()),
                pace, () -> 1.0, "test");
    }

    @After
    public void stop() {
        loop.shutdownNow();
    }

    private static void until(BooleanSupplier done) {
        long end = System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(PATIENCE);
        while (!done.getAsBoolean()) {
            assertTrue("it never happened", System.nanoTime() < end);
            Thread.onSpinWait();
        }
    }

    private RuntimeState state() {
        return runtime.state().current();
    }

    private FakeServer.Session session(int index) {
        until(() -> server.sessions.size() > index);
        return server.sessions.get(index);
    }

    private FakeServer.Session connect(int index, String run) {
        FakeServer.Session session = session(index);
        session.welcome(run, ALL);
        session.snapshot(10);
        until(() -> state().synced());
        return session;
    }

    private String lastText() {
        return state().chat(CHAT).map(log -> {
            ChatMessage last = log.messages().get(log.messages().size() - 1);
            return last.text();
        }).orElse("");
    }

    @Test
    public void appliesEachEventOnce() {
        runtime.use(FIRST);
        FakeServer.Session session = connect(0, "a");
        session.append(11, "one");
        session.append(11, "one");
        session.append(9, "old");
        session.append(12, "two");
        until(() -> lastText().endsWith("two"));
        assertEquals("onetwo", lastText());
    }

    @Test
    public void asksForEverythingAgainAfterAGap() {
        runtime.use(FIRST);
        FakeServer.Session session = connect(0, "a");
        session.append(13, "lost");
        FakeServer.Session next = session(1);
        assertTrue(session.closed);
        next.welcome("a", ALL);
        until(() -> next.subscription() != null);
        assertFalse(next.subscription().has("since"));
        assertFalse(state().synced());
        next.snapshot(13);
        until(() -> state().synced());
        assertEquals("", lastText());
    }

    @Test
    public void resumesWhereItWasInTheSameRun() {
        runtime.use(FIRST);
        FakeServer.Session session = connect(0, "a");
        session.append(11, "one");
        until(() -> lastText().equals("one"));
        session.listener.closed(RuntimeTransport.NO_STATUS);
        FakeServer.Session next = session(1);
        next.welcome("a", ALL);
        until(() -> !next.commands().isEmpty());
        assertEquals(11, next.subscription().path("since").asLong());
        assertFalse(state().synced());
        next.append(12, "two");
        long ping = next.commands().get(0).path("id").asLong();
        next.event(13, "{\"type\":\"pong\",\"request\":" + ping + "}");
        until(() -> state().synced());
        assertEquals("onetwo", lastText());
    }

    @Test
    public void keepsUpWithABurstAndPublishesFewStates() {
        runtime = coordinator(Pace.NORMAL);
        runtime.use(FIRST);
        FakeServer.Session session = connect(0, "a");
        AtomicInteger published = new AtomicInteger();
        runtime.state().observe(state -> published.incrementAndGet());
        for (int index = 1; index <= BURST; index++) {
            session.append(10 + index, "word ");
        }
        session.append(11 + BURST, "end");
        until(() -> lastText().endsWith("end"));
        assertEquals(BURST * "word ".length() + "end".length(), lastText().length());
        assertTrue("it published " + published.get() + " states", published.get() < BURST / 10);
    }

    @Test
    public void holdsOnlyTheLastOfManyComputers() {
        for (int turn = 0; turn < TURNS; turn++) {
            runtime.use(turn % 2 == 0 ? FIRST : SECOND);
            connect(turn, "a");
        }
        until(() -> server.sessions.stream().filter(session -> !session.closed).count() == 1);
        assertEquals(1, state().environment("demo").stream().count());
    }

    @Test
    public void startsOverWhenTheComputerRestarted() {
        runtime.use(FIRST);
        connect(0, "a").listener.closed(RuntimeTransport.NO_STATUS);
        FakeServer.Session next = session(1);
        next.welcome("b", ALL);
        until(() -> next.subscription() != null);
        assertFalse(next.subscription().has("since"));
    }

    @Test
    public void changingComputerDropsEverythingOfTheFirst() {
        runtime.use(FIRST);
        FakeServer.Session old = connect(0, "a");
        long before = state().generation();
        CompletableFuture<Outcome> pending = runtime.perform(before, new Action.Send(CHAT, "Hi"));
        until(() -> !old.commands().isEmpty());
        runtime.use(SECOND);
        assertEquals(Outcome.UNCERTAIN, pending.join());
        until(() -> SECOND.equals(state().computer()));
        assertTrue(state().contents().chats().isEmpty());
        FakeServer.Session next = connect(1, "a");
        old.append(11, "late");
        next.append(11, "new");
        until(() -> lastText().equals("new"));
        assertEquals(Outcome.STALE, runtime.perform(before, new Action.Send(CHAT, "Hi")).join());
        assertTrue(next.commands().isEmpty());
    }

    @Test
    public void neverRepeatsWhatWasNotConfirmed() {
        runtime.use(FIRST);
        FakeServer.Session session = connect(0, "a");
        CompletableFuture<Outcome> sent = runtime.perform(state().generation(), new Action.Send(CHAT, "Hi"));
        until(() -> session.commands().size() == 1);
        session.listener.closed(RuntimeTransport.NO_STATUS);
        assertEquals(Outcome.UNCERTAIN, sent.join());
        FakeServer.Session next = connect(1, "b");
        assertTrue(next.commands().isEmpty());
    }

    @Test
    public void matchesEachReplyWithItsRequest() {
        runtime.use(FIRST);
        FakeServer.Session session = connect(0, "a");
        CompletableFuture<Outcome> first = runtime.perform(state().generation(), new Action.Send(CHAT, "1"));
        CompletableFuture<Outcome> second = runtime.perform(state().generation(), new Action.Interrupt(CHAT));
        until(() -> session.commands().size() == 2);
        assertEquals(1000, session.commands().get(0).path("id").asLong());
        session.say("{\"type\":\"reply\",\"id\":1001,"
                + "\"reply\":{\"outcome\":\"refused\",\"code\":\"failed\",\"message\":\"No\"}}");
        session.say("{\"type\":\"reply\",\"id\":1000,\"reply\":{\"outcome\":\"accepted\"}}");
        assertEquals(Outcome.ACCEPTED, first.join());
        assertEquals(new Outcome.Refused("failed", "No"), second.join());
    }

    @Test
    public void aReplyThatNeverComesIsUncertain() {
        runtime = coordinator(new Pace(
                FAST.firstRetry(), FAST.longestRetry(), Duration.ofMillis(300), FAST.linger(), FAST.publish()));
        runtime.use(FIRST);
        connect(0, "a");
        assertEquals(
                Outcome.UNCERTAIN, runtime.perform(state().generation(), new Action.Send(CHAT, "Hi")).join());
    }

    @Test
    public void onlyDoesWhatTheComputerAllows() {
        runtime.use(FIRST);
        FakeServer.Session session = session(0);
        session.welcome("a", "read");
        session.snapshot(1);
        until(() -> state().synced());
        assertEquals(
                Outcome.FORBIDDEN, runtime.perform(state().generation(), new Action.Send(CHAT, "Hi")).join());
        assertTrue(session.commands().isEmpty());
    }

    @Test
    public void stopsTryingWhenThePairingWasRevoked() throws InterruptedException {
        runtime.use(FIRST);
        session(0).listener.closed(403);
        until(() -> state().status() instanceof LinkStatus.Refused);
        Thread.sleep(FAST.longestRetry().toMillis() * 3);
        assertEquals(1, server.sessions.size());
    }

    @Test
    public void stopsTryingWithAnIncompatibleComputer() {
        runtime.use(FIRST);
        FakeServer.Session session = session(0);
        session.listener.opened();
        session.say("{\"type\":\"refused\",\"code\":\"unsupported\",\"message\":\"no\"}");
        until(() -> state().status() instanceof LinkStatus.Incompatible);
        assertTrue(session.closed);
    }

    @Test
    public void restsInTheBackgroundAndComesBack() {
        runtime.use(FIRST);
        FakeServer.Session session = connect(0, "a");
        runtime.pause();
        until(() -> session.closed);
        until(() -> state().status() instanceof LinkStatus.Idle);
        assertEquals(1, server.sessions.size());
        assertFalse(state().contents().chats().isEmpty());
        runtime.resume();
        session(1).welcome("a", ALL);
        until(() -> session(1).subscription() != null);
        assertEquals(10, session(1).subscription().path("since").asLong());
    }

    @Test
    public void readsEarlierMessagesByPage() {
        runtime.use(FIRST);
        FakeServer.Session session = connect(0, "a");
        session.event(11, "{\"type\":\"chat_messages_cut\","
                + "\"chat\":{\"environment\":\"demo\",\"terminal\":1},\"len\":1}");
        session.event(12, "{\"type\":\"chat_messages_prepended\",\"chat\":{\"environment\":\"demo\",\"terminal\":1},"
                + "\"count\":1}");
        until(() -> state().chat(CHAT).orElseThrow().from() == 1);
        CompletableFuture<Outcome> page = runtime.loadEarlier(state().generation(), CHAT);
        until(() -> !session.commands().isEmpty());
        assertEquals("page", session.commands().get(0).path("command").path("verb").asText());
        session.say("{\"type\":\"answered\",\"id\":1000,\"answer\":{\"kind\":\"chat_page\","
                + "\"chat\":{\"environment\":\"demo\",\"terminal\":1},\"len\":2,\"from\":0,"
                + "\"messages\":[{\"speaker\":\"user\",\"text\":\"first\",\"parts\":[],\"running\":false}]}}");
        assertEquals(Outcome.ACCEPTED, page.join());
        until(() -> state().chat(CHAT).orElseThrow().from() == 0);
        assertEquals("first", state().chat(CHAT).orElseThrow().messages().get(0).text());
    }

    @Test
    public void followsAChatRewrittenFromBeforeWhatItHolds() {
        runtime.use(FIRST);
        FakeServer.Session session = connect(0, "a");
        String chat = "\"chat\":{\"environment\":\"demo\",\"terminal\":1}";
        session.event(11, "{\"type\":\"chat_messages_prepended\"," + chat + ",\"count\":5}");
        session.event(12, "{\"type\":\"chat_messages_cut\"," + chat + ",\"len\":0}");
        session.event(13, "{\"type\":\"chat_message_added\"," + chat + ",\"index\":0,"
                + "\"message\":{\"speaker\":\"user\",\"text\":\"again\",\"parts\":[],\"running\":false}}");
        until(() -> state().chat(CHAT).orElseThrow().messages().size() == 1);
        assertEquals(0, state().chat(CHAT).orElseThrow().from());
        assertEquals("again", lastText());
    }

    @Test
    public void aClosedConnectionNeverHoldsItsReader() throws InterruptedException {
        runtime.use(FIRST);
        FakeServer.Session old = connect(0, "a");
        runtime.use(SECOND);
        until(() -> old.closed);
        Thread reader = new Thread(() -> {
            for (int index = 1; index <= BURST; index++) {
                old.append(10 + index, "late");
            }
        });
        reader.setDaemon(true);
        reader.start();
        reader.join(PATIENCE);
        assertFalse("the reader is stuck", reader.isAlive());
    }

    @Test
    public void keepsNothingAfterLeaving() {
        runtime.use(FIRST);
        connect(0, "a");
        runtime.leave();
        until(() -> state().computer() == null);
        assertNull(state().computer());
        assertTrue(state().contents().environments().isEmpty());
    }

    private static Pace impatient() {
        return new Pace(
                FAST.firstRetry(), FAST.longestRetry(), Duration.ofMillis(300), FAST.linger(), FAST.publish());
    }

    @Test
    public void aWelcomeWithoutPermissionsAllowsNothing() {
        runtime.use(FIRST);
        FakeServer.Session session = session(0);
        session.welcomeWithoutPermissions("a");
        session.snapshot(1);
        until(() -> state().synced());
        for (Permission permission : Permission.values()) {
            assertFalse(permission + " was not granted", state().allows(permission));
        }
        assertEquals(
                Outcome.FORBIDDEN, runtime.perform(state().generation(), new Action.Send(CHAT, "Hi")).join());
        assertTrue(session.commands().isEmpty());
    }

    @Test
    public void nothingIsRepeatedUntilTheComputerWasReadAgain() {
        List<Action> orders = List.of(
                new Action.Send(CHAT, "Hi"),
                new Action.OpenSession("demo", 9, 1L),
                new Action.Answer(CHAT, 7, new Decision.Deny(null)));
        runtime = coordinator(impatient());
        runtime.use(FIRST);
        for (int turn = 0; turn < orders.size(); turn++) {
            Action order = orders.get(turn);
            FakeServer.Session session = connect(turn, "a");
            int before = session.commands().size();
            assertEquals(Outcome.UNCERTAIN, runtime.perform(state().generation(), order).join());
            assertEquals(Outcome.OFFLINE, runtime.perform(state().generation(), order).join());
            assertEquals(before + 1, session.commands().size());
            FakeServer.Session next = session(turn + 1);
            next.welcome("a", ALL);
            until(() -> next.subscription() != null);
            assertFalse(next.subscription().has("since"));
            assertEquals(Outcome.OFFLINE, runtime.perform(state().generation(), order).join());
            next.snapshot(10);
            until(() -> state().synced());
            assertTrue(next.commands().isEmpty());
            next.listener.closed(RuntimeTransport.NO_STATUS);
            until(() -> !state().synced());
            server.sessions.remove(next);
        }
    }

    @Test
    public void asksAgainWhenTheSnapshotNeverComes() {
        runtime = coordinator(impatient());
        runtime.use(FIRST);
        FakeServer.Session silent = session(0);
        silent.welcome("a", ALL);
        FakeServer.Session next = session(1);
        assertTrue(silent.closed);
        next.welcome("a", ALL);
        next.snapshot(10);
        until(() -> state().synced());
    }

    @Test
    public void asksForEverythingWhenThePongNeverComes() {
        runtime = coordinator(impatient());
        runtime.use(FIRST);
        connect(0, "a").listener.closed(RuntimeTransport.NO_STATUS);
        FakeServer.Session silent = session(1);
        silent.welcome("a", ALL);
        until(() -> silent.subscription() != null);
        assertTrue(silent.subscription().has("since"));
        FakeServer.Session next = session(2);
        assertTrue(silent.closed);
        next.welcome("a", ALL);
        until(() -> next.subscription() != null);
        assertFalse(next.subscription().has("since"));
        next.snapshot(20);
        until(() -> state().synced());
    }

    @Test
    public void stopsAskingAComputerThatNeverSendsItsState() throws InterruptedException {
        runtime = coordinator(impatient());
        runtime.use(FIRST);
        int asked = 0;
        while (!state().status().isFinal()) {
            session(asked).welcome("a", ALL);
            FakeServer.Session silent = session(asked);
            until(() -> silent.closed);
            asked++;
            int expected = asked;
            until(() -> state().status().isFinal() || server.sessions.size() > expected);
        }
        Thread.sleep(FAST.longestRetry().toMillis() * 3);
        assertEquals(asked, server.sessions.size());
        runtime.reconnect();
        connect(asked, "a");
    }
}
