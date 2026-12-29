package dev.getkrad.domain.chat;

import java.util.List;

public record ToolCall(String id, String name, ToolKind kind, String summary, List<FileEdit> edits) {
    public ToolCall {
        edits = List.copyOf(edits);
    }

    public String target() {
        return summary.isEmpty() && !edits.isEmpty() ? edits.get(0).path() : summary;
    }
}
