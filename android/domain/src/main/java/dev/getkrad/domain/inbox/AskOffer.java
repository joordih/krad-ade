package dev.getkrad.domain.inbox;

import dev.getkrad.domain.agents.PermissionMode;
import java.util.List;

public record AskOffer(Decision allow, Decision deny, List<PermissionMode> modes, String handoff) {
    public AskOffer {
        modes = List.copyOf(modes);
    }

    public static AskOffer choice(Decision allow, Decision deny) {
        return new AskOffer(allow, deny, List.of(), null);
    }

    public static AskOffer plan(List<PermissionMode> modes, Decision deny) {
        return new AskOffer(null, deny, modes, null);
    }

    public static AskOffer onComputer(String reason) {
        return new AskOffer(null, null, List.of(), reason);
    }

    public AskOffer withHandoff(String reason) {
        return new AskOffer(allow, deny, modes, reason);
    }
}
