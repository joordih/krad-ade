package dev.getkrad.presentation.markdown;

public record CodeSpan(int start, int end, Kind kind) {
    public enum Kind { KEYWORD, STRING, COMMENT, NUMBER, TYPE }
}
