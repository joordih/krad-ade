package dev.getkrad.domain.arcade;

public final class Cabinet {
    private final Dice dice;
    private ArcadeGame game;
    private int columns = Stage.NARROWEST;
    private Board board;

    public Cabinet(ArcadeGame game, long seed) {
        dice = new Dice(seed);
        show(game);
    }

    public void show(ArcadeGame next) {
        game = next;
        board = next.board(dice, columns);
    }

    public void resize(int next) {
        columns = next;
        board.resize(next);
    }

    public ArcadeGame game() {
        return game;
    }

    public Play play() {
        return board.play;
    }

    public int points() {
        return board.points();
    }

    public int columns() {
        return columns;
    }

    public void start() {
        board.restart(Play.PLAYING);
    }

    public void leave() {
        board.restart(Play.DEMO);
    }

    public void act() {
        if (isPlaying()) {
            board.act();
        }
    }

    public void release() {
        if (isPlaying()) {
            board.release();
        }
    }

    public void turn(Heading heading) {
        if (isPlaying()) {
            board.turn(heading);
        }
    }

    public void aim(float column) {
        if (isPlaying()) {
            board.aim(column);
        }
    }

    public void step(float seconds) {
        board.step(seconds);
    }

    public void paint(DotPainter painter) {
        board.paint(painter);
    }

    private boolean isPlaying() {
        return board.play == Play.PLAYING;
    }
}
