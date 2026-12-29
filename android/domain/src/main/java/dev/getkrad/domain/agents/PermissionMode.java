package dev.getkrad.domain.agents;

import java.util.Arrays;
import java.util.List;
import java.util.Optional;

public enum PermissionMode {
    MANUAL("manual", "Manual", "Asks before edits and commands"),
    ACCEPT_EDITS("acceptEdits", "Accept edits", "Edits files without asking about each change"),
    PLAN("plan", "Plan", "Plans first and changes nothing"),
    AUTO("auto", "Auto", "Works on its own and asks when it needs to");

    public static final List<PermissionMode> APPROVABLE = List.of(MANUAL, ACCEPT_EDITS, AUTO);

    public final String wire;
    public final String label;
    public final String meaning;

    PermissionMode(String wire, String label, String meaning) {
        this.wire = wire;
        this.label = label;
        this.meaning = meaning;
    }

    public static Optional<PermissionMode> of(String wire) {
        return Arrays.stream(values()).filter(mode -> mode.wire.equals(wire)).findFirst();
    }
}
