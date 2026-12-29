package dev.getkrad.presentation.themes;

import dev.getkrad.domain.themes.Palette;
import dev.getkrad.domain.themes.ThemeKey;

public record ThemeRow(ThemeKey key, String name, String credit, Palette palette, boolean selected) {}
