package dev.getkrad.app;

import static org.junit.Assert.assertTrue;

import androidx.compose.ui.test.junit4.AndroidComposeTestRule;
import androidx.compose.ui.test.junit4.v2.AndroidComposeTestRule_androidKt;
import androidx.test.ext.junit.rules.ActivityScenarioRule;
import java.io.IOException;
import org.junit.Before;
import org.junit.Rule;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.annotation.Config;

@RunWith(RobolectricTestRunner.class)
@Config(sdk = 31, qualifiers = "w1280dp-h800dp-notnight-mdpi")
public final class LayoutTest {
    @Rule
    public final AndroidComposeTestRule<ActivityScenarioRule<MainActivity>, MainActivity> rule =
            AndroidComposeTestRule_androidKt.createAndroidComposeRule(MainActivity.class);

    private Screen screen;

    @Before
    public void openDemo() {
        screen = new Screen(rule, "tablet");
        screen.pressVisible("Explore the demo");
        screen.waitFor("Recent");
    }

    @Test
    public void showsTheListBesideTheChat() throws IOException {
        screen.capture("home");
        screen.pressIcon("Sessions");
        screen.pressVisible("Fix the unfinished string");
        screen.waitFor("stops_at_the_end");
        assertTrue(screen.shows("Update the release notes"));
        screen.capture("sessions");
        screen.pressIcon("Inbox, 4 waiting");
        screen.press("Ready to review the plan");
        screen.waitFor("Move the parser into its own module");
        assertTrue(screen.shows("Mark seen"));
        screen.capture("inbox");
        screen.pressIcon("Search");
        screen.type("Search", "cache");
        screen.press("Choose a cache");
        screen.waitFor("Two choices depend on you");
        assertTrue(screen.shows("Messages are not searched"));
        screen.capture("search");
    }

    @Test
    public void changingTheWidthKeepsTheChatAndTheDraft() {
        screen.pressIcon("Sessions");
        screen.pressVisible("Fix the unfinished string");
        screen.waitFor("stops_at_the_end");
        screen.type("Message Claude Code", "Half a thought");
        RuntimeEnvironment.setQualifiers("w411dp-h891dp-mdpi");
        rule.getActivityRule().getScenario().recreate();
        screen.waitFor("Half a thought");
        assertTrue(screen.shows("stops_at_the_end"));
        assertTrue(!screen.shows("Update the release notes"));
    }
}
