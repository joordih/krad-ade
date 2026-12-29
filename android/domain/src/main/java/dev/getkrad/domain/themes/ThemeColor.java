package dev.getkrad.domain.themes;

import java.util.Locale;
import java.util.Optional;
import java.util.regex.Pattern;

public record ThemeColor(int rgb) {
    public static final ThemeColor WHITE = new ThemeColor(0xffffff);
    public static final ThemeColor BLACK = new ThemeColor(0x000000);

    private static final Pattern HEX = Pattern.compile("#[0-9a-fA-F]{6}");
    private static final int RADIX = 16;
    private static final int CHANNEL = 0xff;
    private static final int RED = 16;
    private static final int GREEN = 8;
    private static final int BLUE = 0;

    public static Optional<ThemeColor> parse(String text) {
        return text != null && HEX.matcher(text).matches()
                ? Optional.of(new ThemeColor(Integer.parseInt(text.substring(1), RADIX))) : Optional.empty();
    }

    public ThemeColor mix(ThemeColor other, float amount) {
        return new ThemeColor(blend(other, amount, RED) | blend(other, amount, GREEN) | blend(other, amount, BLUE));
    }

    private int blend(ThemeColor other, float amount, int shift) {
        float ours = (rgb >> shift) & CHANNEL;
        float theirs = (other.rgb >> shift) & CHANNEL;
        return Math.min(Math.max(Math.round(ours + (theirs - ours) * amount), 0), CHANNEL) << shift;
    }

    public String hex() {
        return String.format(Locale.ROOT, "#%06x", rgb);
    }
}
