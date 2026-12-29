package dev.getkrad.domain.inbox;

import dev.getkrad.domain.agents.AgentRef;

public record Ask(AgentRef chat, long id, AskKind kind) {
    public AskRef ref() {
        return new AskRef(chat, id);
    }
}
