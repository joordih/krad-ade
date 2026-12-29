package dev.getkrad.app.wiring;

import android.content.Context;
import android.os.Build;
import dagger.Module;
import dagger.Provides;
import dagger.hilt.InstallIn;
import dagger.hilt.android.qualifiers.ApplicationContext;
import dagger.hilt.components.SingletonComponent;
import dev.getkrad.app.BuildConfig;
import dev.getkrad.data.convert.ActionConverter;
import dev.getkrad.data.pairing.ComputerHttp;
import dev.getkrad.data.pairing.HttpPairings;
import dev.getkrad.data.pairing.KeystoreVault;
import dev.getkrad.data.pairing.TokenVault;
import dev.getkrad.data.runtime.EventStrategy;
import dev.getkrad.data.runtime.Pace;
import dev.getkrad.data.runtime.RuntimeCoordinator;
import dev.getkrad.data.runtime.RuntimeTransport;
import dev.getkrad.data.storage.InstallId;
import dev.getkrad.data.storage.StoredComputers;
import dev.getkrad.domain.connection.ComputerRepository;
import dev.getkrad.domain.connection.PairingRepository;
import dev.getkrad.domain.runtime.RuntimeRepository;
import dev.getkrad.protocol.json.JsonCodec;
import java.util.Set;
import java.util.concurrent.Executor;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.ThreadLocalRandom;
import javax.inject.Singleton;
import okhttp3.OkHttpClient;

@Module
@InstallIn(SingletonComponent.class)
final class ConnectionModule {
    private static final String PAIRINGS = "pairings";
    private static final String COMPUTERS = "computers";
    private static final String CLIENT = "krad-android/";

    private ConnectionModule() {}

    @Provides
    @Singleton
    static TokenVault vault(@ApplicationContext Context context) {
        return new KeystoreVault(context.getSharedPreferences(PAIRINGS, Context.MODE_PRIVATE));
    }

    @Provides
    @Singleton
    static ComputerHttp http(OkHttpClient client, TokenVault vault) {
        return new ComputerHttp(client, vault);
    }

    @Provides
    @Singleton
    static ComputerRepository computers(@ApplicationContext Context context, JsonCodec codec) {
        return new StoredComputers(context.getSharedPreferences(COMPUTERS, Context.MODE_PRIVATE), codec);
    }

    @Provides
    @Singleton
    static PairingRepository pairings(
            @ApplicationContext Context context, ComputerHttp http, TokenVault vault, JsonCodec codec,
            @Io Executor io) {
        InstallId install = new InstallId(context.getSharedPreferences(COMPUTERS, Context.MODE_PRIVATE));
        return new HttpPairings(http, vault, codec, io, install, Build.MODEL);
    }

    @Provides
    @Singleton
    static RuntimeRepository runtime(
            RuntimeTransport transport, JsonCodec codec, ActionConverter actions, Set<EventStrategy> strategies) {
        ScheduledExecutorService loop =
                Executors.newSingleThreadScheduledExecutor(step -> new Thread(step, "krad-runtime"));
        return new RuntimeCoordinator(
                loop, transport, codec, actions, strategies, Pace.NORMAL,
                () -> ThreadLocalRandom.current().nextDouble(), CLIENT + BuildConfig.VERSION_NAME);
    }
}
