package dev.getkrad.domain.inbox;

public enum AttentionKind {
    PERMISSION("Permission"), ASK("Question"), ERROR("Error"), FINISHED("Finished");

    public final String label;

    AttentionKind(String label) {
        this.label = label;
    }
}
