package dev.getkrad.data.runtime;

import dev.getkrad.data.convert.ActionConverter;
import dev.getkrad.data.convert.ChatConverter;
import dev.getkrad.data.convert.SnapshotConverter;
import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.chat.ChatLog;
import dev.getkrad.domain.connection.Computer;
import dev.getkrad.domain.connection.LinkStatus;
import dev.getkrad.domain.connection.Outcome;
import dev.getkrad.domain.connection.Permission;
import dev.getkrad.domain.runtime.Action;
import dev.getkrad.domain.runtime.Contents;
import dev.getkrad.domain.runtime.RuntimeRepository;
import dev.getkrad.domain.runtime.RuntimeState;
import dev.getkrad.domain.support.Observable;
import dev.getkrad.domain.support.ObservableValue;
import dev.getkrad.protocol.chat.ChatPageDto;
import dev.getkrad.protocol.json.JsonCodec;
import dev.getkrad.protocol.wire.ServerMessage;
import dev.getkrad.protocol.wire.Welcome;
import java.io.IOException;
import java.time.Duration;
import java.util.Set;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.ScheduledFuture;
import java.util.concurrent.TimeUnit;
import java.util.function.DoubleSupplier;
import java.util.function.Predicate;

public final class RuntimeCoordinator implements RuntimeRepository {
    private static final int EARLIER_PAGE = 40;
    private static final int MOST_UNREADABLE = 3;
    private static final int MOST_UNSYNCED = 4;
    private static final int UNAUTHORIZED = 401;
    private static final int FORBIDDEN = 403;
    private static final double LEAST_JITTER = 0.5;
    private static final String UNSUPPORTED = "unsupported";
    private static final String NOT_PAIRED = "This device is no longer paired with your computer. Pair it again.";
    private static final String UPDATE = "Update this app or Krad on your computer to connect.";
    private static final String UNSYNCED = "Your computer answered but did not send its sessions. Try again.";
    private static final String UNREADABLE = "Your computer sent something this app cannot read. " + UPDATE;

    private final ScheduledExecutorService loop;
    private final RuntimeTransport transport;
    private final JsonCodec codec;
    private final ActionConverter actions;
    private final Set<EventStrategy> strategies;
    private final Pace pace;
    private final DoubleSupplier random;
    private final String build;
    private final ObservableValue<RuntimeState> published = new ObservableValue<>(RuntimeState.EMPTY);

    private RuntimeState state = RuntimeState.EMPTY;
    private Connection connection;
    private ScheduledFuture<?> retry;
    private ScheduledFuture<?> pausing;
    private ScheduledFuture<?> publishing;
    private Duration delay;
    private String lastRun;
    private Long lastSeq;
    private int unreadable;
    private int unsynced;
    private long links;
    private boolean paused;

    public RuntimeCoordinator(
            ScheduledExecutorService loop,
            RuntimeTransport transport,
            JsonCodec codec,
            ActionConverter actions,
            Set<EventStrategy> strategies,
            Pace pace,
            DoubleSupplier random,
            String build) {
        this.loop = loop;
        this.transport = transport;
        this.codec = codec;
        this.actions = actions;
        this.strategies = Set.copyOf(strategies);
        this.pace = pace;
        this.random = random;
        this.build = build;
        delay = pace.firstRetry();
    }

    @Override
    public Observable<RuntimeState> state() {
        return published;
    }

    @Override
    public void use(Computer computer) {
        loop.execute(() -> {
            start(computer);
            open();
        });
    }

    @Override
    public void leave() {
        loop.execute(() -> start(null));
    }

    private void start(Computer computer) {
        long generation = state.generation() + 1;
        drop();
        forgetPlace();
        unreadable = 0;
        startAgain();
        state = new RuntimeState(generation, links, computer, LinkStatus.IDLE, false, Contents.EMPTY);
        publish();
    }

