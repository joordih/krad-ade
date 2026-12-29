package dev.getkrad.presentation.shell;

import dev.getkrad.domain.connection.LinkStatus;
import dev.getkrad.domain.connection.Permission;
import dev.getkrad.domain.runtime.RuntimeState;

public record LinkView(Kind kind, String title, String detail) {
    public enum Kind { LIVE, CONNECTING, SYNCING, OFFLINE, REVOKED, INCOMPATIBLE, NOT_ALLOWED, READ_ONLY }

    private static final String LIVE = "Connected";
    private static final String CONNECTING = "Connecting…";
    private static final String SYNCING = "Syncing…";
    private static final String OFFLINE = "Not connected";
    private static final String KEPT = "What you see may be out of date.";
    private static final String REVOKED = "Pair this device again";
    private static final String INCOMPATIBLE = "Update needed";
    private static final String NOT_ALLOWED = "This device cannot read this computer";
    private static final String GRANT = "Give it permission in Krad Connect on your computer.";
    private static final String READ_ONLY = "Read only";
    private static final String CANNOT_DRIVE = "This device can follow agents but not start or steer them.";

    public static LinkView of(RuntimeState state) {
        LinkStatus status = state.status();
        if (status instanceof LinkStatus.Refused refused) {
            return new LinkView(Kind.REVOKED, REVOKED, refused.message());
        }
        if (status instanceof LinkStatus.Incompatible incompatible) {
            return new LinkView(Kind.INCOMPATIBLE, INCOMPATIBLE, incompatible.message());
        }
        if (status instanceof LinkStatus.Unresponsive unresponsive) {
            return new LinkView(Kind.OFFLINE, OFFLINE, unresponsive.message());
        }
        if (status instanceof LinkStatus.Waiting waiting) {
            return new LinkView(Kind.OFFLINE, OFFLINE, "Trying again in " + waiting.seconds() + " s. " + KEPT);
        }
        if (status instanceof LinkStatus.Idle) {
            return new LinkView(Kind.OFFLINE, OFFLINE, KEPT);
        }
        if (status instanceof LinkStatus.Connecting) {
            return new LinkView(Kind.CONNECTING, CONNECTING, "");
        }
        if (!status.allows(Permission.READ)) {
            return new LinkView(Kind.NOT_ALLOWED, NOT_ALLOWED, GRANT);
        }
        if (!state.synced()) {
            return new LinkView(Kind.SYNCING, SYNCING, "");
        }
        return status.allows(Permission.DRIVE)
                ? new LinkView(Kind.LIVE, LIVE, "") : new LinkView(Kind.READ_ONLY, READ_ONLY, CANNOT_DRIVE);
    }

    public boolean canRetry() {
        return kind == Kind.OFFLINE || kind == Kind.INCOMPATIBLE || kind == Kind.NOT_ALLOWED;
    }

    public boolean canPair() {
        return kind == Kind.REVOKED;
    }

    public boolean isBusy() {
        return kind == Kind.CONNECTING || kind == Kind.SYNCING;
    }

    public boolean isQuiet() {
        return kind == Kind.LIVE;
    }
}
