package dev.getkrad.domain.themes;

public final class InvalidTheme extends Exception {
    private static final long serialVersionUID = 1L;

    public InvalidTheme(String message) {
        super(message);
    }
}
