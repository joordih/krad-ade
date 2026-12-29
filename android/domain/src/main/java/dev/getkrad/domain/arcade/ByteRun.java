package dev.getkrad.domain.arcade;

import java.util.ArrayList;
import java.util.Iterator;
import java.util.List;

final class ByteRun extends Board {
    private static final int GROUND_ROW = Stage.ROWS - 2;
    private static final float RUNNER_COLUMN = 10;
    private static final float RUNNER_WIDTH = 6;
    private static final float RUNNER_HEIGHT = 6;
    private static final float DUCK_WIDTH = 8;
    private static final float DUCK_HEIGHT = 3.5f;
    private static final float RUNNER_SLACK = 1;
    private static final float BUG_SLACK = 0.5f;
    private static final float GRAVITY = 150;
    private static final float JUMP_SPEED = 52;
    private static final float DIVE_SPEED = 45;
    private static final float HALF_FLIGHT = JUMP_SPEED / GRAVITY;
    private static final float START_SPEED = 34;
    private static final float TOP_SPEED = 72;
    private static final float SPEEDUP = 0.7f;
    private static final float SHORTEST_GAP = 20;
    private static final float GAP_SPREAD = 30;
    private static final float GAP_PER_SPEED = 0.75f;
    private static final float DOTS_PER_POINT = 4;
    private static final int FLYERS_FROM = 25;
    private static final float STRIDE = 3;
    private static final float FLAP = 6;
    private static final float CLOUD_PACE = 0.15f;
    private static final float CLOUD_ROOM = 10;
    private static final float[][] CLOUDS = {{8, 3}, {37, 6}, {62, 2}, {91, 5}, {118, 3.5f}};
    private static final float PEBBLE_SPAN = 48;
    private static final float[][] PEBBLES =
            {{2, 1}, {9.5f, 1.5f}, {15, 1}, {22.5f, 1.5f}, {30, 1}, {36.5f, 1}, {43, 1.5f}};

    enum Bug {
        CRAWLER(4, 3, 0, RunnerSprites.CRAWLER_A, RunnerSprites.CRAWLER_B),
        STACK(3, 4, 0, RunnerSprites.STACK, RunnerSprites.STACK),
        STACKS(7, 4, 0, RunnerSprites.STACKS, RunnerSprites.STACKS),
        CONFLICT(4, 4, 0, RunnerSprites.CONFLICT, RunnerSprites.CONFLICT),
        LOW_FLYER(5, 3, 1, RunnerSprites.FLYER_A, RunnerSprites.FLYER_B),
        MIDDLE_FLYER(5, 3, 4, RunnerSprites.FLYER_A, RunnerSprites.FLYER_B),
        HIGH_FLYER(5, 3, 8.5f, RunnerSprites.FLYER_A, RunnerSprites.FLYER_B);

        private static final int GROUNDED = 4;

        private final float width;
        private final float tall;
        private final float base;
        private final Sprite first;
        private final Sprite second;

        Bug(float width, float tall, float base, Sprite first, Sprite second) {
            this.width = width;
            this.tall = tall;
            this.base = base;
            this.first = first;
            this.second = second;
        }
    }

    static final class Obstacle {
        private final Bug bug;
        private float left;

        Obstacle(Bug bug, float left) {
            this.bug = bug;
            this.left = left;
        }
    }

    final List<Obstacle> obstacles = new ArrayList<>();
    float height;
    private float velocity;
    private boolean ducking;
    private float speed;
    private float untilNext;
    private float travelled;

    ByteRun(Dice dice, int columns) {
        super(dice, columns);
        reset();
    }

    @Override
    void reset() {
        obstacles.clear();
        height = 0;
        velocity = 0;
        ducking = false;
        speed = START_SPEED;
        untilNext = 0;
        travelled = 0;
    }

    @Override
    void resize(int next) {
        columns = next;
    }

    private boolean isGrounded() {
        return height <= 0 && velocity <= 0;
    }

    boolean crouches() {
        return ducking && isGrounded();
    }

    @Override
    void act() {
        if (isGrounded()) {
            velocity = JUMP_SPEED;
        }
    }

    @Override
    void turn(Heading heading) {
        if (heading == Heading.UP) {
            act();
        } else if (heading == Heading.DOWN) {
            ducking = true;
            velocity = isGrounded() ? velocity : Math.min(velocity, -DIVE_SPEED);
        }
    }

    @Override
    void release() {
        ducking = false;
    }

