package dev.getkrad.domain.themes;

import java.util.List;

public record ComputerThemes(String active, List<Theme> themes) {
    public ComputerThemes {
        themes = List.copyOf(themes);
    }
}
