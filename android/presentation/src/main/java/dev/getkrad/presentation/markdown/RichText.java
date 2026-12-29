package dev.getkrad.presentation.markdown;

import java.util.List;

public record RichText(String text, List<Mark> marks) {
    public RichText {
        marks = List.copyOf(marks);
    }
}
