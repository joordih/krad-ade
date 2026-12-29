package dev.getkrad.presentation.themes;

import dev.getkrad.domain.themes.Palette;
import java.util.List;

public record ThemesState(
        String computer, boolean follows, List<Group> groups, Preview preview, String notice, boolean refreshing) {
    public record Group(String title, List<ThemeRow> themes) {
        public Group {
            themes = List.copyOf(themes);
        }
    }

    public record Preview(String name, String credit, Palette palette, boolean replaces) {}

    public ThemesState {
        groups = List.copyOf(groups);
    }
}
