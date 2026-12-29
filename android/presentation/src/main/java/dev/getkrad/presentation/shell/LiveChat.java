package dev.getkrad.presentation.shell;

import dev.getkrad.domain.agents.Harness;
import dev.getkrad.presentation.navigation.Route;

public record LiveChat(Route route, Harness harness, String title, String detail, boolean asks) {}
