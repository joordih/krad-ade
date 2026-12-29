package dev.getkrad.domain.inbox;

import dev.getkrad.domain.agents.AgentRef;
import java.time.Instant;

public record AttentionEntry(AgentRef target, AttentionKind kind, String title, Instant at) {}
