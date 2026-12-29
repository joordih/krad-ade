package dev.getkrad.domain.chat;

public enum ToolKind {
    SHELL("Run"), READ("Read"), EDIT("Edit"), SEARCH("Search"), FETCH("Fetch"), SUBAGENT("Agent"),
    CHECKLIST("Tasks"), QUESTION("Ask"), PLAN("Plan"), OTHER("Tool");

    public final String verb;

    ToolKind(String verb) {
        this.verb = verb;
    }
}
