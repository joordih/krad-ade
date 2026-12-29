package dev.getkrad.app;

import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.view.View;
import androidx.compose.ui.layout.LayoutInfo;
import androidx.compose.ui.semantics.SemanticsActions;
import androidx.compose.ui.semantics.SemanticsConfigurationKt;
import androidx.compose.ui.semantics.SemanticsNode;
import androidx.compose.ui.semantics.SemanticsProperties;
import androidx.compose.ui.test.ActionsKt;
import androidx.compose.ui.test.FiltersKt;
import androidx.compose.ui.test.SemanticsMatcher;
import androidx.compose.ui.test.SemanticsNodeInteraction;
import androidx.compose.ui.test.TextActionsKt;
import androidx.compose.ui.test.junit4.AndroidComposeTestRule;
import androidx.compose.ui.text.AnnotatedString;
import androidx.test.ext.junit.rules.ActivityScenarioRule;
import java.io.File;
import java.io.IOException;
import java.io.OutputStream;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.List;

final class Screen {
    private static final long PATIENCE_MILLIS = 15_000;
    private static final float FINGER = 48;
    private static final int LOSSLESS = 100;

    private final AndroidComposeTestRule<ActivityScenarioRule<MainActivity>, MainActivity> rule;
    private final String folder;

    Screen(AndroidComposeTestRule<ActivityScenarioRule<MainActivity>, MainActivity> rule, String folder) {
        this.rule = rule;
        this.folder = folder;
    }

    private static SemanticsMatcher text(String text) {
        return FiltersKt.hasText(text, true, false);
    }

    private static SemanticsMatcher described(String text) {
        return FiltersKt.hasContentDescription(text, false, false);
    }

    boolean shows(String text) {
        return !rule.onAllNodes(text(text), false).fetchSemanticsNodes(false, null).isEmpty();
    }

    void waitFor(String text) {
        rule.waitUntil(PATIENCE_MILLIS, () -> shows(text));
    }

    void waitUntilGone(String text) {
        rule.waitUntil(PATIENCE_MILLIS, () -> !shows(text));
    }

    private SemanticsNodeInteraction button(SemanticsMatcher matcher) {
        rule.waitUntil(PATIENCE_MILLIS, () -> !rule.onAllNodes(matcher.and(FiltersKt.hasClickAction()), false)
                .fetchSemanticsNodes(false, null).isEmpty());
        return rule.onAllNodes(matcher.and(FiltersKt.hasClickAction()), false).get(0);
    }

    void press(String text) {
        ActionsKt.performClick(button(text(text)));
    }

    void pressVisible(String text) {
        ActionsKt.performClick(ActionsKt.performScrollTo(button(text(text))));
    }

    void pressExactly(String text) {
        ActionsKt.performClick(ActionsKt.performScrollTo(button(FiltersKt.hasText(text, false, false))));
    }

    void pressIcon(String description) {
        ActionsKt.performClick(button(described(description)));
    }

    void reveal(String text) {
        ActionsKt.performScrollTo(rule.onAllNodes(text(text), false).get(0));
    }

    void hold(String text) {
        SemanticsNodeInteraction row = ActionsKt.performScrollTo(button(text(text)));
        ActionsKt.performSemanticsAction(row, SemanticsActions.INSTANCE.getOnLongClick());
    }

    void type(String field, String text) {
        TextActionsKt.performTextReplacement(
                rule.onNode(described(field).and(FiltersKt.hasSetTextAction()), false), text);
    }

    void checkControls() {
        rule.waitForIdle();
        float density = rule.getDensity().getDensity();
        for (SemanticsNode node : rule.onAllNodes(FiltersKt.hasClickAction(), false)
                .fetchSemanticsNodes(false, null)) {
            String label = String.join(" ", labels(node));
            assertFalse("a control has no name at " + node.getBoundsInRoot(), label.isBlank());
            LayoutInfo layout = node.getLayoutInfo();
            assertTrue(label + " is too narrow", layout.getWidth() >= FINGER * density - 1);
            assertTrue(label + " is too short", layout.getHeight() >= FINGER * density - 1);
        }
    }

    private static List<String> labels(SemanticsNode node) {
        List<String> labels = new ArrayList<>();
        List<String> described = SemanticsConfigurationKt.getOrNull(
                node.getConfig(), SemanticsProperties.INSTANCE.getContentDescription());
        if (described != null) {
            labels.addAll(described);
        }
        List<AnnotatedString> written = SemanticsConfigurationKt.getOrNull(
                node.getConfig(), SemanticsProperties.INSTANCE.getText());
        if (written != null) {
            written.forEach(text -> labels.add(text.getText()));
        }
        return labels;
    }

    void capture(String name) throws IOException {
        rule.waitForIdle();
        Bitmap[] taken = new Bitmap[1];
        rule.getActivityRule().getScenario().onActivity(activity -> {
            View root = activity.getWindow().getDecorView();
            taken[0] = Bitmap.createBitmap(root.getWidth(), root.getHeight(), Bitmap.Config.ARGB_8888);
            root.draw(new Canvas(taken[0]));
        });
        File target = new File(System.getProperty("krad.screenshots"), folder + "/" + name + ".png");
        Files.createDirectories(target.getParentFile().toPath());
        try (OutputStream output = Files.newOutputStream(target.toPath())) {
            taken[0].compress(Bitmap.CompressFormat.PNG, LOSSLESS, output);
        }
    }

    AndroidComposeTestRule<ActivityScenarioRule<MainActivity>, MainActivity> rule() {
        return rule;
    }
}
