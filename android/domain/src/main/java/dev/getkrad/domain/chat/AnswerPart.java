package dev.getkrad.domain.chat;

public sealed interface AnswerPart {
    record Thinking(String text) implements AnswerPart {}

    record Text(String text) implements AnswerPart {}

    record Tool(ToolCall call) implements AnswerPart {}

    record Decision(String subject, String verdict) implements AnswerPart {}
}