    @Override
    void advance(float seconds) {
        fall(seconds);
        speed = Math.min(speed + SPEEDUP * seconds, TOP_SPEED);
        scroll(speed * seconds);
        if (play == Play.DEMO) {
            autopilot();
        }
        if (isHit()) {
            lose();
            return;
        }
        points = (int) (travelled / DOTS_PER_POINT);
    }

    private void fall(float seconds) {
        if (isGrounded()) {
            return;
        }
        velocity -= GRAVITY * seconds;
        height = Math.max(height + velocity * seconds, 0);
        if (height <= 0) {
            velocity = 0;
        }
    }

    private void scroll(float distance) {
        travelled += distance;
        Iterator<Obstacle> all = obstacles.iterator();
        while (all.hasNext()) {
            Obstacle obstacle = all.next();
            obstacle.left -= distance;
            if (obstacle.left + obstacle.bug.width <= 0) {
                all.remove();
            }
        }
        untilNext -= distance;
        if (untilNext <= 0) {
            boolean flying = points >= FLYERS_FROM || play == Play.DEMO;
            Bug bug = Bug.values()[dice.below(flying ? Bug.values().length : Bug.GROUNDED)];
            obstacles.add(new Obstacle(bug, columns));
            untilNext = SHORTEST_GAP + GAP_SPREAD * dice.unit() + speed * GAP_PER_SPEED;
        }
    }

    private void autopilot() {
        float lead = speed * HALF_FLIGHT;
        boolean ducks = false;
        boolean jumps = false;
        for (Obstacle obstacle : obstacles) {
            float ahead = obstacle.left + obstacle.bug.width / 2 - RUNNER_COLUMN - RUNNER_WIDTH / 2;
            if (obstacle.bug == Bug.MIDDLE_FLYER) {
                ducks |= ahead >= -lead && ahead < lead;
            } else if (obstacle.bug != Bug.HIGH_FLYER) {
                jumps |= ahead >= 0 && ahead <= lead;
            }
        }
        ducking = ducks;
        if (jumps) {
            act();
        }
    }

    private boolean isHit() {
        float left = RUNNER_COLUMN + RUNNER_SLACK;
        float right = RUNNER_COLUMN + (crouches() ? DUCK_WIDTH : RUNNER_WIDTH) - RUNNER_SLACK;
        float top = height + bodyHeight() - BUG_SLACK;
        return obstacles.stream().anyMatch(obstacle -> obstacle.left + BUG_SLACK < right
                && obstacle.left + obstacle.bug.width - BUG_SLACK > left
                && obstacle.bug.base < top
                && obstacle.bug.base + obstacle.bug.tall - BUG_SLACK > height);
    }

    private float bodyHeight() {
        return crouches() ? DUCK_HEIGHT : RUNNER_HEIGHT;
    }

    @Override
    void paint(DotPainter painter) {
        for (float[] cloud : CLOUDS) {
            float left = Stage.wrapped(cloud[0] - travelled * CLOUD_PACE, columns + CLOUD_ROOM) - CLOUD_ROOM;
            RunnerSprites.CLOUD.paint(left, cloud[1], Ink.FAINT, painter);
        }
        for (int column = 0; column < columns; column++) {
            painter.dot(column, GROUND_ROW, 1, Ink.LIT);
        }
        float shift = Stage.wrapped(travelled, PEBBLE_SPAN);
        for (float start = 0; start < columns + PEBBLE_SPAN; start += PEBBLE_SPAN) {
            for (float[] pebble : PEBBLES) {
                painter.dot(
                        Sprite.snapped(start + pebble[0] - shift), GROUND_ROW + pebble[1], Stage.PIXEL, Ink.LIT);
            }
        }
        boolean flaps = Stage.alternates(travelled, FLAP);
        for (Obstacle obstacle : obstacles) {
            Bug bug = obstacle.bug;
            (flaps ? bug.second : bug.first)
                    .paint(obstacle.left, GROUND_ROW - bug.base - bug.tall, Ink.BRIGHT, painter);
        }
        runner().paint(RUNNER_COLUMN, GROUND_ROW - bodyHeight() - height, Ink.PLAYER, painter);
    }

    private Sprite runner() {
        if (!isGrounded()) {
            return RunnerSprites.LEAP;
        }
        boolean second = Stage.alternates(travelled, STRIDE);
        if (ducking) {
            return second ? RunnerSprites.DUCK_B : RunnerSprites.DUCK_A;
        }
        return second ? RunnerSprites.STRIDE_B : RunnerSprites.STRIDE_A;
    }
}
