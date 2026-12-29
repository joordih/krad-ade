package dev.getkrad.domain.inbox;

final class Denials {
    static final Decision DECLINED = new Decision.Deny("The user declined this");

    private Denials() {}

    static boolean isExplained(Decision decision) {
        return decision instanceof Decision.Deny deny && !deny.message().isBlank();
    }
}
