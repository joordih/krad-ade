package dev.getkrad.domain.connection;

import java.net.URI;
import java.util.Locale;
import java.util.Optional;
import java.util.Set;
import java.util.regex.Pattern;

public record Computer(String origin, String name, String machine) {
    private static final String SECURE = "https";
    private static final String PLAIN = "http";
    private static final String SCHEME_END = "://";
    private static final int DEFAULT_PORT = 7421;
    private static final int NO_PORT = -1;
    private static final int SECURE_PORT = 443;
    private static final int PLAIN_PORT = 80;
    private static final int LARGEST_PORT = 65_535;
    private static final Set<String> LOOPBACK = Set.of("localhost", "127.0.0.1", "[::1]");
    private static final Pattern IPV4 =
            Pattern.compile("((25[0-5]|2[0-4]\\d|1?\\d?\\d)\\.){3}(25[0-5]|2[0-4]\\d|1?\\d?\\d)");

    public static Optional<Computer> parse(String typed) {
        String text = typed.strip();
        boolean named = text.contains(SCHEME_END);
        try {
            URI address = URI.create(named ? text : SECURE + SCHEME_END + text);
            return address.getHost() == null ? Optional.empty() : of(address, named);
        } catch (IllegalArgumentException malformed) {
            return Optional.empty();
        }
    }

    private static Optional<Computer> of(URI address, boolean named) {
        String host = address.getHost().toLowerCase(Locale.ROOT);
        boolean loopback = LOOPBACK.contains(host);
        String scheme = !named && loopback ? PLAIN : address.getScheme().toLowerCase(Locale.ROOT);
        if (!scheme.equals(SECURE) && !(scheme.equals(PLAIN) && loopback)) {
            return Optional.empty();
        }
        int port = address.getPort() == NO_PORT && !named ? DEFAULT_PORT : address.getPort();
        if (port > LARGEST_PORT || port == 0) {
            return Optional.empty();
        }
        boolean implied = port == NO_PORT || port == (scheme.equals(SECURE) ? SECURE_PORT : PLAIN_PORT);
        String origin = scheme + SCHEME_END + host + (implied ? "" : ":" + port);
        boolean address4 = IPV4.matcher(host).matches();
        String name = address4 || host.startsWith("[") ? host : host.split("\\.")[0];
        return Optional.of(new Computer(origin, name, null));
    }

    public Computer at(String address) {
        boolean usable = address != null && isSecure() && IPV4.matcher(address).matches();
        return new Computer(origin, name, usable ? address : null);
    }

    public String id() {
        return origin;
    }

    public String host() {
        return URI.create(origin).getHost();
    }

    public boolean isSecure() {
        return origin.startsWith(SECURE + SCHEME_END);
    }
}
