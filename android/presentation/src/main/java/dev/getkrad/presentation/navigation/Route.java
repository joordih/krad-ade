package dev.getkrad.presentation.navigation;

import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.inbox.AskRef;

public sealed interface Route {
    long generation();

    record Chat(long generation, AgentRef chat) implements Route {}

    record Request(long generation, AskRef ask) implements Route {}

    record NewChat(long generation, String environment, Long project) implements Route {}
}
