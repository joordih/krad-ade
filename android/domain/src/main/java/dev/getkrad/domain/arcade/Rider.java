package dev.getkrad.domain.arcade;

import dev.getkrad.domain.arcade.OrbitLevel.Tile;

final class Rider {
    static final int BLOCK = 720;
    static final int JUMP_TICKS = 50;
    static final int TICKS_PER_SECOND = 120;
    private static final int SPEED = 64;
    private static final int GRAVITY = 5;
    private static final int JUMP = 126;
    private static final int PAD_JUMP = 170;
    private static final int LIFT = 2;
    private static final int CLIMB = 44;
    private static final int LANDING = 260;
    private static final int INSET = 120;
    private static final int HEAD = 600;
    private static final int SPIKE_LEFT = 180;
    private static final int SPIKE_RIGHT = 540;
    private static final int SPIKE_TOP = 480;
    private static final int TOP_ROW = OrbitLevel.HEIGHT - 1;
    private static final int CEILING = TOP_ROW * BLOCK;
    private static final int UNUSED = -1;

    enum Fate { ALIVE, CRASHED, FINISHED }

    private interface Visit {
        boolean stopsAt(int column, int row);
    }

    int x;
    int height;
    int velocity;
    boolean flies;
    boolean flipped;
    int airborne;
    boolean held;
    boolean fresh;
    int used = UNUSED;

    Rider copy() {
        Rider copy = new Rider();
        copy.x = x;
        copy.height = height;
        copy.velocity = velocity;
        copy.flies = flies;
        copy.flipped = flipped;
        copy.airborne = airborne;
        copy.held = held;
        copy.fresh = fresh;
        copy.used = used;
        return copy;
    }

    int altitude() {
        return flipped ? CEILING - height : height;
    }

    Fate step(boolean hold) {
        fresh = hold && (fresh || !held);
        held = hold;
        x += SPEED;
        if (x >= OrbitLevel.length() * BLOCK) {
            return Fate.FINISHED;
        }
        passPortal();
        if (flies) {
            velocity = Math.max(-CLIMB, Math.min(CLIMB, velocity + (held ? LIFT : -LIFT)));
            airborne = 0;
        } else {
            velocity -= GRAVITY;
            airborne++;
        }
        height += velocity;
        settle();
        if (!flies) {
            launch();
        }
        return isCrashed() ? Fate.CRASHED : Fate.ALIVE;
    }

    private void land(int at) {
        height = at;
        velocity = 0;
        airborne = 0;
    }

    private void settle() {
        if (height <= 0) {
            land(0);
        }
        if (flies && height >= CEILING) {
            land(CEILING);
        }
        around((column, row) -> {
            if (tile(column, row) != Tile.BLOCK) {
                return false;
            }
            int bottom = row * BLOCK;
            int top = bottom + BLOCK;
            if (velocity <= 0 && height >= top - LANDING && height <= top) {
                land(top);
            }
            int head = height + BLOCK;
            if (flies && velocity >= 0 && head >= bottom && head <= bottom + LANDING) {
                land(bottom - BLOCK);
            }
            return false;
        });
    }

    private void launch() {
        if (held && airborne == 0) {
            velocity = JUMP;
            fresh = false;
            return;
        }
        around((column, row) -> {
            Tile tile = tile(column, row);
            if (tile == Tile.PAD && airborne == 0) {
                velocity = PAD_JUMP;
            } else if (tile == Tile.RING && fresh && used != column) {
                velocity = JUMP;
                used = column;
                fresh = false;
            }
            return false;
        });
    }

    private void passPortal() {
        int front = x + BLOCK / 2;
        int column = Math.floorDiv(front, BLOCK);
        if (used == column || Math.floorMod(front, BLOCK) < BLOCK / 2) {
            return;
        }
        Tile portal = Tile.EMPTY;
        for (int row = 0; row <= TOP_ROW && !portal.isPortal(); row++) {
            portal = OrbitLevel.tile(column, row);
        }
        if (!portal.isPortal()) {
            return;
        }
        used = column;
        if (portal == Tile.SHIP) {
            flies = true;
            return;
        }
        airborne = 1;
        if (portal == Tile.CUBE) {
            flies = false;
            return;
        }
        flipped = !flipped;
        height = CEILING - height;
        velocity = -velocity;
    }

    private boolean isCrashed() {
        int left = x + INSET;
        int right = x + BLOCK - INSET;
        int feet = height + LANDING + 1;
        int head = height + (flies ? BLOCK - LANDING - 1 : HEAD);
        return around((column, row) -> {
            int start = column * BLOCK;
            int bottom = row * BLOCK;
            boolean pricks = left < start + SPIKE_RIGHT && right > start + SPIKE_LEFT;
            return switch (tile(column, row)) {
                case BLOCK -> left < start + BLOCK && right > start && feet < bottom + BLOCK && head > bottom;
                case SPIKE -> pricks && isOver(bottom, bottom + SPIKE_TOP);
                case FANG -> pricks && isOver(bottom + BLOCK - SPIKE_TOP, bottom + BLOCK);
                default -> false;
            };
        });
    }

    private boolean isOver(int bottom, int top) {
        return height < top && height + BLOCK > bottom;
    }

    private boolean around(Visit visit) {
        int column = Math.floorDiv(x, BLOCK);
        int row = Math.floorDiv(height, BLOCK);
        for (int across = column; across <= column + 1; across++) {
            for (int up = row - 1; up <= row + 1; up++) {
                if (visit.stopsAt(across, up)) {
                    return true;
                }
            }
        }
        return false;
    }

    private Tile tile(int column, int row) {
        if (!flipped) {
            return OrbitLevel.tile(column, TOP_ROW - row);
        }
        Tile tile = OrbitLevel.tile(column, row);
        return switch (tile) {
            case SPIKE -> Tile.FANG;
            case FANG -> Tile.SPIKE;
            default -> tile;
        };
    }
}
