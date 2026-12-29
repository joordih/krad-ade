package dev.getkrad.data.pairing;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertTrue;

import dev.getkrad.data.runtime.RuntimeTransport;
import dev.getkrad.data.runtime.WebSocketTransport;
import dev.getkrad.data.themes.HttpThemes;
import dev.getkrad.data.themes.ThemeSource;
import dev.getkrad.domain.connection.Computer;
import dev.getkrad.domain.connection.Outcome;
import dev.getkrad.domain.connection.PairingCode;
import dev.getkrad.protocol.json.JsonCodec;
import java.io.IOException;
import java.net.InetAddress;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import mockwebserver3.MockResponse;
import mockwebserver3.MockWebServer;
import mockwebserver3.RecordedRequest;
import okhttp3.OkHttpClient;
import okhttp3.tls.HandshakeCertificates;
import okhttp3.tls.HeldCertificate;
import org.junit.After;
import org.junit.Before;
import org.junit.Test;

public final class HttpPairingsTest {
    private static final String NAME = "studio.example";
    private static final PairingCode CODE = PairingCode.parse("ABCD2345").orElseThrow();
    private static final String TOKEN = "android-1.secret";

    private final MockWebServer server = new MockWebServer();
    private final MemoryVault vault = new MemoryVault();
    private final JsonCodec codec = new JsonCodec();
    private OkHttpClient trusting;
    private Computer computer;

    @Before
    public void start() throws IOException {
        HeldCertificate certificate = new HeldCertificate.Builder().addSubjectAlternativeName(NAME).build();
        server.useHttps(new HandshakeCertificates.Builder().heldCertificate(certificate).build()
                .sslSocketFactory());
        server.start(InetAddress.getByName("127.0.0.1"), 0);
        HandshakeCertificates trust =
                new HandshakeCertificates.Builder().addTrustedCertificate(certificate.certificate()).build();
        trusting = new OkHttpClient.Builder()
                .sslSocketFactory(trust.sslSocketFactory(), trust.trustManager()).build();
        computer = named(NAME);
    }

    @After
    public void stop() {
        server.close();
    }

    private Computer named(String name) {
        return Computer.parse("https://" + name + ":" + server.getPort()).orElseThrow().at("127.0.0.1");
    }

    private HttpPairings pairings(OkHttpClient client) {
        return new HttpPairings(
                new ComputerHttp(client, vault), vault, codec, Runnable::run, () -> "android-1", "Pixel");
    }

    private Outcome pair(MockResponse answer) {
        server.enqueue(answer);
        return pairings(trusting).pair(computer, CODE).join();
    }

    private static MockResponse status(int code) {
        return new MockResponse.Builder().code(code).build();
    }

    private static MockResponse paired() {
        return new MockResponse.Builder().code(200)
                .addHeader("Set-Cookie", "krad-pairing=" + TOKEN + "; HttpOnly; Secure; Path=/").build();
    }

    @Test
    public void pairsThroughTheMachineAddressKeepingTheName() throws Exception {
        assertEquals(Outcome.ACCEPTED, pair(paired()));
        RecordedRequest request = server.takeRequest();
        assertEquals("POST", request.getMethod());
        assertEquals("/pairing", request.getTarget());
        assertEquals(computer.origin(), request.getHeaders().get("Origin"));
        assertEquals(NAME, request.getUrl().host());
        assertNull(request.getHeaders().get("Cookie"));
        assertEquals(
                "{\"code\":\"ABCD2345\",\"install\":\"android-1\",\"device\":\"Pixel\"}", request.getBody().utf8());
        assertEquals(TOKEN, vault.read(computer.id()).orElseThrow().value());
        assertFalse(vault.read(computer.id()).orElseThrow().toString().contains("secret"));
    }

    @Test
    public void explainsAnExpiredCodeAndTooManyTries() {
        assertTrue(pair(status(404)).explanation().contains("expired"));
        assertTrue(pair(status(429)).explanation().contains("Too many"));
        assertTrue(vault.read(computer.id()).isEmpty());
    }

