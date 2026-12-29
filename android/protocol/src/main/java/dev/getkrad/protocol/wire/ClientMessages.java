package dev.getkrad.protocol.wire;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.node.ObjectNode;
import dev.getkrad.protocol.json.JsonCodec;

public final class ClientMessages {
    private final JsonCodec codec;

    public ClientMessages(JsonCodec codec) {
        this.codec = codec;
    }

    public JsonNode hello(String build) {
        return codec.object()
                .put("type", "hello")
                .put("protocol", Welcome.PROTOCOL)
                .put("revision", Welcome.REVISION)
                .put("build", build);
    }

    public JsonNode subscribe(Long since) {
        ObjectNode message = codec.object().put("type", "subscribe");
        return since == null ? message : message.put("since", since);
    }

    public JsonNode command(long id, JsonNode command) {
        ObjectNode message = codec.object().put("type", "command").put("id", id);
        return message.set("command", command);
    }
}
