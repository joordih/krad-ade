package dev.getkrad.presentation.chat;

import dev.getkrad.domain.agents.PermissionMode;

public record ModeOption(String id, String label, String meaning) {
    public static ModeOption of(PermissionMode mode) {
        return new ModeOption(mode.wire, mode.label, mode.meaning);
    }
}
