package dev.getkrad.presentation.sessions;

import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.agents.Harness;

public record ChatRow(
        AgentRef chat, long session, Harness harness, String title, String agent, String project, Status status,
        boolean nested, boolean muted) {
    public String detail() {
        return project.isEmpty() ? agent : agent + " · " + project;
    }
}
