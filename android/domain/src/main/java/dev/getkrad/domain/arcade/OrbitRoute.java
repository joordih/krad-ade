package dev.getkrad.domain.arcade;

import java.math.BigInteger;

final class OrbitRoute {
    static final int TICKS_PER_CHOICE = 5;
    static final String HOLDS =
            "65r3eyl64xp393y91t531tbj6jg3gmr3cahicdux2cwnv5lv911z8w41f269uqwgfdh9gbqdx172jj7qfwr1z7800u"
                    + "7qn11za7bzysyjw8whxehg4ky1f3nkk2lzayn67ypg2jg1gzfv8crpzacp8gyiigdpbhhw7cobec5c";

    private static final BigInteger CHOICES = new BigInteger(HOLDS, Character.MAX_RADIX);

    private OrbitRoute() {}

    static boolean holds(int tick) {
        return CHOICES.testBit(tick / TICKS_PER_CHOICE);
    }
}
