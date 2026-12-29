package dev.getkrad.domain.connection;

import java.util.concurrent.CompletableFuture;

public interface PairingRepository {
    CompletableFuture<Outcome> pair(Computer computer, PairingCode code);

    CompletableFuture<Void> forget(Computer computer);
}
