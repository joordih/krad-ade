package dev.getkrad.domain.chat;

import dev.getkrad.domain.agents.Harness;
import java.util.List;

public record ChatState(
        Harness harness,
        boolean working,
        boolean alive,
        String resume,
        String model,
        String chosenModel,
        String effort,
        String permissionMode,
        Long contextTokens,
        Long contextWindow,
        List<String> queued,
        String problem,
        List<String> notices,
        boolean earlier,
        List<AcpMode> acpModes,
        String acpMode) {

    public ChatState {
        queued = List.copyOf(queued);
        notices = List.copyOf(notices);
        acpModes = List.copyOf(acpModes);
    }

    public static ChatState of(Harness harness) {
        return new ChatState(
                harness, false, false, null, null, null, null, null, null, null,
                List.of(), null, List.of(), false, List.of(), null);
    }
}
