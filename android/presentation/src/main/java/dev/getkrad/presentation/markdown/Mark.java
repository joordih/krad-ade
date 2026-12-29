package dev.getkrad.presentation.markdown;

public record Mark(int start, int end, Style style, String link) {
    public enum Style { BOLD, ITALIC, CODE, STRIKE, LINK }
}
