package dev.getkrad.data.pairing;

import dev.getkrad.domain.connection.Computer;
import java.net.InetAddress;
import java.net.UnknownHostException;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import okhttp3.CookieJar;
import okhttp3.Dns;
import okhttp3.OkHttpClient;
import okhttp3.Request;

public final class ComputerHttp {
    private static final String COOKIE = "krad-pairing=";
    private static final Duration CONNECT = Duration.ofSeconds(10);
    private static final Duration ANSWER = Duration.ofSeconds(15);
    private static final Duration HEARTBEAT = Duration.ofSeconds(20);

    private final OkHttpClient shared;
    private final TokenVault vault;

    public ComputerHttp(OkHttpClient base, TokenVault vault) {
        this.vault = vault;
        shared = base.newBuilder()
                .cookieJar(CookieJar.NO_COOKIES)
                .cache(null)
                .followRedirects(false)
                .followSslRedirects(false)
                .connectTimeout(CONNECT)
                .readTimeout(ANSWER)
                .pingInterval(HEARTBEAT)
                .build();
    }

    public OkHttpClient client(Computer computer) {
        return computer.machine() == null
                ? shared : shared.newBuilder().dns(new MachineDns(computer.host(), computer.machine())).build();
    }

    public Request.Builder request(Computer computer, String path) {
        return new Request.Builder().url(computer.origin() + path).header("Origin", computer.origin());
    }

    public Request.Builder signed(Computer computer, String path) {
        Request.Builder request = request(computer, path);
        vault.read(computer.id()).ifPresent(token -> sign(request, token));
        return request;
    }

    static Request.Builder sign(Request.Builder request, PairingToken token) {
        return request.header("Cookie", COOKIE + token.value());
    }

    static String cookieName() {
        return COOKIE;
    }

    private record MachineDns(String host, String machine) implements Dns {
        @Override
        public List<InetAddress> lookup(String wanted) throws UnknownHostException {
            if (!wanted.equalsIgnoreCase(host)) {
                return Dns.SYSTEM.lookup(wanted);
            }
            List<InetAddress> addresses = new ArrayList<>(List.of(InetAddress.getByName(machine)));
            try {
                addresses.addAll(Dns.SYSTEM.lookup(wanted));
            } catch (UnknownHostException onlyTheMachine) {
                return addresses;
            }
            return addresses;
        }
    }
}
