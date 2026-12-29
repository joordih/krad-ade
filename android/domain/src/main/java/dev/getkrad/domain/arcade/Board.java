package dev.getkrad.domain.arcade;

abstract class Board {
    final Dice dice;
    Play play = Play.DEMO;
    int points;
    int columns;

    Board(Dice dice, int columns) {
        this.dice = dice;
        this.columns = columns;
    }

    abstract void reset();

    abstract void advance(float seconds);

    abstract void paint(DotPainter painter);

    void act() {}

    void release() {}

    void turn(Heading heading) {}

    void aim(float column) {}

    int points() {
        return points;
    }

    final void restart(Play next) {
        points = 0;
        reset();
        play = next;
    }

    final void step(float seconds) {
        if (play != Play.CRASHED) {
            advance(Math.min(seconds, Stage.LONGEST_STEP));
        }
    }

    final void lose() {
        if (play == Play.DEMO) {
            restart(Play.DEMO);
        } else {
            play = Play.CRASHED;
        }
    }

    void resize(int next) {
        if (columns != next) {
            columns = next;
            restart(play);
        }
    }
}
