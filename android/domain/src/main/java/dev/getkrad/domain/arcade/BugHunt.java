package dev.getkrad.domain.arcade;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.Deque;
import java.util.List;
import java.util.stream.Collectors;

final class BugHunt extends Board {
    static final float FRIGHT_TIME = 5;
    static final int BUG_POINTS = 10;
    private static final float CARET_PERIOD = 0.13f;
    private static final float BUG_PERIOD = 0.18f;
    private static final float SHORTEST_BUG_PERIOD = 0.1f;
    private static final float LEVEL_SPEEDUP = 0.9f;
    private static final float FRIGHT_SLOWDOWN = 1.6f;
    private static final int BUGS = 3;
    private static final int MOST_BUGS = 4;
    private static final float CHASE_BIAS = 0.55f;
    private static final int PELLET_POINTS = 1;
    private static final int PATCH_POINTS = 5;
    private static final Sprite BUG = new Sprite("#..#", "####", "#..#", "####");
    private static final Sprite CARET_RIGHT = new Sprite(".###", "##..", "##..", ".###");
    private static final Sprite CARET_LEFT = new Sprite("###.", "..##", "..##", "###.");
    private static final Sprite CARET_UP = new Sprite("#..#", "#..#", "####", ".##.");
    private static final Sprite CARET_DOWN = new Sprite(".##.", "####", "#..#", "#..#");

    enum Food { PELLET, PATCH }

    record Bug(Cell cell, Cell was, Heading heading) {
        static Bug at(Cell home) {
            return new Bug(home, home, Heading.UP);
        }
    }

    final Food[] food = new Food[Stage.CELL_COUNT];
    final List<Bug> bugs = new ArrayList<>();
    MazeWalls walls;
    Cell caret;
    Heading wanted;
    float fright;
    int level;
    private Cell caretWas;
    private Heading heading;
    private float caretClock;
    private float bugClock;

    BugHunt(Dice dice, int columns) {
        super(dice, columns);
        reset();
    }

    @Override
    void reset() {
        level = 0;
        setOut();
    }

    private void setOut() {
        walls = new MazeWalls(dice, columns);
        for (int y = 0; y < MazeWalls.HEIGHT; y++) {
            for (int x = 0; x < columns / Stage.CELL_DOTS; x++) {
                Cell cell = new Cell(x, y);
                food[cell.index()] = walls.isOpen(cell) ? Food.PELLET : null;
            }
        }
        walls.patches().stream().filter(walls::isOpen).forEach(patch -> food[patch.index()] = Food.PATCH);
        caret = MazeWalls.START;
        food[caret.index()] = null;
        caretWas = caret;
        heading = null;
        wanted = null;
        bugs.clear();
        while (bugs.size() < Math.min(BUGS + level, MOST_BUGS)) {
            bugs.add(Bug.at(walls.home()));
        }
        fright = 0;
        caretClock = 0;
        bugClock = 0;
    }

    float bugPeriod() {
        float pace = Math.max(BUG_PERIOD * (float) Math.pow(LEVEL_SPEEDUP, level), SHORTEST_BUG_PERIOD);
        return fright > 0 ? pace * FRIGHT_SLOWDOWN : pace;
    }

    @Override
    void turn(Heading next) {
        wanted = next;
    }

    @Override
    void advance(float seconds) {
        Play before = play;
        fright = Math.max(fright - seconds, 0);
        caretClock += seconds;
        bugClock += seconds;
        while (caretClock >= CARET_PERIOD && play == before) {
            caretClock -= CARET_PERIOD;
            moveCaret();
            meetBugs();
        }
        float period = bugPeriod();
        while (bugClock >= period && play == before) {
            bugClock -= period;
            moveBugs();
            meetBugs();
        }
        if (isCleared()) {
            level++;
            setOut();
        }
    }

    private boolean isCleared() {
        for (Food left : food) {
            if (left != null) {
                return false;
            }
        }
        return true;
    }

    void moveCaret() {
        if (play == Play.DEMO) {
            wanted = autopilot();
        }
        if (wanted != null && walls.isOpen(caret.toward(wanted))) {
            heading = wanted;
        }
        caretWas = caret;
        if (heading == null || !walls.isOpen(caret.toward(heading))) {
            return;
        }
        caret = caret.toward(heading);
        Food eaten = food[caret.index()];
        food[caret.index()] = null;
        if (eaten == Food.PELLET) {
            points += PELLET_POINTS;
        } else if (eaten == Food.PATCH) {
            points += PATCH_POINTS;
            fright = FRIGHT_TIME;
        }
    }

