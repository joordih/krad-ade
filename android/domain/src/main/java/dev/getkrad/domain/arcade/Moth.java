package dev.getkrad.domain.arcade;

import java.util.List;

final class Moth {
    private static final float LIFE = 9;
    private static final float FADE = 2.5f;
    private static final float BLINK = 0.2f;
    private static final float FLAP = 0.12f;
    private static final float HOP = 0.55f;
    private static final Sprite OPEN = new Sprite("#..#", "####", ".##.", "#..#");
    private static final Sprite SHUT = new Sprite("....", "####", "####", ".##.");

    Cell cell;
    private float left = LIFE;
    private float hop = HOP;

    Moth(Cell cell) {
        this.cell = cell;
    }

    boolean flutters(float seconds) {
        left -= seconds;
        hop -= seconds;
        if (hop > 0) {
            return false;
        }
        hop += HOP;
        return true;
    }

    boolean isGone() {
        return left <= 0;
    }

    void hopTo(List<Cell> ways, Dice dice) {
        Cell next = dice.any(ways);
        cell = next == null ? cell : next;
    }

    void paint(DotPainter painter) {
        if (left < FADE && !Stage.alternates(left, BLINK)) {
            return;
        }
        (Stage.alternates(left, FLAP) ? OPEN : SHUT).paint(cell.left(), cell.top(), Ink.PLAYER, painter);
    }
}
