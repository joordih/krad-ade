package dev.getkrad.domain.agents;

public record AgentChoice(Harness harness, String model, String effort, PermissionMode mode) {
    public static AgentChoice of(Harness harness) {
        return new AgentChoice(harness, null, null, null);
    }

    public AgentChoice withModel(String next) {
        return new AgentChoice(harness, next, null, mode);
    }

    public AgentChoice withEffort(String next) {
        return new AgentChoice(harness, model, next, mode);
    }

    public AgentChoice withMode(PermissionMode next) {
        return new AgentChoice(harness, model, effort, next);
    }
}
