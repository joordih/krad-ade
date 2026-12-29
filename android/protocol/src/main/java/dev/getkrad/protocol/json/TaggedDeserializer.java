package dev.getkrad.protocol.json;

import com.fasterxml.jackson.core.JsonParser;
import com.fasterxml.jackson.databind.DeserializationContext;
import com.fasterxml.jackson.databind.JsonDeserializer;
import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.node.NullNode;
import java.io.IOException;
import java.util.Map;

public abstract class TaggedDeserializer<T> extends JsonDeserializer<T> {
    private static final String NO_TAG = "";

    protected abstract T read(String tag, JsonNode value, DeserializationContext context) throws IOException;

    @Override
    public final T deserialize(JsonParser parser, DeserializationContext context) throws IOException {
        JsonNode node = context.readTree(parser);
        if (node.isTextual()) {
            return read(node.textValue(), NullNode.getInstance(), context);
        }
        if (node.isObject() && !node.isEmpty()) {
            Map.Entry<String, JsonNode> only = node.properties().iterator().next();
            return read(only.getKey(), only.getValue(), context);
        }
        return read(NO_TAG, node, context);
    }
}
