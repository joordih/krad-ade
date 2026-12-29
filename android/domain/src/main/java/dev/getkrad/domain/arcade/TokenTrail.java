package dev.getkrad.domain.arcade;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.Deque;
import java.util.List;
import java.util.stream.Collectors;

final class TokenTrail extends Board {
    private static final int START_LENGTH = 4;
    private static final int START_ROW = Stage.CELLS_Y / 2;
    private static final float START_PERIOD = 0.12f;
    private static final float SHORTEST_PERIOD = 0.055f;
    private static final float SPEEDUP = 0.985f;
    private static final int GROWTH = 2;
    private static final int QUEUED_TURNS = 2;
    private static final int TOKENS_PER_MOTH = 5;
    private static final int MOTH_POINTS = 5;
    private static final int TOKENS_PER_ROCK = 6;
    private static final int ROCK_LENGTH = 3;
    private static final int MOST_ROCKS = 24;
    private static final int ROCK_CLEARANCE = 10;

    final List<Cell> body = new ArrayList<>();
    final Deque<Heading> turns = new ArrayDeque<>();
    final List<Cell> rocks = new ArrayList<>();
    Heading heading;
    Heading moved;
    Cell token;
    Moth moth;
    Cell vacated;
    int eaten;
    private int growing;
    private float clock;

    TokenTrail(Dice dice, int columns) {
        super(dice, columns);
        reset();
    }

    @Override
    void reset() {
        body.clear();
        for (int x = START_LENGTH; x > 0; x--) {
            body.add(new Cell(x, START_ROW));
        }
        turns.clear();
        rocks.clear();
        heading = Heading.RIGHT;
        moved = Heading.RIGHT;
        moth = null;
        vacated = null;
        eaten = 0;
        growing = 0;
        clock = 0;
        placeToken();
    }

    int width() {
        return columns / Stage.CELL_DOTS;
    }

    Cell head() {
        return body.get(0);
    }

    float period() {
        return Math.max(START_PERIOD * (float) Math.pow(SPEEDUP, eaten), SHORTEST_PERIOD);
    }

    float progress() {
        return play == Play.CRASHED ? 1 : Math.min(clock / period(), 1);
    }

    private boolean[] blocked(boolean keepsTail) {
        boolean[] blocked = new boolean[Stage.CELL_COUNT];
        body.subList(0, keepsTail ? body.size() : body.size() - 1).forEach(cell -> blocked[cell.index()] = true);
        rocks.forEach(cell -> blocked[cell.index()] = true);
        return blocked;
    }

    private boolean[] taken() {
        boolean[] taken = blocked(true);
        if (moth != null) {
            taken[moth.cell.index()] = true;
        }
        if (token != null) {
            taken[token.index()] = true;
        }
        return taken;
    }

    private List<Cell> free(boolean[] taken) {
        List<Cell> free = new ArrayList<>();
        for (int y = 0; y < Stage.CELLS_Y; y++) {
            for (int x = 0; x < width(); x++) {
                Cell cell = new Cell(x, y);
                if (!taken[cell.index()]) {
                    free.add(cell);
                }
            }
        }
        return free;
    }

    private void placeToken() {
        token = null;
        token = dice.any(free(taken()));
    }

    private void placeRock() {
        if (rocks.size() >= MOST_ROCKS) {
            return;
        }
        boolean[] taken = taken();
        Cell spot = dice.any(free(taken).stream()
                .filter(cell -> cell.distance(head()) > ROCK_CLEARANCE && hasRoom(cell, taken))
                .collect(Collectors.toList()));
        for (int along = 0; spot != null && along < ROCK_LENGTH; along++) {
            rocks.add(new Cell(spot.x() + along, spot.y()));
        }
    }

    private boolean hasRoom(Cell spot, boolean[] taken) {
        if (spot.x() < 1 || spot.y() < 1 || spot.x() + ROCK_LENGTH >= width() || spot.y() + 1 >= Stage.CELLS_Y) {
            return false;
        }
        for (int x = spot.x() - 1; x <= spot.x() + ROCK_LENGTH; x++) {
            for (int y = spot.y() - 1; y <= spot.y() + 1; y++) {
                if (taken[new Cell(x, y).index()]) {
                    return false;
                }
            }
        }
        return true;
    }

