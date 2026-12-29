package dev.getkrad.data;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertTrue;
import static org.junit.Assume.assumeNotNull;

import dev.getkrad.data.convert.ActionConverter;
import dev.getkrad.data.pairing.ComputerHttp;
import dev.getkrad.data.pairing.HttpPairings;
import dev.getkrad.data.pairing.MemoryVault;
import dev.getkrad.data.runtime.AttentionEvents;
import dev.getkrad.data.runtime.CatalogEvents;
import dev.getkrad.data.runtime.ChatEvents;
import dev.getkrad.data.runtime.EnvironmentEvents;
import dev.getkrad.data.runtime.Pace;
import dev.getkrad.data.runtime.RuntimeCoordinator;
import dev.getkrad.data.runtime.WebSocketTransport;
import dev.getkrad.data.themes.HttpThemes;
import dev.getkrad.data.themes.ThemeSource;
import dev.getkrad.domain.connection.Computer;
import dev.getkrad.domain.connection.Outcome;
import dev.getkrad.domain.connection.PairingCode;
import dev.getkrad.domain.runtime.Action;
import dev.getkrad.domain.runtime.RuntimeState;
import dev.getkrad.protocol.json.JsonCodec;
import java.util.Set;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;
import java.util.function.BooleanSupplier;
import okhttp3.OkHttpClient;
import org.junit.Test;

public final class ServerContractTest {
    private static final String ADDRESS = System.getenv("KRAD_SERVER");
    private static final String CODE = System.getenv("KRAD_CODE");
    private static final boolean HAS_THEMES = Boolean.parseBoolean(System.getenv("KRAD_SERVER_THEMES"));
    private static final long PATIENCE_SECONDS = 20;

    private static void until(BooleanSupplier done) throws InterruptedException {
        long end = System.nanoTime() + TimeUnit.SECONDS.toNanos(PATIENCE_SECONDS);
        while (!done.getAsBoolean()) {
            assertTrue("it never happened", System.nanoTime() < end);
            TimeUnit.MILLISECONDS.sleep(20);
        }
    }

    @Test
    public void pairsSynchronisesAndReadsTheThemes() throws Exception {
        assumeNotNull(ADDRESS, CODE);
        MemoryVault vault = new MemoryVault();
        JsonCodec codec = new JsonCodec();
        ComputerHttp http = new ComputerHttp(new OkHttpClient(), vault);
        Computer computer = Computer.parse(ADDRESS).orElseThrow();
        HttpPairings pairings =
                new HttpPairings(http, vault, codec, Runnable::run, () -> "android-contract", "Contract test");
        assertEquals(Outcome.ACCEPTED, pairings.pair(computer, PairingCode.parse(CODE).orElseThrow()).join());
        assertFalse(pairings.pair(computer, PairingCode.parse(CODE).orElseThrow()).join().isAccepted());

        ScheduledExecutorService loop = Executors.newSingleThreadScheduledExecutor();
        RuntimeCoordinator runtime = new RuntimeCoordinator(
                loop, new WebSocketTransport(http, Runnable::run), codec, new ActionConverter(codec),
                Set.of(new ChatEvents(), new EnvironmentEvents(), new AttentionEvents(), new CatalogEvents()),
                Pace.NORMAL, () -> 1.0, "contract");
        try {
            runtime.use(computer);
            until(() -> runtime.state().current().synced());
            RuntimeState first = runtime.state().current();
            assertNotNull(first.contents().settings());
            assertEquals(Outcome.ACCEPTED,
                    runtime.perform(first.generation(), new Action.RefreshUsage()).join());
            runtime.reconnect();
            until(() -> !runtime.state().current().synced());
            until(() -> runtime.state().current().synced());
        } finally {
            runtime.leave();
            loop.shutdown();
        }
        ThemeSource.Answer themes = new HttpThemes(http, codec).fetch(computer);
        assertEquals(HAS_THEMES, themes instanceof ThemeSource.Answer.Found);
    }
}
