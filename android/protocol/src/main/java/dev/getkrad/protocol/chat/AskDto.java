package dev.getkrad.protocol.chat;

import com.fasterxml.jackson.annotation.JsonProperty;

public record AskDto(
        @JsonProperty(value = "chat", required = true) AgentRefDto chat,
        @JsonProperty(value = "ask", required = true) long id,
        @JsonProperty(value = "kind", required = true) AskKindDto kind) {}
