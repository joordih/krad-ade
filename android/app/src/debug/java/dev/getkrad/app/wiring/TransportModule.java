package dev.getkrad.app.wiring;

import android.content.Context;
import dagger.Module;
import dagger.Provides;
import dagger.hilt.InstallIn;
import dagger.hilt.android.qualifiers.ApplicationContext;
import dagger.hilt.components.SingletonComponent;
import dev.getkrad.app.demo.DemoTransport;
import dev.getkrad.data.pairing.ComputerHttp;
import dev.getkrad.data.runtime.RuntimeTransport;
import dev.getkrad.data.runtime.WebSocketTransport;
import dev.getkrad.data.support.Bytes;
import dev.getkrad.domain.connection.Computer;
import dev.getkrad.protocol.json.JsonCodec;
import java.io.IOException;
import java.io.InputStream;
import java.util.Optional;
import java.util.concurrent.Executor;
import javax.inject.Singleton;

@Module
@InstallIn(SingletonComponent.class)
final class TransportModule {
    private static final String SCRIPT = "demo.json";

    private TransportModule() {}

    @Provides
    @Singleton
    static RuntimeTransport transport(
            @ApplicationContext Context context, ComputerHttp http, JsonCodec codec, @Io Executor io) {
        try (InputStream script = context.getAssets().open(SCRIPT)) {
            return new DemoTransport(new WebSocketTransport(http, io), codec, Bytes.read(script, Integer.MAX_VALUE));
        } catch (IOException missing) {
            throw new IllegalStateException("the demo ships with debug builds", missing);
        }
    }

    @Provides
    static Optional<Computer> demo() {
        return Optional.of(DemoTransport.COMPUTER);
    }
}
