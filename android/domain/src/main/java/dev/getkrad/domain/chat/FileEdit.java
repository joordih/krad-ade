package dev.getkrad.domain.chat;

import java.util.List;

public record FileEdit(String path, List<EditLine> lines) {
    public FileEdit {
        lines = List.copyOf(lines);
    }

    public long added() {
        return lines.stream().filter(line -> line.change() == LineChange.ADDED).count();
    }

    public long removed() {
        return lines.stream().filter(line -> line.change() == LineChange.REMOVED).count();
    }
}
