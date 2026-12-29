package dev.getkrad.domain.arcade;

record Sprite(String... lines) {
    private static final char FILLED = '#';

    void paint(float left, float top, Ink ink, DotPainter painter) {
        float column = snapped(left);
        float row = snapped(top);
        for (int y = 0; y < lines.length; y++) {
            String line = lines[y];
            int x = 0;
            while (x < line.length()) {
                if (line.charAt(x) == FILLED) {
                    painter.dot(column + x * Stage.PIXEL, row + y * Stage.PIXEL, Stage.PIXEL, ink);
                }
                x++;
            }
        }
    }

    static float snapped(float position) {
        return (float) Math.floor(position / Stage.PIXEL) * Stage.PIXEL;
    }
}
