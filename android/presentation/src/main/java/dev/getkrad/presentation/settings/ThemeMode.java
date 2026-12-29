package dev.getkrad.presentation.settings;

public enum ThemeMode {
    SYSTEM("System"), LIGHT("Light"), DARK("Dark"), CHOSEN("Custom");

    public final String label;

    ThemeMode(String label) {
        this.label = label;
    }
}
