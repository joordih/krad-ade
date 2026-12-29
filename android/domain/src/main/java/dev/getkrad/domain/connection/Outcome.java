package dev.getkrad.domain.connection;

public sealed interface Outcome {
    Outcome ACCEPTED = new Accepted();
    Outcome UNCERTAIN = new Uncertain();
    Outcome OFFLINE = new Refused("offline", "Not connected to your computer.");
    Outcome STALE = new Refused("stale", "This changed before it was sent. Check it and try again.");
    Outcome FORBIDDEN = new Refused("forbidden", "This device is not allowed to do that.");

    String UNCONFIRMED = "The connection dropped before your computer confirmed this.";

    record Accepted() implements Outcome {}

    record Refused(String code, String message) implements Outcome {}

    record Uncertain() implements Outcome {}

    default boolean isAccepted() {
        return this instanceof Accepted;
    }

    default String explanation() {
        if (this instanceof Refused refused) {
            return refused.message();
        }
        return isAccepted() ? "" : UNCONFIRMED;
    }
}
