package dev.getkrad.domain.chat;

import dev.getkrad.domain.support.Lists;
import java.util.List;
import java.util.Map;

public record ChatMessage(
        boolean fromUser,
        String text,
        List<AnswerPart> parts,
        String error,
        boolean running,
        List<ChecklistItem> checklist,
        Map<String, ToolOutput> outputs) {

    public ChatMessage {
        parts = List.copyOf(parts);
        checklist = List.copyOf(checklist);
        outputs = Map.copyOf(outputs);
    }

    public ChatMessage appending(String piece) {
        int last = parts.size() - 1;
        List<AnswerPart> next = last >= 0 && parts.get(last) instanceof AnswerPart.Text known
                ? Lists.replaced(parts, last, new AnswerPart.Text(known.text() + piece))
                : Lists.with(parts, new AnswerPart.Text(piece));
        return new ChatMessage(fromUser, text + piece, next, error, running, checklist, outputs);
    }
}
