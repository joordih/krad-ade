package dev.getkrad.domain.inbox;

import java.util.Set;

final class PlanText {
    private static final int HANGUL_CHOSEONG_FILLER = 0x115F;
    private static final int HANGUL_JUNGSEONG_FILLER = 0x1160;
    private static final int HANGUL_FILLER = 0x3164;
    private static final int HALFWIDTH_HANGUL_FILLER = 0xFFA0;
    private static final int BRAILLE_BLANK = 0x2800;
    private static final Set<Integer> BLANK_SYMBOLS = Set.of(
            HANGUL_CHOSEONG_FILLER, HANGUL_JUNGSEONG_FILLER, HANGUL_FILLER, HALFWIDTH_HANGUL_FILLER, BRAILLE_BLANK);

    private static final int ZERO_WIDTH_NON_JOINER = 0x200C;
    private static final int ZERO_WIDTH_JOINER = 0x200D;
    private static final int LEFT_TO_RIGHT_MARK = 0x200E;
    private static final int RIGHT_TO_LEFT_MARK = 0x200F;
    private static final Set<Integer> PLAIN_WRITING = Set.of(
            (int) '\n', (int) '\r', (int) '\t',
            ZERO_WIDTH_NON_JOINER, ZERO_WIDTH_JOINER, LEFT_TO_RIGHT_MARK, RIGHT_TO_LEFT_MARK);

    private PlanText() {}

    static boolean isEmpty(String text) {
        return text.codePoints().noneMatch(PlanText::isVisible);
    }

    static boolean hidesText(String text) {
        return text.codePoints().anyMatch(letter -> isInvisible(letter) && !PLAIN_WRITING.contains(letter));
    }

    private static boolean isInvisible(int letter) {
        int type = Character.getType(letter);
        return type == Character.FORMAT || type == Character.CONTROL;
    }

    private static boolean isVisible(int letter) {
        return !isInvisible(letter)
                && !Character.isSpaceChar(letter)
                && Character.getType(letter) != Character.NON_SPACING_MARK
                && !BLANK_SYMBOLS.contains(letter);
    }
}
