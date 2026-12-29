package dev.getkrad.domain.preferences;

import java.util.Arrays;
import java.util.Optional;

public enum TextSize {
    SMALL("small", "Small", 0.9f), NORMAL("normal", "Default", 1), LARGE("large", "Large", 1.15f),
    HUGE("huge", "Larger", 1.3f);

    public final String id;
    public final String label;
    public final float scale;

    TextSize(String id, String label, float scale) {
        this.id = id;
        this.label = label;
        this.scale = scale;
    }

    public static Optional<TextSize> of(String id) {
        return Arrays.stream(values()).filter(size -> size.id.equals(id)).findFirst();
    }
}
