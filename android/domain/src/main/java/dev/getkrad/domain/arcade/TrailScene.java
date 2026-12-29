package dev.getkrad.domain.arcade;

final class TrailScene {
    private static final int PIXELS_PER_CELL = 4;
    private static final int THICKNESS = 3;
    private static final int STRIPE = 4;
    private static final int STRIPE_AT = 3;
    private static final Sprite TOKEN = new Sprite(".##.", "####", "####", ".##.");

    private final TokenTrail trail;
    private final DotPainter painter;

    private TrailScene(TokenTrail trail, DotPainter painter) {
        this.trail = trail;
        this.painter = painter;
    }

    static void paint(TokenTrail trail, DotPainter painter) {
        new TrailScene(trail, painter).paint();
    }

    private void paint() {
        trail.rocks.forEach(rock -> {
            rock.paintBlock(Ink.FAINT, painter);
            rock.paintDiagonal(Ink.LIT, painter);
        });
        if (trail.token != null) {
            TOKEN.paint(trail.token.left(), trail.token.top(), Ink.BRIGHT, painter);
        }
        if (trail.moth != null) {
            trail.moth.paint(painter);
        }
        int done = (int) (trail.progress() * PIXELS_PER_CELL);
        tail(done);
        body();
        head(done);
    }

    private void tail(int done) {
        if (trail.vacated == null) {
            return;
        }
        Cell last = trail.body.get(trail.body.size() - 1);
        Heading way = between(trail.vacated, last);
        for (int step = done; way != null && step < PIXELS_PER_CELL; step++) {
            knob(trail.vacated, way, step, Ink.PLAYER);
        }
    }

    private void body() {
        for (int at = trail.body.size() - 1; at > 0; at--) {
            Ink ink = at % STRIPE == STRIPE_AT ? Ink.BRIGHT : Ink.PLAYER;
            Cell cell = trail.body.get(at);
            Heading way = at + 1 < trail.body.size() ? between(cell, trail.body.get(at + 1)) : null;
            if (way != null) {
                knob(cell, way, 1, ink);
            }
            knob(cell, trail.moved, 0, ink);
        }
    }

    private void head(int done) {
        Heading back = trail.moved.reverse();
        for (int step = PIXELS_PER_CELL - 1; step >= PIXELS_PER_CELL - done; step--) {
            knob(trail.head(), back, step, Ink.PLAYER);
        }
        int behind = PIXELS_PER_CELL - done;
        knob(trail.head(), back, behind, Ink.PLAYER);
        float left = trail.head().left() + back.dx * behind * Stage.PIXEL;
        float top = trail.head().top() + back.dy * behind * Stage.PIXEL;
        boolean upright = trail.moved.dx == 0;
        float far = 2 * Stage.PIXEL;
        eye(left + (upright ? 0 : Stage.PIXEL), top + (upright ? Stage.PIXEL : 0));
        eye(left + (upright ? far : Stage.PIXEL), top + (upright ? Stage.PIXEL : far));
    }

    private void eye(float column, float row) {
        painter.dot(column, row, Stage.PIXEL, Ink.CLEAR);
    }

    private Heading between(Cell from, Cell to) {
        return Heading.ALL.stream().filter(way -> from.toward(way).wrapped(trail.width()).equals(to))
                .findFirst().orElse(null);
    }

    private void knob(Cell cell, Heading way, int pixels, Ink ink) {
        float left = cell.left() + way.dx * pixels * Stage.PIXEL;
        float top = cell.top() + way.dy * pixels * Stage.PIXEL;
        for (int row = 0; row < THICKNESS; row++) {
            for (int column = 0; column < THICKNESS; column++) {
                painter.dot(left + column * Stage.PIXEL, top + row * Stage.PIXEL, Stage.PIXEL, ink);
            }
        }
    }
}
