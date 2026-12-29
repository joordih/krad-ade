package dev.getkrad.presentation.inbox;

import dev.getkrad.domain.agents.PermissionMode;
import dev.getkrad.presentation.shell.LinkView;
import java.util.List;

public record RequestScreen(
        Stage stage,
        LinkView link,
        String title,
        String kind,
        List<Fact> facts,
        RequestBody body,
        Actions actions,
        String notice) {
    public enum Stage { NONE, OPEN, GONE }

    public record Fact(String name, String value) {}

    public record Actions(
            boolean canAllow,
            boolean canDeny,
            boolean canAnswer,
            boolean canCorrect,
            List<PermissionMode> modes,
            PermissionMode mode,
            boolean sending,
            String blocked) {
        public Actions {
            modes = List.copyOf(modes);
        }
    }

    public RequestScreen {
        facts = List.copyOf(facts);
    }

    static RequestScreen without(Stage stage, LinkView link, String notice) {
        return new RequestScreen(stage, link, "", "", List.of(), null, null, notice);
    }
}
