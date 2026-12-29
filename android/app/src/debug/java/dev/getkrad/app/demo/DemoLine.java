package dev.getkrad.app.demo;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.node.ObjectNode;
import dev.getkrad.data.runtime.RuntimeTransport;
import dev.getkrad.protocol.json.JsonCodec;
import dev.getkrad.protocol.wire.Frames;
import java.io.IOException;
import java.util.concurrent.RejectedExecutionException;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;

final class DemoLine implements RuntimeTransport.Line {
    private static final long FIRST_REQUEST = 1;

    private final JsonCodec codec;
    private final Frames frames;
    private final byte[] script;
    private final ScheduledExecutorService stage;
    private final RuntimeTransport.Listener listener;
    private final DemoRuntime runtime;
    private long seq;
    private volatile boolean closed;

    DemoLine(
            JsonCodec codec, byte[] script, ScheduledExecutorService stage, RuntimeTransport.Listener listener) {
        this.codec = codec;
        this.script = script;
        this.stage = stage;
        this.listener = listener;
        frames = new Frames(codec);
        runtime = new DemoRuntime(codec, this::publish, this::later);
    }

    @Override
    public boolean send(byte[] frame) {
        if (closed) {
            return false;
        }
        stage.execute(() -> {
            try {
                take(codec.tree(frame, 1, frame.length - 1));
            } catch (IOException impossible) {
                throw new IllegalStateException(impossible);
            }
        });
        return true;
    }

    private void take(JsonNode message) throws IOException {
        switch (message.path("type").asText()) {
            case "hello" -> {
                ObjectNode welcome = codec.object().put("type", "welcome").put("protocol", 1).put("revision", 14)
                        .put("min_revision", 1).put("build", "demo").put("run", "demo-" + System.nanoTime())
                        .put("first_request", FIRST_REQUEST);
                welcome.putArray("permissions").add("read").add("drive").add("answer");
                deliver(welcome);
            }
            case "subscribe" -> {
                ObjectNode snapshot = (ObjectNode) codec.tree(script);
                deliver(snapshot.put("type", "feed").put("feed", "snapshot").put("seq", seq));
            }
            default -> {
                ObjectNode reply = codec.object().put("type", "reply").put("id", message.path("id").asLong());
                reply.putObject("reply").put("outcome", "accepted");
                runtime.take(message.path("command"));
                deliver(reply);
            }
        }
    }

    private void publish(ObjectNode kind) {
        seq++;
        ObjectNode event = codec.object().put("type", "feed").put("feed", "event").put("seq", seq);
        event.set("kind", kind);
        deliver(event);
    }

    private void later(Runnable step, long millis) {
        try {
            stage.schedule(() -> {
                if (!closed) {
                    step.run();
                }
            }, millis, TimeUnit.MILLISECONDS);
        } catch (RejectedExecutionException over) {
            closed = true;
        }
    }

    private void deliver(JsonNode message) {
        if (!closed) {
            try {
                listener.received(frames.encode(message));
            } catch (IOException impossible) {
                throw new IllegalStateException(impossible);
            }
        }
    }

    @Override
    public void close() {
        closed = true;
    }
}
