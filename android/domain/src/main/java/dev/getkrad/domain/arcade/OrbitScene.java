package dev.getkrad.domain.arcade;

import dev.getkrad.domain.arcade.OrbitLevel.Tile;

final class OrbitScene {
    private static final int SIDE = 3;
    private static final float HALF = SIDE / 2f;
    private static final int FLOOR = Stage.ROWS - 2;
    private static final int UNITS_PER_PIXEL = 120;
    private static final int PIXELS_PER_BLOCK = Rider.BLOCK / UNITS_PER_PIXEL;
    private static final int PLAYER_SHARE = 5;
    private static final int BAR_SHARE = 3;
    private static final int FULL = 100;
    private static final float CEILING_ROW = 0.5f;
    private static final int REACH = 5;
    private static final float EDGE = 1;
    private static final float RIM = 1.5f;
    private static final float EYE = 0.5f;
    private static final Sprite SPIKE = new Sprite("..##..", "..##..", ".####.", ".#..#.", "##..##", "######");
    private static final Sprite FANG = new Sprite("######", "##..##", ".#..#.", ".####.", "..##..", "..##..");
    private static final Sprite RING = new Sprite(".####.", "##..##", "#....#", "#....#", "##..##", ".####.");
    private static final Sprite PAD = new Sprite("......", "......", "......", "......", ".####.", "######");
    private static final Sprite PORTAL = new Sprite(".####.", ".#..#.", ".#..#.", ".#..#.", ".#..#.", ".####.");
    private static final Sprite SHIP =
            new Sprite("...##...", "..####..", "##.##.##", "########", ".######.", "..#..#..");
    private static final Sprite FLAME = new Sprite(".#", "##", ".#");

    private final OrbitFlip game;
    private final Rider rider;
    private final DotPainter painter;
    private final int home;

    private OrbitScene(OrbitFlip game, DotPainter painter) {
        this.game = game;
        this.painter = painter;
        rider = game.rider;
        home = game.columns / PLAYER_SHARE;
    }

    static void paint(OrbitFlip game, DotPainter painter) {
        OrbitScene scene = new OrbitScene(game, painter);
        scene.level();
        scene.progress();
        scene.rider();
    }

    private void level() {
        for (int column = 0; column < game.columns; column++) {
            painter.dot(column, FLOOR, 1, Ink.LIT);
            painter.dot(column, CEILING_ROW, Stage.PIXEL, Ink.FAINT);
            painter.dot(column + Stage.PIXEL, CEILING_ROW, Stage.PIXEL, Ink.FAINT);
        }
        int first = rider.x / Rider.BLOCK - home / SIDE - 2;
        int last = first + game.columns / SIDE + 4;
        int camera = rider.x / UNITS_PER_PIXEL;
        for (int column = first; column <= last; column++) {
            float left = home + (column * PIXELS_PER_BLOCK - camera) * Stage.PIXEL;
            for (int row = 0; row < OrbitLevel.HEIGHT; row++) {
                tile(column, row, left, 1 + row * SIDE);
            }
        }
    }

    private void tile(int column, int row, float left, float top) {
        switch (OrbitLevel.tile(column, row)) {
            case EMPTY -> { }
            case BLOCK -> block(column, row, left, top);
            case SPIKE -> SPIKE.paint(left, top, Ink.BRIGHT, painter);
            case FANG -> FANG.paint(left, top, Ink.BRIGHT, painter);
            case RING -> RING.paint(left, top, Ink.PLAYER, painter);
            case PAD -> PAD.paint(left, top, Ink.PLAYER, painter);
            case SHIP, CUBE, FLIP -> PORTAL.paint(left, top, Ink.LIT, painter);
        }
    }

    private void block(int column, int row, float left, float top) {
        painter.dot(left, top, SIDE, Ink.FAINT);
        float far = SIDE - Stage.PIXEL;
        for (float step = 0; step < SIDE; step += Stage.PIXEL) {
            edge(column - 1, row, left, top + step);
            edge(column + 1, row, left + far, top + step);
            edge(column, row - 1, left + step, top);
            edge(column, row + 1, left + step, top + far);
        }
    }

    private void edge(int column, int row, float left, float top) {
        if (OrbitLevel.tile(column, row) != Tile.BLOCK) {
            painter.dot(left, top, Stage.PIXEL, Ink.BRIGHT);
        }
    }

    private void progress() {
        int width = game.columns / BAR_SHARE;
        int start = (game.columns - width) / 2;
        int done = game.percent() * width / FULL;
        for (int at = 0; at < width; at++) {
            painter.dot(start + at, 0, Stage.PIXEL, at < done ? Ink.BRIGHT : Ink.FAINT);
        }
    }

    private void rider() {
        float rise = Math.floorDiv(rider.altitude(), UNITS_PER_PIXEL) * Stage.PIXEL;
        float top = FLOOR - SIDE - rise;
        if (!rider.flies) {
            cube(top);
            return;
        }
        SHIP.paint(home - Stage.PIXEL, top, Ink.PLAYER, painter);
        if (rider.held) {
            FLAME.paint(home - HALF, top + 1, Ink.LIT, painter);
        }
    }

    private void cube(float top) {
        double turn = Math.PI * rider.airborne / Rider.JUMP_TICKS * (rider.flipped ? -1 : 1);
        double sin = Math.sin(turn);
        double cos = Math.cos(turn);
        for (int y = -REACH; y < REACH; y++) {
            for (int x = -REACH; x < REACH; x++) {
                double across = (x + Stage.PIXEL) * Stage.PIXEL;
                double down = (y + Stage.PIXEL) * Stage.PIXEL;
                double radius = Math.max(
                        Math.abs(across * cos + down * sin), Math.abs(down * cos - across * sin));
                if (radius >= EDGE && radius < RIM || radius < EYE) {
                    painter.dot(
                            home + HALF + x * Stage.PIXEL, top + HALF + y * Stage.PIXEL, Stage.PIXEL, Ink.PLAYER);
                }
            }
        }
    }
}
