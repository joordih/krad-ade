package dev.getkrad.domain.themes;

public record Palette(
        boolean dark,
        ThemeColor backdrop,
        ThemeColor backdropEnd,
        ThemeColor textStrong,
        ThemeColor text,
        ThemeColor textSubtle,
        ThemeColor textMuted,
        ThemeColor textDisabled,
        ThemeColor surface,
        ThemeColor selectedRow,
        ThemeColor panel,
        ThemeColor chip,
        ThemeColor chipText,
        ThemeColor accent,
        ThemeColor accentPressed,
        ThemeColor onAccent,
        ThemeColor attention,
        ThemeColor success,
        ThemeColor warning,
        ThemeColor error,
        ThemeColor info,
        Code code) {

    private static final float TEXT_MIX = 0.12f;
    private static final float SUBTLE_MIX = 0.3f;
    private static final float DISABLED_MIX = 0.45f;
    private static final float BACKDROP_MIX = 0.5f;
    private static final float SELECTED_MIX = 0.1f;
    private static final float CHIP_MIX = 0.08f;
    private static final float ACCENT_SHADE = 0.15f;

    public record Code(
            ThemeColor keyword, ThemeColor string, ThemeColor comment, ThemeColor number, ThemeColor type) {}

    public static Palette of(Theme theme) {
        Theme.Interface ui = theme.colors();
        Theme.Syntax syntax = theme.syntax();
        return new Palette(
                theme.appearance() == Appearance.DARK,
                ui.background(),
                ui.background().mix(ui.surface(), BACKDROP_MIX),
                ui.text(),
                ui.text().mix(ui.background(), TEXT_MIX),
                ui.text().mix(ui.background(), SUBTLE_MIX),
                ui.mutedText(),
                ui.mutedText().mix(ui.background(), DISABLED_MIX),
                ui.surface(),
                ui.surface().mix(ui.text(), SELECTED_MIX),
                ui.panel(),
                ui.panel().mix(ui.text(), CHIP_MIX),
                ui.mutedText(),
                ui.accent(),
                ui.accent().mix(ThemeColor.BLACK, ACCENT_SHADE),
                ui.onAccent(),
                ui.warning(),
                ui.success(),
                ui.warning(),
                ui.error(),
                ui.info(),
                new Code(syntax.keyword(), syntax.string(), syntax.comment(), syntax.number(), syntax.type()));
    }
}
