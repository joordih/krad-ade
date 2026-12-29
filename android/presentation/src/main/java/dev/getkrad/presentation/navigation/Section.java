package dev.getkrad.presentation.navigation;

public enum Section {
    HOME("Home"), SESSIONS("Sessions"), INBOX("Inbox");

    public final String label;

    Section(String label) {
        this.label = label;
    }
}
