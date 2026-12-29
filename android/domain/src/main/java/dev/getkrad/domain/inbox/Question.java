package dev.getkrad.domain.inbox;

import java.util.List;

public record Question(String text, String header, List<Option> options, boolean many) {
    public Question {
        options = List.copyOf(options);
    }

    public record Option(String label, String description) {}

    public boolean offers(String label) {
        return options.stream().anyMatch(option -> option.label().equals(label));
    }
}
