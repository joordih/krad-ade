package dev.getkrad.domain.runtime;

import dev.getkrad.domain.agents.AgentChoice;
import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.agents.Harness;
import dev.getkrad.domain.agents.PermissionMode;
import dev.getkrad.domain.connection.Permission;
import dev.getkrad.domain.inbox.Decision;

public sealed interface Action {
    record Send(AgentRef chat, String text) implements Action {}

    record Queue(AgentRef chat, String text) implements Action {}

    record Interrupt(AgentRef chat) implements Action {}

    record SetModel(AgentRef chat, String model) implements Action {}

    record SetEffort(AgentRef chat, String effort) implements Action {}

    record SetMode(AgentRef chat, PermissionMode mode) implements Action {}

    record SetAcpMode(AgentRef chat, String mode) implements Action {}

    record ShowEarlier(AgentRef chat) implements Action {}

    record Answer(AgentRef chat, long ask, Decision decision) implements Action {}

    record OpenSession(String environment, long session, Long project) implements Action {}

    record CaptureChanges(String environment, long session) implements Action {}

    record RenameSession(String environment, long session, String name) implements Action {}

    record ToggleSessionMute(String environment, long session) implements Action {}

    record OpenNode(AgentRef chat, String title, Harness harness, Long project) implements Action {}

    record OpenChat(AgentRef chat, AgentChoice choice, String resume) implements Action {}

    record Seen(AgentRef target) implements Action {}

    record Dismiss(AgentRef target) implements Action {}

    record ClearHistory() implements Action {}

    record RefreshUsage() implements Action {}

    default Permission permission() {
        return this instanceof Answer ? Permission.ANSWER : Permission.DRIVE;
    }
}