    @Test
    public void refusesACertificateItDoesNotTrustOrForAnotherName() {
        Outcome unknown = pairings(new OkHttpClient()).pair(computer, CODE).join();
        assertEquals("untrusted", ((Outcome.Refused) unknown).code());
        Outcome other = pairings(trusting).pair(named("other.example"), CODE).join();
        assertEquals("untrusted", ((Outcome.Refused) other).code());
        assertEquals(0, server.getRequestCount());
    }

    @Test
    public void neverFollowsARedirect() {
        MockResponse moved = new MockResponse.Builder().code(307)
                .addHeader("Location", "https://" + NAME + ":" + server.getPort() + "/elsewhere").build();
        assertFalse(pair(moved).isAccepted());
        assertEquals(1, server.getRequestCount());
    }

    @Test
    public void forgettingRemovesThePairingHereWhateverTheComputerAnswers() throws Exception {
        for (int answer : new int[] {204, 403, 500}) {
            vault.save(computer.id(), new PairingToken(TOKEN));
            server.enqueue(status(answer));
            pairings(trusting).forget(computer).join();
            RecordedRequest request = server.takeRequest();
            assertEquals("DELETE", request.getMethod());
            assertEquals("krad-pairing=" + TOKEN, request.getHeaders().get("Cookie"));
            assertTrue(vault.read(computer.id()).isEmpty());
        }
        pairings(trusting).forget(computer).join();
        assertEquals(3, server.getRequestCount());
    }

    private ThemeSource.Answer themes(MockResponse answer) throws IOException {
        server.enqueue(answer);
        return new HttpThemes(new ComputerHttp(trusting, vault), codec).fetch(computer);
    }

    private static MockResponse body(String type, String body) {
        return new MockResponse.Builder().code(200).addHeader("Content-Type", type).body(body).build();
    }

    @Test
    public void readsTheThemesOfTheComputer() throws Exception {
        vault.save(computer.id(), new PairingToken(TOKEN));
        ThemeSource.Answer.Found found = (ThemeSource.Answer.Found) themes(
                body("application/json", "{\"version\":1,\"active\":\"dracula\",\"themes\":[{\"id\":\"broken\"}]}"));
        assertEquals("dracula", found.themes().active());
        assertTrue(found.themes().themes().isEmpty());
        RecordedRequest request = server.takeRequest();
        assertEquals(computer.origin(), request.getHeaders().get("Origin"));
        assertEquals("krad-pairing=" + TOKEN, request.getHeaders().get("Cookie"));
    }

    @Test
    public void readsAComputerThatFollowsItsSystem() throws IOException {
        ThemeSource.Answer.Found found = (ThemeSource.Answer.Found) themes(
                body("application/json", "{\"version\":1,\"active\":null,\"themes\":[]}"));
        assertNull(found.themes().active());
    }

    @Test
    public void anOlderComputerHasNoThemesToOffer() throws IOException {
        assertTrue(themes(body("text/html", "<html></html>")) instanceof ThemeSource.Answer.Unavailable);
        assertTrue(themes(status(404)) instanceof ThemeSource.Answer.Unavailable);
        assertTrue(themes(body("application/json", "{\"version\":2,\"active\":null,\"themes\":[]}"))
                instanceof ThemeSource.Answer.Unavailable);
        assertTrue(themes(status(500)) instanceof ThemeSource.Answer.Unavailable);
        assertTrue(themes(status(403)) instanceof ThemeSource.Answer.Forbidden);
    }

    @Test
    public void theSocketReportsWhyItWasRefused() throws Exception {
        vault.save(computer.id(), new PairingToken(TOKEN));
        server.enqueue(status(403));
        CompletableFuture<Integer> refused = new CompletableFuture<>();
        new WebSocketTransport(new ComputerHttp(trusting, vault), Runnable::run)
                .open(computer, new RuntimeTransport.Listener() {
                    @Override
                    public void opened() {}

                    @Override
                    public void received(byte[] frame) {}

                    @Override
                    public void closed(int httpStatus) {
                        refused.complete(httpStatus);
                    }
                });
        assertEquals(403, (int) refused.get(5, TimeUnit.SECONDS));
        RecordedRequest request = server.takeRequest();
        assertEquals("krad-pairing=" + TOKEN, request.getHeaders().get("Cookie"));
        assertEquals(computer.origin(), request.getHeaders().get("Origin"));
    }
}
