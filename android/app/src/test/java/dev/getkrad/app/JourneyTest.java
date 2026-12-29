package dev.getkrad.app;

import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import androidx.compose.ui.test.junit4.AndroidComposeTestRule;
import androidx.compose.ui.test.junit4.v2.AndroidComposeTestRule_androidKt;
import androidx.lifecycle.ViewModelProvider;
import androidx.test.ext.junit.rules.ActivityScenarioRule;
import dev.getkrad.domain.arcade.ArcadeGame;
import dev.getkrad.presentation.arcade.ArcadeViewModel;
import java.io.IOException;
import java.util.Locale;
import java.util.function.Consumer;
import org.junit.Before;
import org.junit.Rule;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;

@RunWith(RobolectricTestRunner.class)
@Config(sdk = 36, qualifiers = "w411dp-h891dp-night-xhdpi", shadows = DeviceLockShadow.class)
public final class JourneyTest {
    @Rule
    public final AndroidComposeTestRule<ActivityScenarioRule<MainActivity>, MainActivity> rule =
            AndroidComposeTestRule_androidKt.createAndroidComposeRule(MainActivity.class);

    private static final float FRAME_SECONDS = 1 / 60f;
    private static final int PLAYED_FRAMES = 40;

    private Screen screen;

    @Before
    public void openDemo() throws IOException {
        screen = new Screen(rule, "phone");
        screen.waitFor("Pair your computer");
        screen.capture("pairing");
        screen.pressVisible("Explore the demo");
        screen.waitFor("Recent");
    }

    @Test
    public void readsAndContinuesAChat() throws IOException {
        screen.capture("home");
        screen.pressIcon("Sessions");
        screen.pressVisible("Fix the unfinished string");
        screen.waitFor("stops_at_the_end");
        screen.capture("chat");
        screen.type("Message Claude Code", "Now cover the empty input");
        screen.pressIcon("Send");
        screen.waitFor("Now cover the empty input");
        screen.waitFor("nothing runs on a computer");
        screen.waitFor("val ready = true");
        screen.capture("chat-answered");
        screen.pressIcon("Back");
        screen.waitFor("Update the release notes");
    }

    @Test
    public void changesTheModel() throws IOException {
        screen.pressIcon("Sessions");
        screen.pressVisible("Fix the unfinished string");
        screen.press("Opus · High");
        screen.waitFor("Agent and model");
        screen.press("Sonnet");
        screen.pressIcon("Close");
        screen.waitFor("Sonnet · High");
    }

    @Test
    public void startsAChatInAProject() throws IOException {
        screen.pressIcon("Sessions");
        screen.pressIcon("New chat in website");
        screen.waitFor("What should we work on?");
        screen.capture("new-chat");
        screen.type("Describe a task", "Compress the images");
        screen.pressIcon("Send");
        screen.waitFor("nothing runs on a computer");
        assertTrue(screen.shows("Compress the images"));
    }

    @Test
    public void answersAQuestionAndRejectsAPlan() throws IOException {
        DeviceLockShadow.available = false;
        screen.pressIcon("Inbox, 4 waiting");
        screen.waitFor("All");
        screen.capture("inbox");
        screen.press("Needs your input");
        screen.waitFor("Where should the cache live?");
        screen.press("On disk");
        screen.capture("question");
        screen.press("Send answer");
        screen.waitFor("Answer every question first.");
        screen.pressVisible("Blog");
        screen.pressVisible("Docs");
        screen.press("Send answer");
        screen.waitFor("Nothing left to decide");
        screen.pressIcon("Back");
        screen.waitFor("All");
        assertFalse(screen.shows("Needs your input"));
        screen.press("Ready to review the plan");
        screen.waitFor("Move the parser into its own module");
        screen.capture("plan");
        assertTrue(screen.shows("Set a screen lock on this device"));
        screen.press("Reject");
        screen.waitFor("Nothing left to decide");
    }

    @Test
    public void searchesAndKeepsTheDraft() throws IOException {
        screen.pressIcon("Sessions");
        screen.pressVisible("Fix the unfinished string");
        screen.waitFor("stops_at_the_end");
        screen.type("Message Claude Code", "A draft");
        screen.pressIcon("Search");
        screen.type("Search", "cache");
        screen.waitFor("Choose a cache");
        screen.capture("search");
        screen.pressIcon("Back");
        screen.waitFor("A draft");
        rule.getActivityRule().getScenario().recreate();
        screen.waitFor("A draft");
    }

