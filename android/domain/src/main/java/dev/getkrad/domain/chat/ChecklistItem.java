package dev.getkrad.domain.chat;

public record ChecklistItem(String text, Status status) {
    public enum Status { PENDING, ACTIVE, DONE }
}
