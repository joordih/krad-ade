package dev.getkrad.domain.arcade;

import java.util.Arrays;
import java.util.List;
import java.util.Optional;
import java.util.function.BiFunction;

public enum ArcadeGame {
    BYTE_RUN("byte_run", "Byte run", "tap to jump · swipe down to duck", ByteRun::new),
    BUG_HUNT("bug_hunt", "Bug hunt", "swipe to steer · eat every dot", BugHunt::new),
    LINE_BREAK("line_break", "Line break", "drag to move the paddle", LineBreak::new),
    TOKEN_TRAIL("token_trail", "Token trail", "swipe to turn", TokenTrail::new),
    ORBIT_FLIP("orbit_flip", "Orbit flip", "tap to jump · hold to fly", OrbitFlip::new);

    public static final List<ArcadeGame> ALL = List.of(values());

    public final String id;
    public final String label;
    public final String hint;
    private final BiFunction<Dice, Integer, Board> maker;

    ArcadeGame(String id, String label, String hint, BiFunction<Dice, Integer, Board> maker) {
        this.id = id;
        this.label = label;
        this.hint = hint;
        this.maker = maker;
    }

    public static Optional<ArcadeGame> of(String id) {
        return Arrays.stream(values()).filter(game -> game.id.equals(id)).findFirst();
    }

    public ArcadeGame next() {
        return ALL.get((ordinal() + 1) % ALL.size());
    }

    Board board(Dice dice, int columns) {
        return maker.apply(dice, columns);
    }
}
