package dev.getkrad.data.storage;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import android.content.Context;
import android.content.SharedPreferences;
import dev.getkrad.domain.agents.PermissionMode;
import dev.getkrad.domain.arcade.ArcadeGame;
import dev.getkrad.domain.preferences.Preferences;
import dev.getkrad.domain.preferences.TextSize;
import dev.getkrad.domain.preferences.Toggle;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.RuntimeEnvironment;

@RunWith(RobolectricTestRunner.class)
public final class StoredPreferencesTest {
    private final SharedPreferences store =
            RuntimeEnvironment.getApplication().getSharedPreferences("preferences", Context.MODE_PRIVATE);

    @Test
    public void startsWithTheInitialPreferences() {
        assertEquals(Preferences.INITIAL, new StoredPreferences(store).current());
    }

    @Test
    public void theArcadeWaitsToBeTurnedOnInANewInstallation() {
        assertFalse(new StoredPreferences(store).current().has(Toggle.ARCADE));
    }

    @Test
    public void anArcadeKeptOnOrOffStaysThatWay() {
        for (boolean kept : new boolean[] {true, false}) {
            store.edit().clear().putBoolean(Toggle.ARCADE.key, kept).apply();
            StoredPreferences stored = new StoredPreferences(store);
            stored.change(known -> known.withText(TextSize.LARGE));
            assertEquals(kept, new StoredPreferences(store).current().has(Toggle.ARCADE));
        }
    }

    @Test
    public void keepsEveryChoiceForTheNextLaunch() {
        StoredPreferences stored = new StoredPreferences(store);
        for (Toggle toggle : Toggle.values()) {
            stored.change(known -> known.with(toggle, !toggle.initial));
        }
        stored.change(known -> known.withText(TextSize.LARGE).withMode(PermissionMode.PLAN)
                .withGame(ArcadeGame.BUG_HUNT).withProject("https://one.example", "local/2")
                .scoring(ArcadeGame.BUG_HUNT, 40));
        assertEquals(stored.current(), new StoredPreferences(store).current());
        assertEquals(40, new StoredPreferences(store).current().bestOf(ArcadeGame.BUG_HUNT));
    }

    @Test
    public void aLowerScoreNeverReplacesTheBestAndScoresCanBeCleared() {
        StoredPreferences stored = new StoredPreferences(store);
        stored.change(known -> known.scoring(ArcadeGame.BYTE_RUN, 9).scoring(ArcadeGame.BYTE_RUN, 3));
        assertEquals(9, stored.current().bestOf(ArcadeGame.BYTE_RUN));
        stored.change(Preferences::withoutScores);
        assertTrue(new StoredPreferences(store).current().best().isEmpty());
    }

    @Test
    public void unknownKeptValuesFallBackToTheInitialOnes() {
        store.edit().putString("text", "gigantic").putString("mode", "yolo").putString("game", "pong").apply();
        assertEquals(Preferences.INITIAL, new StoredPreferences(store).current());
    }
}
