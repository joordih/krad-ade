package dev.getkrad.protocol.state;

import com.fasterxml.jackson.annotation.JsonProperty;

public record GatewayDto(@JsonProperty("state") String state) {
    private static final String READY = "ready";

    public boolean isReady() {
        return READY.equals(state);
    }
}
