package dev.getkrad.presentation.pairing;

import dev.getkrad.domain.connection.Computer;

public record PairingState(Step step, Computer computer, String problem, boolean offersDemo) {
    public enum Step { FORM, CONFIRM, PAIRING }
}
