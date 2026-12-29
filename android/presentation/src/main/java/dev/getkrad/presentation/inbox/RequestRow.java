package dev.getkrad.presentation.inbox;

import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.agents.Harness;
import dev.getkrad.domain.inbox.AskRef;
import dev.getkrad.presentation.navigation.Route;

public record RequestRow(
        AgentRef chat, AskRef ask, RequestKind kind, Harness harness, String title, String preview, String place,
        String at) {
    public Route route(long generation) {
        return ask == null ? new Route.Chat(generation, chat) : new Route.Request(generation, ask);
    }

    public String key() {
        return chat + "/" + (ask == null ? "" : ask.id());
    }

    public boolean asks() {
        return kind != RequestKind.FINISHED;
    }
}
