package dev.getkrad.app;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;

import androidx.compose.ui.test.junit4.AndroidComposeTestRule;
import androidx.compose.ui.test.junit4.v2.AndroidComposeTestRule_androidKt;
import androidx.lifecycle.ViewModelProvider;
import androidx.test.ext.junit.rules.ActivityScenarioRule;
import com.fasterxml.jackson.databind.node.ObjectNode;
import dev.getkrad.presentation.shell.ShellViewModel;
import dev.getkrad.presentation.themes.ThemeRow;
import dev.getkrad.presentation.themes.ThemesState;
import dev.getkrad.presentation.themes.ThemesViewModel;
import dev.getkrad.protocol.json.JsonCodec;
import java.io.IOException;
import java.io.InputStream;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Consumer;
import org.junit.Before;
import org.junit.Rule;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.annotation.Config;

@RunWith(RobolectricTestRunner.class)
@Config(sdk = 36, qualifiers = "w411dp-h891dp-mdpi")
public final class AppearanceTest {
    private static final long PATIENCE_MILLIS = 15_000;
    private static final int SHIPPED = 28;
    private static final float LARGE_TEXT = 2f;

    @Rule
    public final AndroidComposeTestRule<ActivityScenarioRule<MainActivity>, MainActivity> rule =
            AndroidComposeTestRule_androidKt.createAndroidComposeRule(MainActivity.class);

    private Screen screen;

    @Before
    public void openAChat() {
        screen = new Screen(rule, "themes");
        screen.pressVisible("Explore the demo");
        screen.waitFor("Recent");
        screen.pressIcon("Sessions");
        screen.pressVisible("Fix the unfinished string");
        screen.waitFor("stops_at_the_end");
    }

    @Test
    public void paintsEveryTheme() throws IOException {
        List<ThemeRow> rows = new ArrayList<>();
        rule.getActivityRule().getScenario().onActivity(activity -> {
            ThemesState state = new ViewModelProvider(activity).get(ThemesViewModel.class).state().getValue();
            state.groups().forEach(group -> rows.addAll(group.themes()));
        });
        assertEquals(SHIPPED, rows.size());
        for (ThemeRow row : rows) {
            rule.getActivityRule().getScenario().onActivity(activity -> {
                ViewModelProvider models = new ViewModelProvider(activity);
                models.get(ThemesViewModel.class).choose(row.key());
            });
            rule.waitForIdle();
            rule.getActivityRule().getScenario().onActivity(activity -> assertEquals(row.palette(),
                    new ViewModelProvider(activity).get(ShellViewModel.class).palette().getValue()));
            screen.capture(row.key().id());
        }
    }

    private void onThemes(Consumer<ThemesViewModel> action) {
        rule.getActivityRule().getScenario().onActivity(activity ->
                action.accept(new ViewModelProvider(activity).get(ThemesViewModel.class)));
    }

    private String themeFile() throws IOException {
        JsonCodec codec = new JsonCodec();
        try (InputStream input = RuntimeEnvironment.getApplication().getAssets().open("themes.json")) {
            ObjectNode theme = (ObjectNode) codec.tree(input.readAllBytes()).path("themes").path(0);
            return theme.put("id", "mine").put("name", "My own theme").toString();
        }
    }

    @Test
    public void previewsAThemeFileBeforeAddingIt() throws IOException {
        screen.pressIcon("Back");
        screen.pressIcon("Settings");
        screen.pressVisible("Automatic");
        screen.waitFor("Follow Demo");
        onThemes(themes -> themes.preview("{\"id\": 3}"));
        String[] refusal = new String[1];
        rule.waitUntil(PATIENCE_MILLIS, () -> {
            onThemes(themes -> refusal[0] = themes.state().getValue().notice());
            return refusal[0] != null;
        });
        screen.waitFor(refusal[0]);
        screen.capture("import-refused");
        assertFalse(screen.shows("Import and use"));
        String file = themeFile();
        onThemes(themes -> themes.preview(file));
        screen.waitFor("Import My own theme");
        screen.press("Import and use");
        rule.waitUntil(PATIENCE_MILLIS, () -> {
            boolean[] kept = new boolean[1];
            onThemes(themes -> kept[0] = themes.state().getValue().groups().stream()
                    .flatMap(group -> group.themes().stream()).anyMatch(row -> row.key().id().equals("mine")));
            return kept[0];
        });
        screen.capture("imported");
    }

    @Test
    public void keepsTheControlsWithLargeText() throws IOException {
        RuntimeEnvironment.setFontScale(LARGE_TEXT);
        rule.getActivityRule().getScenario().recreate();
        screen.waitFor("Opus · High");
        screen.capture("large-text");
        screen.type("Message Claude Code", "One\nTwo\nThree\nFour\nFive\nSix\nSeven\nEight");
        screen.pressIcon("Send");
        screen.pressIcon("Stop the agent");
    }
}
