package dev.getkrad.domain.preferences;

import dev.getkrad.domain.agents.PermissionMode;
import dev.getkrad.domain.arcade.ArcadeGame;
import java.util.Arrays;
import java.util.EnumMap;
import java.util.EnumSet;
import java.util.HashMap;
import java.util.Map;
import java.util.Optional;
import java.util.Set;

public record Preferences(
        Set<Toggle> on, TextSize text, PermissionMode mode, ArcadeGame game, Map<String, String> projects,
        Map<ArcadeGame, Integer> best) {

    public static final Preferences INITIAL = new Preferences(
            initialToggles(), TextSize.NORMAL, null, ArcadeGame.TOKEN_TRAIL, Map.of(), Map.of());

    public Preferences {
        on = Set.copyOf(on);
        projects = Map.copyOf(projects);
        best = Map.copyOf(best);
    }

    private static Set<Toggle> initialToggles() {
        Set<Toggle> on = EnumSet.noneOf(Toggle.class);
        Arrays.stream(Toggle.values()).filter(toggle -> toggle.initial).forEach(on::add);
        return on;
    }

    public boolean has(Toggle toggle) {
        return on.contains(toggle);
    }

    public int bestOf(ArcadeGame played) {
        return best.getOrDefault(played, 0);
    }

    public Preferences with(Toggle toggle, boolean wanted) {
        Set<Toggle> next = EnumSet.noneOf(Toggle.class);
        next.addAll(on);
        if (wanted) {
            next.add(toggle);
        } else {
            next.remove(toggle);
        }
        return new Preferences(next, text, mode, game, projects, best);
    }

    public Preferences withText(TextSize next) {
        return new Preferences(on, next, mode, game, projects, best);
    }

    public Preferences withMode(PermissionMode next) {
        return new Preferences(on, text, next, game, projects, best);
    }

    public Preferences withGame(ArcadeGame next) {
        return new Preferences(on, text, mode, next, projects, best);
    }

    public Optional<String> projectOf(String computer) {
        return Optional.ofNullable(projects.get(computer));
    }

    public Preferences withProject(String computer, String project) {
        Map<String, String> next = new HashMap<>(projects);
        next.put(computer, project);
        return new Preferences(on, text, mode, game, next, best);
    }

    public Preferences withoutComputer(String computer) {
        Map<String, String> next = new HashMap<>(projects);
        next.remove(computer);
        return new Preferences(on, text, mode, game, next, best);
    }

    public Preferences scoring(ArcadeGame played, int points) {
        if (points <= bestOf(played)) {
            return this;
        }
        Map<ArcadeGame, Integer> next = new EnumMap<>(ArcadeGame.class);
        next.putAll(best);
        next.put(played, points);
        return new Preferences(on, text, mode, game, projects, next);
    }

    public Preferences withoutScores() {
        return new Preferences(on, text, mode, game, projects, Map.of());
    }
}
