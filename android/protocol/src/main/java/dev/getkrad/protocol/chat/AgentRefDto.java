package dev.getkrad.protocol.chat;

import com.fasterxml.jackson.annotation.JsonProperty;

public record AgentRefDto(
        @JsonProperty(value = "environment", required = true) String environment,
        @JsonProperty(value = "terminal", required = true) long terminal) {}
