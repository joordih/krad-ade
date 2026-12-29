package dev.getkrad.app;

import static org.junit.Assert.assertFalse;

import androidx.compose.ui.test.ActionsKt;
import androidx.compose.ui.test.FiltersKt;
import androidx.compose.ui.test.SemanticsMatcher;
import androidx.compose.ui.test.junit4.AndroidComposeTestRule;
import androidx.compose.ui.test.junit4.v2.AndroidComposeTestRule_androidKt;
import androidx.test.ext.junit.rules.ActivityScenarioRule;
import androidx.test.ext.junit.runners.AndroidJUnit4;
import org.junit.Rule;
import org.junit.Test;
import org.junit.runner.RunWith;

@RunWith(AndroidJUnit4.class)
public final class DeviceSmokeTest {
    private static final long PATIENCE_MILLIS = 90_000;
    private static final String DEMO = "Explore the demo";
    private static final String HOME = "Recent";
    private static final String CHAT = "Fix the unfinished string";

    @Rule
    public final AndroidComposeTestRule<ActivityScenarioRule<MainActivity>, MainActivity> rule =
            AndroidComposeTestRule_androidKt.createAndroidComposeRule(MainActivity.class);

    private boolean shows(SemanticsMatcher matcher) {
        return !rule.onAllNodes(matcher, false).fetchSemanticsNodes(false, null).isEmpty();
    }

    private void press(String text) {
        SemanticsMatcher button = FiltersKt.hasText(text, true, false).and(FiltersKt.hasClickAction());
        rule.waitUntil(PATIENCE_MILLIS, () -> shows(button));
        ActionsKt.performClick(ActionsKt.performScrollTo(rule.onAllNodes(button, false).get(0)));
    }

    private void waitFor(String text) {
        rule.waitUntil(PATIENCE_MILLIS, () -> shows(FiltersKt.hasText(text, true, false)));
    }

    @Test
    public void opensAChatAndSurvivesBeingRecreated() {
        SemanticsMatcher demo = FiltersKt.hasText(DEMO, true, false);
        rule.waitUntil(PATIENCE_MILLIS, () -> shows(demo) || shows(FiltersKt.hasText(HOME, true, false)));
        if (shows(demo)) {
            press(DEMO);
        }
        SemanticsMatcher sessions = FiltersKt.hasContentDescription("Sessions", false, false)
                .and(FiltersKt.hasClickAction());
        rule.waitUntil(PATIENCE_MILLIS, () -> shows(sessions));
        ActionsKt.performClick(rule.onAllNodes(sessions, false).get(0));
        press(CHAT);
        waitFor("stops_at_the_end");
        rule.getActivityRule().getScenario().recreate();
        waitFor("stops_at_the_end");
        assertFalse(shows(FiltersKt.hasText(DEMO, true, false)));
    }
}
