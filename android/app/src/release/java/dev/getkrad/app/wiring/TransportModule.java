package dev.getkrad.app.wiring;

import dagger.Module;
import dagger.Provides;
import dagger.hilt.InstallIn;
import dagger.hilt.components.SingletonComponent;
import dev.getkrad.data.pairing.ComputerHttp;
import dev.getkrad.data.runtime.RuntimeTransport;
import dev.getkrad.data.runtime.WebSocketTransport;
import dev.getkrad.domain.connection.Computer;
import java.util.Optional;
import java.util.concurrent.Executor;
import javax.inject.Singleton;

@Module
@InstallIn(SingletonComponent.class)
final class TransportModule {
    private TransportModule() {}

    @Provides
    @Singleton
    static RuntimeTransport transport(ComputerHttp http, @Io Executor io) {
        return new WebSocketTransport(http, io);
    }

    @Provides
    static Optional<Computer> demo() {
        return Optional.empty();
    }
}
