package dev.getkrad.presentation.chat;

import dev.getkrad.presentation.sessions.ProjectGroup;
import java.util.List;

public record NewChatState(
        long generation, String computer, List<ProjectGroup> projects, ProjectGroup project, AgentOptions options,
        boolean canStart, boolean starting, String notice) {
    public NewChatState {
        projects = List.copyOf(projects);
    }

    Destination destination() {
        return destination(computer, project);
    }

    static Destination destination(String computer, ProjectGroup project) {
        return project == null
                ? new Destination(computer, null, null)
                : new Destination(computer, project.environment(), project.project());
    }
}
