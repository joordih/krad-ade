package dev.getkrad.presentation.arcade;

import dev.getkrad.domain.arcade.ArcadeGame;
import dev.getkrad.domain.arcade.Play;
import java.util.Locale;

public record ArcadeState(ArcadeGame game, Play play, int points, int best) {
    private static final String SCORE = "%05d";

    public String score() {
        return String.format(Locale.ROOT, SCORE, points);
    }

    public String record() {
        return "best " + String.format(Locale.ROOT, SCORE, best);
    }

    public boolean isPlaying() {
        return play == Play.PLAYING;
    }
}