    @Override
    public void resume() {
        loop.execute(() -> {
            paused = false;
            cancel(pausing);
            pausing = null;
            boolean worthTrying = !state.status().isFinal() || state.status() instanceof LinkStatus.Unresponsive;
            if (connection == null && state.computer() != null && worthTrying) {
                startAgain();
                open();
            }
        });
    }

    @Override
    public void pause() {
        loop.execute(() -> {
            cancel(pausing);
            pausing = loop.schedule(this::rest, pace.linger().toMillis(), TimeUnit.MILLISECONDS);
        });
    }

    private void rest() {
        pausing = null;
        paused = true;
        drop();
        if (!state.status().isFinal()) {
            show(LinkStatus.IDLE);
        }
    }

    @Override
    public void reconnect() {
        loop.execute(() -> {
            if (state.computer() != null) {
                drop();
                startAgain();
                open();
            }
        });
    }

    @Override
    public CompletableFuture<Outcome> perform(
            long generation, Action action, Predicate<RuntimeState> stillValid) {
        CompletableFuture<Outcome> answer = new CompletableFuture<>();
        loop.execute(() -> {
            Outcome refusal = refusal(generation, action.permission());
            if (refusal == null && !stillValid.test(state)) {
                refusal = Outcome.STALE;
            }
            if (refusal != null) {
                answer.complete(refusal);
                return;
            }
            connection.ask(actions.command(action), new Connection.Pending(answer, null));
        });
        return answer;
    }

    @Override
    public CompletableFuture<Outcome> loadEarlier(long generation, AgentRef chat) {
        CompletableFuture<Outcome> answer = new CompletableFuture<>();
        loop.execute(() -> {
            ChatLog log = state.contents().chats().get(chat);
            boolean paged = log != null && log.from() > 0;
            Outcome refusal = refusal(generation, Permission.DRIVE);
            if (refusal != null || log == null) {
                answer.complete(refusal == null ? Outcome.STALE : refusal);
                return;
            }
            connection.ask(
                    paged ? actions.page(chat, log.from(), EARLIER_PAGE)
                            : actions.command(new Action.ShowEarlier(chat)),
                    new Connection.Pending(answer, paged ? this::prepend : null));
        });
        return answer;
    }

    private Outcome refusal(long generation, Permission permission) {
        if (generation != state.generation()) {
            return Outcome.STALE;
        }
        if (connection == null || !connection.isWelcomed() || !state.synced()) {
            return Outcome.OFFLINE;
        }
        return state.status().allows(permission) ? null : Outcome.FORBIDDEN;
    }

    private void prepend(ChatPageDto page) {
        ChatLog log = state.contents().chats().get(ChatConverter.ref(page.chat()));
        if (log != null) {
            ChatLog longer = log.prepending(page.from(), ChatConverter.messages(page.messages()));
            state = state.withContents(state.contents().withChat(longer));
            publish();
        }
    }

    private void startAgain() {
        delay = pace.firstRetry();
        unsynced = 0;
    }

    private void open() {
        cancel(retry);
        retry = null;
        if (paused) {
            return;
        }
        links++;
        state = state.connecting(links);
        publish();
        Connection opened = new Connection(loop, codec, pace.reply(), this::take);
        connection = opened;
        opened.start(transport, state.computer(), build);
    }

    private void take(Connection source, Connection.Heard heard) {
        if (source != connection) {
            return;
        }
        if (heard instanceof Connection.Heard.Closed closed) {
            lost(closed.httpStatus());
            return;
        }
        if (heard instanceof Connection.Heard.Unreadable) {
            unreadable++;
            forgetPlace();
            if (unreadable >= MOST_UNREADABLE) {
                stop(new LinkStatus.Incompatible(UNREADABLE));
            } else {
                lost(RuntimeTransport.NO_STATUS);
            }
            return;
        }
        if (heard instanceof Connection.Heard.Unconfirmed) {
            forgetPlace();
            lost(RuntimeTransport.NO_STATUS);
            return;
        }
        if (heard instanceof Connection.Heard.Unsynced) {
            unsynced++;
            forgetPlace();
            if (unsynced >= MOST_UNSYNCED) {
                stop(new LinkStatus.Unresponsive(UNSYNCED));
            } else {
                lost(RuntimeTransport.NO_STATUS);
            }
            return;
        }
        if (heard instanceof Connection.Heard.CaughtUp) {
            sync(state.contents());
            return;
        }
        take(((Connection.Heard.Message) heard).message());
    }

