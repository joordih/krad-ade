package dev.getkrad.domain.inbox;

public record PermissionOption(String id, String name, Grant grant) {
    public enum Grant { ALLOW_ONCE, ALLOW_ALWAYS, REJECT_ONCE, REJECT_ALWAYS, UNKNOWN }
}
