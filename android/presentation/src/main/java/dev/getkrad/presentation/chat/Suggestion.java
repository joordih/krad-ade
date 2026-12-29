package dev.getkrad.presentation.chat;

public enum Suggestion {
    LEAD("Lead with workers",
            "Coordinate a team of workers to plan, implement and verify this task in parallel."),
    REVIEW("Review my diff",
            "Review the local changes and identify bugs, regressions and missing tests. Do not edit files."),
    TESTS("Fix the tests", "Run the tests, find why they fail and fix the cause without weakening them."),
    EXPLAIN("Explain the project", "Explain how this project is organised and where I should start reading.");

    public final String label;
    public final String prompt;

    Suggestion(String label, String prompt) {
        this.label = label;
        this.prompt = prompt;
    }

    static boolean isOne(String text) {
        for (Suggestion known : values()) {
            if (known.prompt.equals(text)) {
                return true;
            }
        }
        return false;
    }
}
