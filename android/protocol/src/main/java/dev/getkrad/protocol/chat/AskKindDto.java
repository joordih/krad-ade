package dev.getkrad.protocol.chat;

import com.fasterxml.jackson.annotation.JsonProperty;
import com.fasterxml.jackson.databind.DeserializationContext;
import com.fasterxml.jackson.databind.JsonMappingException;
import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.annotation.JsonDeserialize;
import dev.getkrad.protocol.json.Absent;
import dev.getkrad.protocol.json.TaggedDeserializer;
import java.io.IOException;
import java.util.List;

@JsonDeserialize(using = AskKindDto.Reader.class)
public sealed interface AskKindDto {
    @JsonDeserialize
    record Permission(
            @JsonProperty(value = "tool", required = true) String tool,
            @JsonProperty("kind") String kind,
            @JsonProperty("summary") String summary,
            @JsonProperty("title") String title,
            @JsonProperty("edit") FileEditDto edit) implements AskKindDto {
        public Permission {
            summary = Absent.text(summary);
        }
    }

    @JsonDeserialize
    record AcpPermission(
            @JsonProperty(value = "tool", required = true) ToolCallDto tool,
            @JsonProperty("options") List<Option> options) implements AskKindDto {
        public AcpPermission {
            options = Absent.list(options);
        }
    }

    record Questions(List<Question> questions) implements AskKindDto {}

    @JsonDeserialize
    record Plan(@JsonProperty(value = "plan", required = true) String text) implements AskKindDto {}

    @JsonDeserialize
    record Link(
            @JsonProperty("agent") String agent,
            @JsonProperty("message") String message,
            @JsonProperty(value = "url", required = true) String url) implements AskKindDto {}

    record Unknown(String tag) implements AskKindDto {}

    record Option(
            @JsonProperty(value = "id", required = true) String id,
            @JsonProperty("name") String name,
            @JsonProperty("kind") String kind) {}

    record Question(
            @JsonProperty(value = "question", required = true) String text,
            @JsonProperty("header") String header,
            @JsonProperty("options") List<Choice> options,
            @JsonProperty("multiSelect") boolean many) {
        public Question {
            options = Absent.list(options);
        }
    }

    record Choice(
            @JsonProperty(value = "label", required = true) String label,
            @JsonProperty("description") String description) {}

    final class Reader extends TaggedDeserializer<AskKindDto> {
        @Override
        protected AskKindDto read(String tag, JsonNode value, DeserializationContext context) throws IOException {
            try {
                return switch (tag) {
                    case "permission" -> context.readTreeAsValue(value, Permission.class);
                    case "acp_permission" -> context.readTreeAsValue(value, AcpPermission.class);
                    case "questions" -> new Questions(
                            List.of(context.readTreeAsValue(value, Question[].class)));
                    case "plan" -> context.readTreeAsValue(value, Plan.class);
                    case "url" -> context.readTreeAsValue(value, Link.class);
                    default -> new Unknown(tag);
                };
            } catch (JsonMappingException unreadable) {
                return new Unknown(tag);
            }
        }
    }
}