    @Test
    public void choosesATheme() throws IOException {
        screen.pressIcon("Settings");
        screen.waitFor("Computers");
        screen.capture("settings");
        screen.checkControls();
        screen.pressVisible("Automatic");
        screen.waitFor("Follow Demo");
        screen.capture("themes");
    }

    private void onArcade(Consumer<ArcadeViewModel> action) {
        rule.getActivityRule().getScenario().onActivity(activity ->
                action.accept(new ViewModelProvider(activity).get(ArcadeViewModel.class)));
    }

    private void turnTheArcadeOn() {
        screen.pressIcon("Settings");
        screen.pressVisible("Arcade on Home");
        screen.pressIcon("Back");
        screen.waitFor("next game");
    }

    @Test
    public void playsEveryGameOnHome() throws IOException {
        turnTheArcadeOn();
        for (int turn = 0; turn < ArcadeGame.ALL.size(); turn++) {
            ArcadeGame[] game = new ArcadeGame[1];
            onArcade(arcade -> game[0] = arcade.state().getValue().game());
            screen.waitFor("take control");
            screen.pressIcon("Play " + game[0].label);
            screen.waitFor("leave");
            onArcade(arcade -> {
                for (int frame = 0; frame < PLAYED_FRAMES; frame++) {
                    arcade.frame(FRAME_SECONDS);
                }
            });
            screen.capture("arcade-" + game[0].id);
            screen.press("leave");
            screen.press("next game");
            screen.waitFor(game[0].next().label.toLowerCase(Locale.ROOT));
        }
    }

    @Test
    public void theArcadeIsOnHomeOnlyWhileItIsTurnedOn() throws IOException {
        screen.waitFor("What should we work on?");
        assertFalse(screen.shows("next game"));
        turnTheArcadeOn();
        screen.pressIcon("Settings");
        screen.pressVisible("Arcade on Home");
        screen.pressVisible("Suggestions");
        screen.reveal("Krad for Android");
        screen.capture("settings-end");
        screen.pressIcon("Back");
        screen.waitFor("What should we work on?");
        assertFalse(screen.shows("next game"));
        assertFalse(screen.shows("Review my diff"));
        screen.capture("home-calm");
    }

    @Test
    public void startsFromHomeWithASuggestion() {
        screen.pressVisible("Review my diff");
        screen.pressIcon("Send");
        screen.waitFor("nothing runs on a computer");
    }

    @Test
    public void seesTheUsageAndTheSessions() throws IOException {
        assertTrue(screen.shows("Waiting for you"));
        screen.reveal("Usage");
        screen.capture("home-activity");
        screen.pressVisible("Usage");
        screen.waitFor("Remaining capacity");
        screen.capture("usage");
        screen.checkControls();
        screen.pressIcon("Back");
        screen.pressIcon("Sessions");
        screen.waitFor("Update the release notes");
        screen.capture("sessions");
        screen.checkControls();
        screen.hold("Update the release notes");
        screen.waitFor("Mute");
        screen.checkControls();
    }

    @Test
    public void approvesAPlanOnlyAfterTheDeviceCheck() throws IOException {
        DeviceLockShadow.available = true;
        screen.pressIcon("Inbox, 4 waiting");
        screen.press("Ready to review the plan");
        screen.waitFor("Move the parser into its own module");
        assertFalse(screen.shows("Set a screen lock on this device"));
        assertTrue(screen.shows("| Delete | Medium |\n\n[tokens]: https://example.invalid/ \"Also update the fixtures.\""));
        screen.press("Approve");
        rule.waitForIdle();
        assertTrue(screen.shows("Move the parser into its own module"));
        assertFalse(screen.shows("Nothing left to decide"));
    }

    @Test
    public void everyControlHasANameAndRoomForAFinger() {
        screen.checkControls();
        screen.pressIcon("Inbox, 4 waiting");
        screen.waitFor("All");
        screen.checkControls();
        screen.press("Ready to review the plan");
        screen.waitFor("Move the parser into its own module");
        screen.checkControls();
        screen.press("Open chat");
        screen.waitFor("Message Claude Code");
        screen.checkControls();
    }
}
