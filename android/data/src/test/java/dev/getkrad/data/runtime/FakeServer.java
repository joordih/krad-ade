package dev.getkrad.data.runtime;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.node.ObjectNode;
import dev.getkrad.domain.connection.Computer;
import dev.getkrad.protocol.json.JsonCodec;
import dev.getkrad.protocol.wire.Frames;
import java.io.IOException;
import java.io.InputStream;
import java.util.List;
import java.util.concurrent.CopyOnWriteArrayList;

final class FakeServer implements RuntimeTransport {
    final class Session implements Line {
        final Computer computer;
        final Listener listener;
        final List<JsonNode> sent = new CopyOnWriteArrayList<>();
        volatile boolean closed;

        Session(Computer computer, Listener listener) {
            this.computer = computer;
            this.listener = listener;
        }

        @Override
        public boolean send(byte[] frame) {
            if (closed) {
                return false;
            }
            try {
                sent.add(codec.tree(frame, 1, frame.length - 1));
            } catch (IOException broken) {
                throw new IllegalStateException(broken);
            }
            return true;
        }

        @Override
        public void close() {
            closed = true;
        }

        void say(String json) {
            try {
                listener.received(frames.encode(codec.tree(json.getBytes())));
            } catch (IOException broken) {
                throw new IllegalStateException(broken);
            }
        }

        void welcome(String run, String... permissions) {
            listener.opened();
            String granted = "[\"" + String.join("\",\"", permissions) + "\"]";
            say("{\"type\":\"welcome\",\"protocol\":1,\"revision\":14,\"min_revision\":1,\"build\":\"b\",\"run\":\""
                    + run + "\",\"first_request\":1000,\"permissions\":" + granted + "}");
        }

        void welcomeWithoutPermissions(String run) {
            listener.opened();
            say("{\"type\":\"welcome\",\"protocol\":1,\"revision\":14,\"min_revision\":1,\"build\":\"b\",\"run\":\""
                    + run + "\",\"first_request\":1000}");
        }

        void snapshot(long seq) {
            try (InputStream input = getClass().getResourceAsStream("/snapshot.json")) {
                ObjectNode snapshot = (ObjectNode) codec.tree(input.readAllBytes());
                say(snapshot.put("seq", seq).toString());
            } catch (IOException broken) {
                throw new IllegalStateException(broken);
            }
        }

        void event(long seq, String kind) {
            say("{\"type\":\"feed\",\"feed\":\"event\",\"seq\":" + seq + ",\"kind\":" + kind + "}");
        }

        void append(long seq, String text) {
            event(seq, "{\"type\":\"chat_message_appended\",\"chat\":{\"environment\":\"demo\",\"terminal\":1},"
                    + "\"index\":25,\"text\":\"" + text + "\"}");
        }

        List<JsonNode> commands() {
            return sent.stream().filter(message -> message.path("type").asText().equals("command")).toList();
        }

        JsonNode subscription() {
            return sent.stream().filter(message -> message.path("type").asText().equals("subscribe"))
                    .findFirst().orElse(null);
        }
    }

    final List<Session> sessions = new CopyOnWriteArrayList<>();

    private final JsonCodec codec = new JsonCodec();
    private final Frames frames = new Frames(codec);

    @Override
    public Line open(Computer computer, Listener listener) {
        Session session = new Session(computer, listener);
        sessions.add(session);
        return session;
    }
}
