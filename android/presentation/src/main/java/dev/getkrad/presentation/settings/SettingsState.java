package dev.getkrad.presentation.settings;

import dev.getkrad.domain.connection.Computer;
import dev.getkrad.domain.connection.Permission;
import dev.getkrad.domain.preferences.Preferences;
import dev.getkrad.presentation.shell.LinkView;
import java.util.List;
import java.util.Set;

public record SettingsState(
        List<Computer> computers, String active, LinkView link, Set<Permission> permissions, Computer forgetting,
        String notice, ThemeMode themeMode, String theme, Preferences preferences, boolean canLock, String version) {
    public SettingsState {
        computers = List.copyOf(computers);
        permissions = Set.copyOf(permissions);
    }
}
