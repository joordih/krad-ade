package dev.getkrad.domain.arcade;

import java.util.List;
import java.util.Random;

final class Dice {
    private final Random random;

    Dice(long seed) {
        random = new Random(seed);
    }

    float unit() {
        return random.nextFloat();
    }

    int below(int count) {
        return random.nextInt(Math.max(count, 1));
    }

    <T> T any(List<T> options) {
        return options.isEmpty() ? null : options.get(below(options.size()));
    }
}
