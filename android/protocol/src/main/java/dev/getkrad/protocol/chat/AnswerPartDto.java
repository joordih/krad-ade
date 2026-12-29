package dev.getkrad.protocol.chat;

import com.fasterxml.jackson.databind.DeserializationContext;
import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.annotation.JsonDeserialize;
import dev.getkrad.protocol.json.TaggedDeserializer;
import java.io.IOException;

@JsonDeserialize(using = AnswerPartDto.Reader.class)
public sealed interface AnswerPartDto {
    record Thinking(String text) implements AnswerPartDto {}

    record Text(String text) implements AnswerPartDto {}

    record Tool(ToolCallDto call) implements AnswerPartDto {}

    record Asked(String subject, String verdict) implements AnswerPartDto {}

    record Unknown(String tag) implements AnswerPartDto {}

    final class Reader extends TaggedDeserializer<AnswerPartDto> {
        @Override
        protected AnswerPartDto read(String tag, JsonNode value, DeserializationContext context) throws IOException {
            return switch (tag) {
                case "thinking" -> new Thinking(value.asText(""));
                case "text" -> new Text(value.asText(""));
                case "tool" -> new Tool(context.readTreeAsValue(value, ToolCallDto.class));
                case "ask" -> new Asked(value.path("subject").asText(""), verdict(value.path("verdict")));
                default -> new Unknown(tag);
            };
        }

        private static String verdict(JsonNode verdict) {
            return verdict.isObject() && !verdict.isEmpty() ? verdict.fieldNames().next() : verdict.asText("");
        }
    }
}
