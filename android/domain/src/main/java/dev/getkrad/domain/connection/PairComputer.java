package dev.getkrad.domain.connection;

import dev.getkrad.domain.runtime.RuntimeRepository;
import java.util.concurrent.CompletableFuture;
import javax.inject.Inject;

public final class PairComputer {
    private final PairingRepository pairings;
    private final ComputerRepository computers;
    private final RuntimeRepository runtime;

    @Inject
    public PairComputer(PairingRepository pairings, ComputerRepository computers, RuntimeRepository runtime) {
        this.pairings = pairings;
        this.computers = computers;
        this.runtime = runtime;
    }

    public CompletableFuture<Outcome> pair(Computer computer, PairingCode code) {
        return pairings.pair(computer, code).thenApply(outcome -> {
            if (outcome.isAccepted()) {
                computers.save(computers.book().current().adding(computer));
                runtime.use(computer);
            }
            return outcome;
        });
    }

    public void use(Computer computer) {
        computers.save(computers.book().current().using(computer.id()));
        runtime.use(computer);
    }

    public CompletableFuture<Void> forget(Computer computer) {
        Computer connected = runtime.state().current().computer();
        ComputerBook left = computers.book().current().removing(computer.id());
        computers.save(left);
        if (connected != null && connected.id().equals(computer.id())) {
            runtime.leave();
            left.current().ifPresent(this::use);
        }
        return pairings.forget(computer);
    }
}
