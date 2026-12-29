package dev.getkrad.domain.arcade;

import java.util.ArrayDeque;
import java.util.Arrays;
import java.util.Deque;
import java.util.List;
import java.util.stream.Collectors;

final class MazeWalls {
    static final int HEIGHT = 11;
    static final Cell START = new Cell(1, HEIGHT - 2);

    final int width;
    private final boolean[] closed = new boolean[Stage.CELL_COUNT];

    MazeWalls(Dice dice, int columns) {
        width = (columns / Stage.CELL_DOTS - 1) / 2 * 2 + 1;
        Arrays.fill(closed, true);
        carve(dice);
        braid(dice);
        open(home());
    }

    Cell home() {
        return new Cell(width / 2, HEIGHT / 2);
    }

    List<Cell> patches() {
        return List.of(
                new Cell(1, 1), new Cell(width - 2, 1), new Cell(width - 2, HEIGHT - 2),
                new Cell(width / 2, HEIGHT - 2));
    }

    private void open(Cell cell) {
        closed[cell.index()] = false;
    }

    private boolean isInside(Cell cell) {
        return cell.x() >= 1 && cell.y() >= 1 && cell.x() < width - 1 && cell.y() < HEIGHT - 1;
    }

    boolean isClosed(Cell cell) {
        return closed[cell.index()];
    }

    boolean isOpen(Cell cell) {
        return isInside(cell) && !isClosed(cell);
    }

    private void carve(Dice dice) {
        open(START);
        Deque<Cell> stack = new ArrayDeque<>(List.of(START));
        while (!stack.isEmpty()) {
            Cell at = stack.getLast();
            Heading heading = dice.any(Heading.ALL.stream().filter(way -> {
                Cell two = at.toward(way).toward(way);
                return isInside(two) && isClosed(two);
            }).collect(Collectors.toList()));
            if (heading == null) {
                stack.removeLast();
                continue;
            }
            Cell middle = at.toward(heading);
            open(middle);
            open(middle.toward(heading));
            stack.addLast(middle.toward(heading));
        }
    }

    private void braid(Dice dice) {
        for (int y = 1; y < HEIGHT - 1; y += 2) {
            for (int x = 1; x < width - 1; x += 2) {
                Cell room = new Cell(x, y);
                if (Heading.ALL.stream().filter(way -> !isClosed(room.toward(way))).count() > 1) {
                    continue;
                }
                Heading heading = dice.any(Heading.ALL.stream().filter(way -> {
                    Cell wall = room.toward(way);
                    return isInside(wall) && isClosed(wall) && isInside(wall.toward(way));
                }).collect(Collectors.toList()));
                if (heading != null) {
                    open(room.toward(heading));
                }
            }
        }
    }
}
