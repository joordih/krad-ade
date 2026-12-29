package dev.getkrad.domain.arcade;

import static org.junit.Assert.assertEquals;

import java.math.BigInteger;
import java.util.ArrayDeque;
import java.util.Deque;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import org.junit.Test;

public final class OrbitRouteTest {
    private static final int CRUISE = 5 * Rider.BLOCK / 2;
    private static final int FORESIGHT = 14;

    private static final class Moment {
        private final Rider before;
        private int tried;

        private Moment(Rider before) {
            this.before = before;
        }
    }

    private static boolean prefersHolding(Rider rider) {
        return rider.flies && rider.height + rider.velocity * FORESIGHT < CRUISE;
    }

    private static List<Object> mark(Rider rider) {
        return List.of(rider.x, rider.height, rider.velocity, rider.flies, rider.flipped, rider.airborne,
                rider.held, rider.fresh, rider.used);
    }

    private static BigInteger search() {
        Set<List<Object>> seen = new HashSet<>();
        Deque<Moment> moments = new ArrayDeque<>(List.of(new Moment(new Rider())));
        BigInteger choices = BigInteger.ZERO;
        while (!moments.isEmpty()) {
            Moment moment = moments.getLast();
            int at = moments.size() - 1;
            choices = choices.clearBit(at);
            if (moment.tried == 2) {
                moments.removeLast();
                continue;
            }
            boolean hold = prefersHolding(moment.before) != (moment.tried == 1);
            moment.tried++;
            choices = hold ? choices.setBit(at) : choices;
            Rider rider = moment.before.copy();
            Rider.Fate fate = Rider.Fate.ALIVE;
            for (int tick = 0; tick < OrbitRoute.TICKS_PER_CHOICE && fate == Rider.Fate.ALIVE; tick++) {
                fate = rider.step(hold);
            }
            if (fate == Rider.Fate.FINISHED) {
                return choices;
            }
            if (fate == Rider.Fate.ALIVE && seen.add(mark(rider))) {
                moments.addLast(new Moment(rider));
            }
        }
        throw new AssertionError("the level cannot be beaten");
    }

    @Test
    public void theKeptRouteIsTheOneTheSearchFinds() {
        assertEquals(search().toString(Character.MAX_RADIX), OrbitRoute.HOLDS);
    }
}
