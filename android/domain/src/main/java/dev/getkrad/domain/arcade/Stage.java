package dev.getkrad.domain.arcade;

public final class Stage {
    public static final int ROWS = 24;
    public static final int NARROWEST = 72;
    public static final int WIDEST = 320;

    static final int CELL_DOTS = 2;
    static final int CELLS_Y = ROWS / CELL_DOTS;
    static final int CELL_COUNT = WIDEST / CELL_DOTS * CELLS_Y;
    static final float LONGEST_STEP = 0.05f;
    static final float PIXEL = 0.5f;

    private Stage() {}

    public static int columnsFitting(float width, float pitch) {
        if (pitch <= 0) {
            return NARROWEST;
        }
        int fitting = (int) (width / pitch) / CELL_DOTS * CELL_DOTS;
        return Math.max(NARROWEST, Math.min(WIDEST, fitting));
    }

    static float wrapped(float position, float period) {
        float rest = position % period;
        return rest < 0 ? rest + period : rest;
    }

    static boolean alternates(float position, float period) {
        return wrapped(position, period * 2) >= period;
    }
}
