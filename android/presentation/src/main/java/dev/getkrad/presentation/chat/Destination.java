package dev.getkrad.presentation.chat;

record Destination(String computer, String environment, Long project) {
    boolean isUnsettled() {
        return environment == null;
    }

    boolean isSameComputer(Destination other) {
        return computer.equals(other.computer);
    }
}
