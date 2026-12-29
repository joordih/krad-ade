package dev.getkrad.domain.arcade;

import java.util.ArrayList;
import java.util.List;

final class LineBreak extends Board {
    static final int PADDLE_ROW = Stage.ROWS - 2;
    static final float PADDLE_WIDTH = 12;
    private static final int FIRST_LINE = 2;
    private static final int LINES = 8;
    private static final int INDENT_STEP = 2;
    private static final int INDENTS = 4;
    private static final int RIGHT_MARGIN = 4;
    private static final int SHORTEST_TOKEN = 2;
    private static final int TOKEN_SPREAD = 6;
    private static final int TOKEN_GAP = 1;
    private static final float PADDLE_SPEED = 160;
    private static final float KEY_STEP = 6;
    private static final float START_SPEED = 28;
    private static final float LEVEL_SPEEDUP = 4;
    private static final float TOP_SPEED = 60;
    private static final float SUBSTEP = 0.5f;
    private static final float LAUNCH_SLANT = 0.5f;
    private static final float WIDEST_SLANT = 0.8f;
    private static final float DEMO_SPREAD = 6;

    record Brick(int row, int left, int width) {
        boolean covers(float column, float line) {
            return line >= row && line < row + 1 && column >= left && column < left + width;
        }
    }

    final List<Brick> wall = new ArrayList<>();
    float paddle;
    float velocityX;
    float velocityY;
    int level;
    private float target;
    private float ballX;
    private float ballY;
    private float demoAim;

    LineBreak(Dice dice, int columns) {
        super(dice, columns);
        reset();
    }

    @Override
    void reset() {
        level = 0;
        demoAim = 0;
        paddle = (columns - PADDLE_WIDTH) / 2;
        target = paddle;
        build();
        serve();
    }

    private void build() {
        wall.clear();
        int right = columns - RIGHT_MARGIN;
        for (int row = FIRST_LINE; row < FIRST_LINE + LINES; row++) {
            int left = dice.below(INDENTS) * INDENT_STEP;
            int width = SHORTEST_TOKEN + dice.below(TOKEN_SPREAD);
            while (left + width <= right) {
                wall.add(new Brick(row, left, width));
                left += width + TOKEN_GAP;
                width = SHORTEST_TOKEN + dice.below(TOKEN_SPREAD);
            }
        }
    }

    float speed() {
        return Math.min(START_SPEED + LEVEL_SPEEDUP * level, TOP_SPEED);
    }

    private void serve() {
        ballX = paddle + PADDLE_WIDTH / 2;
        ballY = PADDLE_ROW - 1;
        launch(dice.below(2) == 0 ? -LAUNCH_SLANT : LAUNCH_SLANT);
    }

    private void launch(float slant) {
        float speed = speed();
        velocityX = speed * slant;
        velocityY = -(float) Math.sqrt(speed * speed - velocityX * velocityX);
    }

    void bounceOffPaddle(float column) {
        float half = PADDLE_WIDTH / 2;
        float slant = (column - paddle - half) / half;
        launch(Math.max(-WIDEST_SLANT, Math.min(WIDEST_SLANT, slant)));
        demoAim = (dice.unit() - 0.5f) * DEMO_SPREAD;
    }

    @Override
    void aim(float column) {
        target = column - PADDLE_WIDTH / 2;
    }

    @Override
    void turn(Heading heading) {
        target = paddle + heading.dx * KEY_STEP;
    }

    private void movePaddle(float seconds) {
        if (play == Play.DEMO) {
            target = ballX - PADDLE_WIDTH / 2 + demoAim;
        }
        target = Math.max(0, Math.min(columns - PADDLE_WIDTH, target));
        float reach = PADDLE_SPEED * seconds;
        paddle += Math.max(-reach, Math.min(reach, target - paddle));
    }

    @Override
    void advance(float seconds) {
        movePaddle(seconds);
        int steps = Math.max(1, (int) Math.ceil(speed() * seconds / SUBSTEP));
        for (int step = 0; step < steps; step++) {
            if (!moveBall(seconds / steps)) {
                lose();
                return;
            }
        }
        if (wall.isEmpty()) {
            level++;
            build();
            serve();
        }
    }

    private boolean moveBall(float seconds) {
        float nextX = ballX + velocityX * seconds;
        float nextY = ballY + velocityY * seconds;
        if (nextX < 0) {
            nextX = -nextX;
            velocityX = Math.abs(velocityX);
        } else if (nextX >= columns) {
            nextX = 2 * columns - nextX - SUBSTEP;
            velocityX = -Math.abs(velocityX);
        }
        if (nextY < 0) {
            nextY = -nextY;
            velocityY = Math.abs(velocityY);
        }
        if (breaks(nextX, nextY)) {
            return true;
        }
        boolean over = nextX >= paddle - SUBSTEP && nextX <= paddle + PADDLE_WIDTH + SUBSTEP;
        if (velocityY > 0 && ballY < PADDLE_ROW && nextY >= PADDLE_ROW && over) {
            bounceOffPaddle(nextX);
            return true;
        }
        ballX = nextX;
        ballY = nextY;
        return nextY < Stage.ROWS;
    }

    private boolean breaks(float column, float row) {
        for (int index = 0; index < wall.size(); index++) {
            Brick brick = wall.get(index);
            if (brick.covers(column, row)) {
                wall.remove(index);
                points++;
                if (brick.covers(column, ballY)) {
                    velocityX = -velocityX;
                } else {
                    velocityY = -velocityY;
                }
                return true;
            }
        }
        return false;
    }

    @Override
    void paint(DotPainter painter) {
        for (Brick brick : wall) {
            for (int offset = 0; offset < brick.width(); offset++) {
                painter.dot(brick.left() + offset, brick.row(), 1, Ink.LIT);
            }
        }
        int left = Math.round(paddle);
        for (int offset = 0; offset < PADDLE_WIDTH; offset++) {
            painter.dot(left + offset, PADDLE_ROW, 1, Ink.PLAYER);
        }
        painter.dot((float) Math.floor(ballX), (float) Math.floor(ballY), 1, Ink.PLAYER);
    }
}