    @Override
    void turn(Heading next) {
        Heading last = turns.isEmpty() ? heading : turns.getLast();
        if (next != last && next != last.reverse() && turns.size() < QUEUED_TURNS) {
            turns.addLast(next);
        }
    }

    @Override
    void advance(float seconds) {
        flutter(seconds);
        clock += seconds;
        Play before = play;
        while (clock >= period() && play == before) {
            clock -= period();
            move();
        }
    }

    private void flutter(float seconds) {
        if (moth == null) {
            return;
        }
        if (moth.flutters(seconds)) {
            boolean[] taken = taken();
            moth.hopTo(Heading.ALL.stream().map(way -> moth.cell.toward(way).wrapped(width()))
                    .filter(cell -> !taken[cell.index()]).collect(Collectors.toList()), dice);
        }
        if (moth.isGone()) {
            moth = null;
        }
    }

    private void move() {
        if (play == Play.DEMO) {
            heading = autopilot();
        } else if (!turns.isEmpty()) {
            heading = turns.removeFirst();
        }
        Cell next = head().toward(heading).wrapped(width());
        if (blocked(growing > 0)[next.index()]) {
            lose();
            return;
        }
        moved = heading;
        body.add(0, next);
        eat();
        if (growing > 0) {
            growing--;
            vacated = null;
        } else {
            vacated = body.remove(body.size() - 1);
        }
        if (token == null) {
            int kept = points;
            restart(play);
            points = kept;
        }
    }

    private void eat() {
        if (moth != null && moth.cell.equals(head())) {
            moth = null;
            points += MOTH_POINTS;
            growing += GROWTH;
        }
        if (!head().equals(token)) {
            return;
        }
        points++;
        eaten++;
        growing += GROWTH;
        placeToken();
        if (eaten % TOKENS_PER_ROCK == 0) {
            placeRock();
        }
        if (moth == null && eaten % TOKENS_PER_MOTH == 0) {
            Cell cell = dice.any(free(taken()));
            moth = cell == null ? null : new Moth(cell);
        }
    }

    private Heading autopilot() {
        boolean[] blocked = blocked(growing > 0);
        Heading path = pathToToken(blocked);
        if (path != null && roomAfter(path, blocked) > body.size()) {
            return path;
        }
        return Heading.ALL.stream().filter(way -> way != heading.reverse())
                .max(Comparator.comparingInt(way -> roomAfter(way, blocked))).orElse(heading);
    }

    private int roomAfter(Heading way, boolean[] blocked) {
        Cell start = head().toward(way).wrapped(width());
        if (blocked[start.index()]) {
            return 0;
        }
        boolean[] seen = blocked.clone();
        Deque<Cell> queue = new ArrayDeque<>(List.of(start));
        seen[start.index()] = true;
        int room = 0;
        while (!queue.isEmpty()) {
            Cell at = queue.removeFirst();
            room++;
            for (Heading step : Heading.ALL) {
                Cell next = at.toward(step).wrapped(width());
                if (!seen[next.index()]) {
                    seen[next.index()] = true;
                    queue.addLast(next);
                }
            }
        }
        return room;
    }

    private Heading pathToToken(boolean[] blocked) {
        boolean[] seen = blocked.clone();
        Heading[] first = new Heading[Stage.CELL_COUNT];
        Deque<Cell> queue = new ArrayDeque<>(List.of(head()));
        seen[head().index()] = true;
        while (!queue.isEmpty()) {
            Cell at = queue.removeFirst();
            if (at.equals(token)) {
                return first[at.index()];
            }
            for (Heading step : Heading.ALL) {
                Cell next = at.toward(step).wrapped(width());
                if (!seen[next.index()]) {
                    seen[next.index()] = true;
                    first[next.index()] = first[at.index()] == null ? step : first[at.index()];
                    queue.addLast(next);
                }
            }
        }
        return null;
    }

    @Override
    void paint(DotPainter painter) {
        TrailScene.paint(this, painter);
    }
}
