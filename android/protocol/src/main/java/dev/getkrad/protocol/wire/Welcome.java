package dev.getkrad.protocol.wire;

import com.fasterxml.jackson.annotation.JsonProperty;
import java.util.List;

public record Welcome(
        @JsonProperty("protocol") int protocol,
        @JsonProperty("revision") int revision,
        @JsonProperty("min_revision") int minRevision,
        @JsonProperty("build") String build,
        @JsonProperty("run") String run,
        @JsonProperty("permissions") List<String> permissions,
        @JsonProperty("first_request") Long firstRequest) {

    public static final int PROTOCOL = 1;
    public static final int REVISION = 13;

    public boolean isCompatible() {
        return protocol == PROTOCOL && minRevision <= REVISION && run != null;
    }
}
