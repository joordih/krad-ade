package dev.getkrad.data.runtime;

import com.fasterxml.jackson.databind.JsonNode;
import dev.getkrad.domain.connection.Computer;
import dev.getkrad.domain.connection.Outcome;
import dev.getkrad.protocol.chat.ChatPageDto;
import dev.getkrad.protocol.event.EventDto;
import dev.getkrad.protocol.json.JsonCodec;
import dev.getkrad.protocol.wire.ClientMessages;
import dev.getkrad.protocol.wire.Commands;
import dev.getkrad.protocol.wire.Frames;
import dev.getkrad.protocol.wire.ServerMessage;
import java.io.IOException;
import java.time.Duration;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.Semaphore;
import java.util.concurrent.TimeUnit;
import java.util.function.BiConsumer;
import java.util.function.Consumer;

final class Connection implements RuntimeTransport.Listener {
    record Pending(CompletableFuture<Outcome> answer, Consumer<ChatPageDto> page) {}

    sealed interface Heard {
        record Message(ServerMessage message) implements Heard {}

        record CaughtUp() implements Heard {}

        record Unreadable() implements Heard {}

        record Unconfirmed() implements Heard {}

        record Unsynced() implements Heard {}

        record Closed(int httpStatus) implements Heard {}
    }

    private static final int MOST_QUEUED = 256;

    private final ScheduledExecutorService loop;
    private final Frames frames;
    private final ClientMessages messages;
    private final Commands commands;
    private final Duration patience;
    private final BiConsumer<Connection, Heard> hear;
    private final Semaphore room = new Semaphore(MOST_QUEUED);
    private final Map<Long, Pending> pending = new HashMap<>();
    private RuntimeTransport.Line line;
    private String build;
    private boolean welcomed;
    private boolean synced;
    private volatile boolean closed;
    private long nextRequest = 1;
    private Long catchingUp;

    Connection(
            ScheduledExecutorService loop, JsonCodec codec, Duration patience, BiConsumer<Connection, Heard> hear) {
        this.loop = loop;
        this.patience = patience;
        this.hear = hear;
        frames = new Frames(codec);
        messages = new ClientMessages(codec);
        commands = new Commands(codec);
    }

    void start(RuntimeTransport transport, Computer computer, String clientBuild) {
        build = clientBuild;
        line = transport.open(computer, this);
        loop.schedule(() -> {
            if (!welcomed) {
                tell(new Heard.Closed(RuntimeTransport.NO_STATUS));
            }
        }, patience.toMillis(), TimeUnit.MILLISECONDS);
    }

    boolean isWelcomed() {
        return welcomed;
    }

    void subscribe(Long since, Duration longest) throws IOException {
        loop.schedule(() -> {
            if (!synced) {
                tell(new Heard.Unsynced());
            }
        }, longest.toMillis(), TimeUnit.MILLISECONDS);
        write(messages.subscribe(since));
        if (since != null) {
            catchingUp = nextRequest++;
            write(messages.command(catchingUp, commands.ping()));
        }
    }

    void ask(JsonNode command, Pending wanted) {
        long id = nextRequest++;
        try {
            write(messages.command(id, command));
        } catch (IOException unsent) {
            wanted.answer().complete(Outcome.OFFLINE);
            return;
        }
        pending.put(id, wanted);
        loop.schedule(() -> {
            if (pending.containsKey(id)) {
                tell(new Heard.Unconfirmed());
            }
        }, patience.toMillis(), TimeUnit.MILLISECONDS);
    }

    private void write(JsonNode message) throws IOException {
        if (line == null || !line.send(frames.encode(message))) {
            throw new IOException("the line is not open");
        }
    }

    void close() {
        closed = true;
        room.release(MOST_QUEUED);
        if (line != null) {
            line.close();
        }
        for (Long id : List.copyOf(pending.keySet())) {
            settle(id, Outcome.UNCERTAIN);
        }
    }

    private void settle(long id, Outcome outcome) {
        Pending known = pending.remove(id);
        if (known != null) {
            known.answer().complete(outcome);
        }
    }

    @Override
    public void opened() {
        run(() -> {
            try {
                write(messages.hello(build));
            } catch (IOException unsent) {
                tell(new Heard.Closed(RuntimeTransport.NO_STATUS));
            }
        });
    }

    @Override
    public void received(byte[] frame) {
        if (closed) {
            return;
        }
        room.acquireUninterruptibly();
        run(() -> {
            room.release();
            take(frame);
        });
    }

    @Override
    public void closed(int httpStatus) {
        run(() -> tell(new Heard.Closed(httpStatus)));
    }

    private void run(Runnable step) {
        loop.execute(() -> {
            if (!closed) {
                step.run();
            }
        });
    }

    private void tell(Heard heard) {
        if (!closed) {
            hear.accept(this, heard);
        }
    }

    private void take(byte[] frame) {
        Optional<ServerMessage> read;
        try {
            read = frames.decode(frame);
        } catch (IOException unreadable) {
            tell(new Heard.Unreadable());
            return;
        }
        read.ifPresent(this::take);
    }

    private void take(ServerMessage message) {
        if (message instanceof ServerMessage.Reply reply) {
            settle(reply.id(), reply.refusal() == null
                    ? Outcome.ACCEPTED
                    : new Outcome.Refused(reply.refusal().code(), reply.refusal().message()));
            return;
        }
        if (message instanceof ServerMessage.Page page) {
            Pending known = pending.get(page.id());
            if (known != null && known.page() != null) {
                known.page().accept(page.page());
            }
            settle(page.id(), Outcome.ACCEPTED);
            return;
        }
        if (message instanceof ServerMessage.Welcomed known) {
            welcomed = true;
            nextRequest = known.welcome().firstRequest() == null ? nextRequest : known.welcome().firstRequest();
        }
        synced |= message instanceof ServerMessage.Snapshot;
        tell(new Heard.Message(message));
        if (catchingUp != null && message instanceof ServerMessage.Event event
                && event.event() instanceof EventDto.Pong pong && pong.request() == catchingUp) {
            catchingUp = null;
            synced = true;
            tell(new Heard.CaughtUp());
        }
    }
}