    private void moveBugs() {
        bugs.replaceAll(bug -> {
            List<Heading> ways = Heading.ALL.stream()
                    .filter(way -> way != bug.heading().reverse() && walls.isOpen(bug.cell().toward(way)))
                    .collect(Collectors.toList());
            Heading next = choose(bug, ways);
            Cell target = bug.cell().toward(next);
            return walls.isOpen(target) ? new Bug(target, bug.cell(), next) : bug;
        });
    }

    private Heading choose(Bug bug, List<Heading> ways) {
        if (ways.isEmpty()) {
            return bug.heading().reverse();
        }
        Comparator<Heading> nearest = Comparator.comparingInt(way -> bug.cell().toward(way).distance(caret));
        if (fright > 0) {
            return ways.stream().max(nearest).orElseThrow();
        }
        return dice.unit() < CHASE_BIAS ? ways.stream().min(nearest).orElseThrow() : dice.any(ways);
    }

    private boolean meets(Bug bug) {
        return bug.cell().equals(caret) || bug.cell().equals(caretWas) && bug.was().equals(caret);
    }

    void meetBugs() {
        if (bugs.stream().noneMatch(this::meets)) {
            return;
        }
        if (fright <= 0) {
            lose();
            return;
        }
        bugs.replaceAll(bug -> {
            if (!meets(bug)) {
                return bug;
            }
            points += BUG_POINTS;
            return Bug.at(walls.home());
        });
    }

    private boolean[] seenByBugs() {
        boolean[] danger = new boolean[Stage.CELL_COUNT];
        if (fright <= 0) {
            for (Bug bug : bugs) {
                danger[bug.cell().index()] = true;
                Heading.ALL.forEach(way -> danger[bug.cell().toward(way).index()] = true);
            }
        }
        return danger;
    }

    private Heading autopilot() {
        boolean[] seen = seenByBugs();
        Heading[] first = new Heading[Stage.CELL_COUNT];
        Deque<Cell> queue = new ArrayDeque<>(List.of(caret));
        seen[caret.index()] = true;
        while (!queue.isEmpty()) {
            Cell at = queue.removeFirst();
            if (food[at.index()] != null) {
                return first[at.index()];
            }
            for (Heading way : Heading.ALL) {
                Cell next = at.toward(way);
                if (walls.isOpen(next) && !seen[next.index()]) {
                    seen[next.index()] = true;
                    first[next.index()] = first[at.index()] == null ? way : first[at.index()];
                    queue.addLast(next);
                }
            }
        }
        return Heading.ALL.stream().filter(way -> walls.isOpen(caret.toward(way)))
                .max(Comparator.comparingInt(way -> nearestBug(caret.toward(way)))).orElse(null);
    }

    private int nearestBug(Cell cell) {
        return bugs.stream().mapToInt(bug -> bug.cell().distance(cell)).min().orElse(0);
    }

    @Override
    void paint(DotPainter painter) {
        float shift = walls.width < columns / Stage.CELL_DOTS ? 1 : 0;
        DotPainter centred = (column, row, size, ink) -> painter.dot(column + shift, row, size, ink);
        for (int y = 0; y < MazeWalls.HEIGHT; y++) {
            for (int x = 0; x < walls.width; x++) {
                paintCell(new Cell(x, y), centred);
            }
        }
        Ink ink = fright > 0 ? Ink.FAINT : Ink.BRIGHT;
        bugs.forEach(bug -> BUG.paint(bug.cell().left(), bug.cell().top(), ink, centred));
        caretSprite().paint(caret.left(), caret.top(), Ink.PLAYER, centred);
    }

    private void paintCell(Cell cell, DotPainter painter) {
        if (walls.isClosed(cell)) {
            cell.paintBlock(Ink.FAINT, painter);
        } else if (food[cell.index()] == Food.PELLET) {
            cell.paintSpeck(Ink.LIT, painter);
        } else if (food[cell.index()] == Food.PATCH) {
            cell.paintDiagonal(Ink.LIT, painter);
        }
    }

    private Sprite caretSprite() {
        if (heading == null) {
            return CARET_RIGHT;
        }
        return switch (heading) {
            case UP -> CARET_UP;
            case DOWN -> CARET_DOWN;
            case LEFT -> CARET_LEFT;
            case RIGHT -> CARET_RIGHT;
        };
    }
}
