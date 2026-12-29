package dev.getkrad.domain.inbox;

import java.util.List;

public record PickedAnswer(String question, List<String> labels) {
    public PickedAnswer {
        labels = List.copyOf(labels);
    }
}
