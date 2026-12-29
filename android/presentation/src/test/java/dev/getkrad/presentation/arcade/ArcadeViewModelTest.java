package dev.getkrad.presentation.arcade;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertTrue;

import androidx.arch.core.executor.testing.InstantTaskExecutorRule;
import dev.getkrad.domain.arcade.ArcadeGame;
import dev.getkrad.domain.arcade.Play;
import dev.getkrad.presentation.FakePreferences;
import dev.getkrad.presentation.support.Threads;
import org.junit.Rule;
import org.junit.Test;

public final class ArcadeViewModelTest {
    private static final float FRAME = 1 / 60f;
    private static final int LONGEST_GAME = 60 * 600;

    @Rule public final InstantTaskExecutorRule instant = new InstantTaskExecutorRule();

    private final FakePreferences preferences = new FakePreferences();

    private ArcadeViewModel open() {
        return new ArcadeViewModel(new Threads(Runnable::run, Runnable::run), preferences);
    }

    private static void playUntilTheCrash(ArcadeViewModel arcade) {
        arcade.start();
        for (int frame = 0; frame < LONGEST_GAME && arcade.state().getValue().play() == Play.PLAYING; frame++) {
            arcade.frame(FRAME);
        }
        assertEquals(Play.CRASHED, arcade.state().getValue().play());
    }

    @Test
    public void keepsTheBestScoreOfAFinishedGame() {
        preferences.change(known -> known.withGame(ArcadeGame.BYTE_RUN));
        ArcadeViewModel arcade = open();
        playUntilTheCrash(arcade);
        int points = arcade.state().getValue().points();
        assertTrue(points > 0);
        assertEquals(points, preferences.current().bestOf(ArcadeGame.BYTE_RUN));
        assertEquals(points, arcade.state().getValue().best());
    }

    @Test
    public void theDemoNeverSetsABestScore() {
        ArcadeViewModel arcade = open();
        for (int frame = 0; frame < LONGEST_GAME; frame++) {
            arcade.frame(FRAME);
        }
        assertTrue(preferences.current().best().isEmpty());
    }

    @Test
    public void remembersTheGameThatWasChosen() {
        ArcadeGame before = open().state().getValue().game();
        open().next();
        assertEquals(before.next(), open().state().getValue().game());
    }
}
