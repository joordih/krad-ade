package dev.getkrad.presentation.chat;

import dev.getkrad.domain.chat.AnswerPart;
import dev.getkrad.domain.chat.ChatLog;
import dev.getkrad.domain.chat.ChatMessage;
import dev.getkrad.domain.chat.ToolCall;
import dev.getkrad.domain.chat.ToolOutput;
import dev.getkrad.presentation.markdown.Markdown;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

final class MessageReader {
    private static final int LONGEST_OUTPUT = 12_000;
    private static final String CUT = "\n… Open the chat on your computer to read the rest.";

    private record Read(ChatMessage source, MessageView view) {}

    private Map<Integer, Read> known = Map.of();

    List<MessageView> read(ChatLog log) {
        Map<Integer, Read> next = new HashMap<>();
        List<MessageView> views = new ArrayList<>(log.messages().size());
        for (int local = 0; local < log.messages().size(); local++) {
            int index = log.from() + local;
            ChatMessage message = log.messages().get(local);
            Read before = known.get(index);
            Read read = before != null && before.source() == message ? before : new Read(message, view(index, message));
            next.put(index, read);
            views.add(read.view());
        }
        known = next;
        return views;
    }

    private static MessageView view(int index, ChatMessage message) {
        List<PartView> parts = new ArrayList<>();
        for (AnswerPart part : message.parts()) {
            PartView view = view(part, message);
            if (view != null) {
                parts.add(view);
            }
        }
        if (parts.isEmpty() && !message.fromUser() && !message.text().isBlank()) {
            parts.add(new PartView.Text(Markdown.blocks(message.text())));
        }
        return new MessageView(
                "message-" + index, message.fromUser(), message.text(), parts, message.checklist(),
                message.error(), message.running());
    }

    private static PartView view(AnswerPart part, ChatMessage message) {
        if (part instanceof AnswerPart.Text text) {
            return text.text().isBlank() ? null : new PartView.Text(Markdown.blocks(text.text()));
        }
        if (part instanceof AnswerPart.Thinking thinking) {
            return thinking.text().isBlank() ? null : new PartView.Thinking(thinking.text());
        }
        if (part instanceof AnswerPart.Tool tool) {
            return tool(tool.call(), message);
        }
        AnswerPart.Decision decision = (AnswerPart.Decision) part;
        return new PartView.Decision(decision.subject(), decision.verdict());
    }

    private static PartView tool(ToolCall call, ChatMessage message) {
        ToolOutput output = message.outputs().get(call.id());
        boolean failed = output != null && output.failure() != null;
        PartView.Tool.State state = failed
                ? PartView.Tool.State.FAILED
                : output == null && message.running() ? PartView.Tool.State.RUNNING : PartView.Tool.State.DONE;
        String text = output == null ? "" : failed ? output.failure() : output.text();
        String target = call.target().isEmpty() ? call.name() : call.target();
        return new PartView.Tool(call.kind().verb, target, state, shorter(text), call.edits());
    }

    private static String shorter(String text) {
        return text == null ? "" : text.length() <= LONGEST_OUTPUT ? text : text.substring(0, LONGEST_OUTPUT) + CUT;
    }
}
