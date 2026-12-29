package dev.getkrad.domain.inbox;

import dev.getkrad.domain.agents.AgentRef;

public record AskRef(AgentRef chat, long id) {}
