package dev.getkrad.domain.runtime;

import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.connection.Computer;
import dev.getkrad.domain.connection.Outcome;
import dev.getkrad.domain.support.Observable;
import java.util.concurrent.CompletableFuture;
import java.util.function.Predicate;

public interface RuntimeRepository {
    Observable<RuntimeState> state();

    void use(Computer computer);

    void leave();

    void resume();

    void pause();

    void reconnect();

    CompletableFuture<Outcome> perform(long generation, Action action, Predicate<RuntimeState> stillValid);

    CompletableFuture<Outcome> loadEarlier(long generation, AgentRef chat);

    default CompletableFuture<Outcome> perform(long generation, Action action) {
        return perform(generation, action, state -> true);
    }
}
