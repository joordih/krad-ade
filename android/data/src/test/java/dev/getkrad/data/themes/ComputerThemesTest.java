package dev.getkrad.data.themes;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertTrue;

import com.fasterxml.jackson.databind.node.ObjectNode;
import dev.getkrad.data.pairing.ComputerHttp;
import dev.getkrad.data.pairing.MemoryVault;
import dev.getkrad.domain.connection.Computer;
import dev.getkrad.domain.themes.Theme;
import dev.getkrad.domain.themes.ThemeCatalog;
import dev.getkrad.domain.themes.ThemeKey;
import dev.getkrad.domain.themes.ThemeRepository.Sync;
import dev.getkrad.protocol.json.JsonCodec;
import java.io.IOException;
import java.net.InetAddress;
import java.nio.file.Files;
import java.nio.file.Path;
import mockwebserver3.MockResponse;
import mockwebserver3.MockWebServer;
import okhttp3.OkHttpClient;
import org.junit.After;
import org.junit.Before;
import org.junit.Rule;
import org.junit.Test;
import org.junit.rules.TemporaryFolder;

public final class ComputerThemesTest {
    private static final Path ASSET = Path.of("src/main/assets/themes.json");
    private static final String MINE = "mine";
    private static final int OK = 200;
    private static final int FORBIDDEN = 403;
    private static final int FAILED = 500;
    private static final int STOPPED = 503;

    @Rule public final TemporaryFolder folder = new TemporaryFolder();

    private final MockWebServer server = new MockWebServer();
    private final JsonCodec codec = new JsonCodec();
    private Computer computer;
    private BuiltInThemes builtIn;
    private StoredThemes themes;

    @Before
    public void start() throws IOException {
        server.start(InetAddress.getByName("127.0.0.1"), 0);
        computer = Computer.parse("http://127.0.0.1:" + server.getPort()).orElseThrow();
        builtIn = BuiltInThemes.read(codec, Files.readAllBytes(ASSET));
        themes = open();
    }

    @After
    public void stop() {
        server.close();
    }

    private StoredThemes open() {
        ComputerHttp http = new ComputerHttp(new OkHttpClient(), new MemoryVault());
        return new StoredThemes(
                folder.getRoot(), codec, builtIn, new HttpThemes(http, codec), computer::equals, Runnable::run);
    }

    private Sync answer(int status, String json) {
        server.enqueue(new MockResponse.Builder()
                .code(status).addHeader("Content-Type", "application/json").body(json).build());
        return themes.refresh(computer).join();
    }

    private String catalogWithMine() throws IOException {
        ObjectNode theme = (ObjectNode) codec.tree(Files.readAllBytes(ASSET)).path("themes").path(0);
        ObjectNode catalog = codec.object().put("version", 1).put("active", MINE);
        catalog.putArray("themes").add(theme.put("id", MINE).put("name", "Mine"));
        return catalog.toString();
    }

    private Theme painted(StoredThemes from) {
        return from.catalog().current().resolve(computer.id(), true, true).theme();
    }

    @Test
    public void aRefusalKeepsTheLastCatalogAndAnEmptyOneReplacesIt() throws IOException {
        assertEquals(Sync.UPDATED, answer(OK, catalogWithMine()));
        themes.choose(computer.id(), ThemeKey.of(computer.id(), MINE));

        assertEquals(Sync.UNAVAILABLE, answer(FAILED, "{\"error\":\"the themes are over the size limit\"}"));
        assertEquals(Sync.UNAVAILABLE, answer(FAILED, "{\"error\":\"the themes could not be read\"}"));
        assertEquals(Sync.UNAVAILABLE, answer(STOPPED, "{\"error\":\"stopped\"}"));
        assertEquals(Sync.FORBIDDEN, answer(FORBIDDEN, "{\"error\":\"no\"}"));
        assertEquals(MINE, painted(themes).id());
        assertEquals(MINE, painted(open()).id());

        assertEquals(Sync.UPDATED, answer(OK, "{\"version\":1,\"active\":null,\"themes\":[]}"));
        assertTrue(themes.catalog().current().personal(computer.id()).isEmpty());
        assertEquals(ThemeCatalog.DARK, painted(themes).id());
        assertEquals(ThemeCatalog.DARK, painted(open()).id());
    }
}
