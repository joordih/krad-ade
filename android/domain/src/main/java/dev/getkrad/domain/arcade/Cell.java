package dev.getkrad.domain.arcade;

record Cell(int x, int y) {
    private static final int ALL_CORNERS = 0b1111;
    private static final int DIAGONAL = 0b1001;
    private static final int SPECK = 0b0001;
    private static final int CORNERS = 4;
    private static final int WIDTH = Stage.WIDEST / Stage.CELL_DOTS;

    Cell toward(Heading heading) {
        return new Cell(x + heading.dx, y + heading.dy);
    }

    Cell wrapped(int width) {
        return new Cell(Math.floorMod(x, width), Math.floorMod(y, Stage.CELLS_Y));
    }

    int index() {
        return y * WIDTH + x;
    }

    int distance(Cell other) {
        return Math.abs(x - other.x) + Math.abs(y - other.y);
    }

    float left() {
        return x * Stage.CELL_DOTS;
    }

    float top() {
        return y * Stage.CELL_DOTS;
    }

    void paintBlock(Ink ink, DotPainter painter) {
        paint(ALL_CORNERS, ink, painter);
    }

    void paintDiagonal(Ink ink, DotPainter painter) {
        paint(DIAGONAL, ink, painter);
    }

    void paintSpeck(Ink ink, DotPainter painter) {
        paint(SPECK, ink, painter);
    }

    private void paint(int corners, Ink ink, DotPainter painter) {
        for (int corner = 0; corner < CORNERS; corner++) {
            if ((corners & 1 << corner) != 0) {
                painter.dot(left() + corner % Stage.CELL_DOTS, top() + corner / Stage.CELL_DOTS, 1, ink);
            }
        }
    }
}
