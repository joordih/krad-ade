package dev.getkrad.data.runtime;

import dev.getkrad.domain.connection.Permission;
import dev.getkrad.protocol.wire.Welcome;
import java.util.EnumSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;

final class Permissions {
    private Permissions() {}

    static Set<Permission> of(Welcome welcome) {
        List<String> granted = welcome.permissions();
        if (granted == null) {
            return EnumSet.noneOf(Permission.class);
        }
        Set<Permission> known = EnumSet.noneOf(Permission.class);
        for (Permission permission : Permission.values()) {
            if (granted.contains(permission.name().toLowerCase(Locale.ROOT))) {
                known.add(permission);
            }
        }
        return known;
    }
}
