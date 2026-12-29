package dev.getkrad.presentation.shell;

import dev.getkrad.presentation.navigation.Place;

public record ShellState(
        boolean paired, String computer, LinkView link, int waiting, LiveChat live, boolean working, Place place,
        String problem) {}
