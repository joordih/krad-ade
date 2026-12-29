package dev.getkrad.data.storage;

import android.content.SharedPreferences;
import java.security.SecureRandom;
import java.util.Locale;
import java.util.function.Supplier;

public final class InstallId implements Supplier<String> {
    private static final String KEY = "install";
    private static final String PREFIX = "android-";
    private static final int BYTES = 12;

    private final SharedPreferences preferences;

    public InstallId(SharedPreferences preferences) {
        this.preferences = preferences;
    }

    @Override
    public synchronized String get() {
        String known = preferences.getString(KEY, null);
        if (known != null) {
            return known;
        }
        byte[] bytes = new byte[BYTES];
        new SecureRandom().nextBytes(bytes);
        StringBuilder made = new StringBuilder(PREFIX);
        for (byte value : bytes) {
            made.append(String.format(Locale.ROOT, "%02x", value));
        }
        preferences.edit().putString(KEY, made.toString()).apply();
        return made.toString();
    }
}
