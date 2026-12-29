package dev.getkrad.domain.arcade;

final class OrbitFlip extends Board {
    static final int LAP_POINTS = 100;
    private static final int TAP_TICKS = 14;

    Rider rider;
    int laps;
    private int tick;
    private float clock;
    private boolean pressed;
    private int tap;

    OrbitFlip(Dice dice, int columns) {
        super(dice, columns);
        reset();
    }

    @Override
    void reset() {
        laps = 0;
        clock = 0;
        pressed = false;
        tap = 0;
        begin();
    }

    private void begin() {
        rider = new Rider();
        tick = 0;
    }

    @Override
    void resize(int next) {
        columns = next;
    }

    @Override
    int points() {
        return laps * LAP_POINTS + percent();
    }

    int percent() {
        return (int) Math.min(100L * rider.x / ((long) OrbitLevel.length() * Rider.BLOCK), 100);
    }

    @Override
    void act() {
        if (!pressed) {
            pressed = true;
            tap = TAP_TICKS;
        }
    }

    @Override
    void turn(Heading heading) {
        if (heading == Heading.UP) {
            act();
        }
    }

    @Override
    void release() {
        pressed = false;
    }

    @Override
    void advance(float seconds) {
        clock += seconds * Rider.TICKS_PER_SECOND;
        while (clock >= 1 && play != Play.CRASHED) {
            clock--;
            tick();
        }
    }

    void tick() {
        Rider.Fate fate = rider.step(play == Play.DEMO ? OrbitRoute.holds(tick) : pressed || tap > 0);
        tick++;
        tap = Math.max(tap - 1, 0);
        if (fate == Rider.Fate.CRASHED) {
            lose();
        } else if (fate == Rider.Fate.FINISHED) {
            laps++;
            begin();
        }
    }

    @Override
    void paint(DotPainter painter) {
        OrbitScene.paint(this, painter);
    }
}
