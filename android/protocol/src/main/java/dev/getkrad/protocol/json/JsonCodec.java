package dev.getkrad.protocol.json;

import com.fasterxml.jackson.core.JsonFactory;
import com.fasterxml.jackson.core.StreamReadConstraints;
import com.fasterxml.jackson.core.StreamReadFeature;
import com.fasterxml.jackson.databind.DeserializationFeature;
import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.ObjectMapper;
import com.fasterxml.jackson.databind.json.JsonMapper;
import com.fasterxml.jackson.databind.node.ObjectNode;
import java.io.IOException;

public final class JsonCodec {
    private static final int DEEPEST = 128;
    private static final int LONGEST_TEXT = 8 * 1024 * 1024;

    private final ObjectMapper mapper = JsonMapper.builder(JsonFactory.builder()
                    .streamReadConstraints(StreamReadConstraints.builder()
                            .maxNestingDepth(DEEPEST).maxStringLength(LONGEST_TEXT).build())
                    .disable(StreamReadFeature.INCLUDE_SOURCE_IN_LOCATION)
                    .build())
            .disable(DeserializationFeature.FAIL_ON_UNKNOWN_PROPERTIES)
            .enable(DeserializationFeature.FAIL_ON_TRAILING_TOKENS)
            .build();

    public JsonNode tree(byte[] json, int offset, int length) throws IOException {
        JsonNode node = mapper.readTree(json, offset, length);
        if (node == null || node.isMissingNode()) {
            throw new IOException("there is no JSON to read");
        }
        return node;
    }

    public JsonNode tree(byte[] json) throws IOException {
        return tree(json, 0, json.length);
    }

    public <T> T read(byte[] json, Class<T> type) throws IOException {
        return read(tree(json), type);
    }

    public <T> T read(JsonNode node, Class<T> type) throws IOException {
        T value = mapper.treeToValue(node, type);
        if (value == null) {
            throw new IOException("the JSON holds nothing");
        }
        return value;
    }

    public byte[] write(Object value) throws IOException {
        return mapper.writeValueAsBytes(value);
    }

    public JsonNode toTree(Object value) {
        return mapper.valueToTree(value);
    }

    public ObjectNode object() {
        return mapper.createObjectNode();
    }
}
