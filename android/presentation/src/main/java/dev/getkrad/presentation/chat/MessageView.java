package dev.getkrad.presentation.chat;

import dev.getkrad.domain.chat.ChecklistItem;
import java.util.List;

public record MessageView(
        String key,
        boolean fromUser,
        String text,
        List<PartView> parts,
        List<ChecklistItem> checklist,
        String error,
        boolean running) {
    public MessageView {
        parts = List.copyOf(parts);
        checklist = List.copyOf(checklist);
    }
}