    private void take(ServerMessage message) {
        if (message instanceof ServerMessage.Welcomed welcomed) {
            welcome(welcomed.welcome());
        } else if (message instanceof ServerMessage.Refused refused) {
            stop(refused.code().equals(UNSUPPORTED)
                    ? new LinkStatus.Incompatible(UPDATE) : new LinkStatus.Refused(refused.message()));
        } else if (message instanceof ServerMessage.Snapshot snapshot) {
            lastSeq = snapshot.seq();
            unreadable = 0;
            sync(SnapshotConverter.contents(snapshot.snapshot()));
        } else if (message instanceof ServerMessage.Event event) {
            follow(event);
        }
    }

    private void sync(Contents contents) {
        startAgain();
        state = state.synced(contents);
        publish();
    }

    private void welcome(Welcome welcome) {
        if (!welcome.isCompatible()) {
            stop(new LinkStatus.Incompatible(UPDATE));
            return;
        }
        Long since = welcome.run().equals(lastRun) ? lastSeq : null;
        lastRun = welcome.run();
        lastSeq = since;
        show(new LinkStatus.Open(Permissions.of(welcome)));
        try {
            connection.subscribe(since, pace.reply().multipliedBy(unsynced + 1));
        } catch (IOException unsent) {
            lost(RuntimeTransport.NO_STATUS);
        }
    }

    private void follow(ServerMessage.Event event) {
        if (lastSeq == null || event.seq() <= lastSeq) {
            return;
        }
        if (event.seq() != lastSeq + 1) {
            forgetPlace();
            lost(RuntimeTransport.NO_STATUS);
            return;
        }
        lastSeq = event.seq();
        Contents contents = state.contents();
        for (EventStrategy strategy : strategies) {
            contents = strategy.apply(contents, event.event());
        }
        if (contents != state.contents()) {
            state = state.withContents(contents);
            publishSoon();
        }
    }

    private void lost(int httpStatus) {
        drop();
        if (httpStatus == UNAUTHORIZED || httpStatus == FORBIDDEN) {
            stop(new LinkStatus.Refused(NOT_PAIRED));
            return;
        }
        double jitter = LEAST_JITTER + random.getAsDouble() * (1 - LEAST_JITTER);
        long wait = Math.round(delay.toMillis() * jitter);
        delay = shorter(delay.multipliedBy(2), pace.longestRetry());
        show(new LinkStatus.Waiting(TimeUnit.MILLISECONDS.toSeconds(wait) + 1));
        retry = loop.schedule(this::open, wait, TimeUnit.MILLISECONDS);
    }

    private static Duration shorter(Duration left, Duration right) {
        return left.compareTo(right) < 0 ? left : right;
    }

    private void stop(LinkStatus last) {
        drop();
        show(last);
    }

    private void drop() {
        cancel(retry);
        retry = null;
        Connection dropped = connection;
        connection = null;
        if (dropped != null) {
            dropped.close();
        }
    }

    private void forgetPlace() {
        lastRun = null;
        lastSeq = null;
    }

    private void show(LinkStatus status) {
        state = state.withStatus(status);
        publish();
    }

    private void publishSoon() {
        if (publishing == null) {
            publishing = loop.schedule(this::publish, pace.publish().toMillis(), TimeUnit.MILLISECONDS);
        }
    }

    private void publish() {
        cancel(publishing);
        publishing = null;
        published.set(state);
    }

    private static void cancel(ScheduledFuture<?> scheduled) {
        if (scheduled != null) {
            scheduled.cancel(false);
        }
    }
}
