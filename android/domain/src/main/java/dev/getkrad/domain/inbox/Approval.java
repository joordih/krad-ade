package dev.getkrad.domain.inbox;

public record Approval(long generation, long link, Ask ask, Decision decision) {}
