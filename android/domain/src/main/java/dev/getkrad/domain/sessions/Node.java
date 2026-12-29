package dev.getkrad.domain.sessions;

import dev.getkrad.domain.agents.Harness;

public record Node(
        long id, String title, AgentState state, Harness harness, String resume, Long group, NodeKind kind) {}
