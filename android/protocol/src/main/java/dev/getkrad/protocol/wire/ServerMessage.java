package dev.getkrad.protocol.wire;

import com.fasterxml.jackson.databind.JsonNode;
import dev.getkrad.protocol.chat.ChatPageDto;
import dev.getkrad.protocol.event.EventDto;
import dev.getkrad.protocol.json.JsonCodec;
import dev.getkrad.protocol.state.SnapshotDto;
import java.io.IOException;

public sealed interface ServerMessage {
    String SNAPSHOT = "snapshot";
    String REFUSED = "refused";
    String FAILED = "failed";

    record Welcomed(Welcome welcome) implements ServerMessage {}

    record Refused(String code, String message) implements ServerMessage {}

    record Reply(long id, Refused refusal) implements ServerMessage {}

    record Page(long id, ChatPageDto page) implements ServerMessage {}

    record Snapshot(long seq, SnapshotDto snapshot) implements ServerMessage {}

    record Event(long seq, EventDto event) implements ServerMessage {}

    record Other(String type) implements ServerMessage {}

    static ServerMessage read(JsonCodec codec, JsonNode message) throws IOException {
        String type = message.path("type").asText("");
        return switch (type) {
            case "welcome" -> new Welcomed(codec.read(message, Welcome.class));
            case REFUSED -> refused(message);
            case "reply" -> reply(id(message), message.path("reply"));
            case "answered" -> answered(codec, id(message), message.path("answer"));
            case "feed" -> feed(codec, message);
            default -> new Other(type);
        };
    }

    private static Refused refused(JsonNode node) {
        return new Refused(node.path("code").asText(FAILED), node.path("message").asText("It was refused."));
    }

    private static ServerMessage reply(long id, JsonNode reply) {
        return new Reply(id, reply.path("outcome").asText("").equals(REFUSED) ? refused(reply) : null);
    }

    private static ServerMessage answered(JsonCodec codec, long id, JsonNode answer) throws IOException {
        if (answer.path("kind").asText("").equals(FAILED)) {
            return new Reply(id, refused(answer));
        }
        return answer.has("chat") && answer.has("messages")
                ? new Page(id, codec.read(answer, ChatPageDto.class)) : new Reply(id, null);
    }

    private static ServerMessage feed(JsonCodec codec, JsonNode message) throws IOException {
        JsonNode seq = message.path("seq");
        if (!seq.isIntegralNumber()) {
            throw new FrameException("a feed has no sequence");
        }
        return message.path("feed").asText("").equals(SNAPSHOT)
                ? new Snapshot(seq.longValue(), codec.read(message, SnapshotDto.class))
                : new Event(seq.longValue(), codec.read(message.path("kind"), EventDto.class));
    }

    private static long id(JsonNode message) {
        return message.path("id").asLong();
    }
}
