package dev.getkrad.domain.inbox;

import dev.getkrad.domain.agents.Harness;
import dev.getkrad.domain.chat.ChatLog;
import dev.getkrad.domain.connection.Outcome;
import dev.getkrad.domain.runtime.Action;
import dev.getkrad.domain.runtime.RuntimeRepository;
import dev.getkrad.domain.runtime.RuntimeState;
import java.util.Optional;
import java.util.Set;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ConcurrentHashMap;
import javax.inject.Inject;

public final class ResolveRequest {
    private record Sending(long link, AskRef ask) {}

    private final RuntimeRepository runtime;
    private final AskStrategies strategies;
    private final Set<Sending> sending = ConcurrentHashMap.newKeySet();
    private final Set<Sending> unconfirmed = ConcurrentHashMap.newKeySet();

    @Inject
    public ResolveRequest(RuntimeRepository runtime, AskStrategies strategies) {
        this.runtime = runtime;
        this.strategies = strategies;
    }

    public Optional<Approval> prepare(long generation, Ask shown, Decision decision) {
        RuntimeState state = runtime.state().current();
        Approval approval = new Approval(generation, state.link(), shown, decision);
        return isCurrent(state, approval) ? Optional.of(approval) : Optional.empty();
    }

    public boolean isCurrent(Approval approval) {
        return isCurrent(runtime.state().current(), approval);
    }

    public boolean isUnconfirmed(Ask shown) {
        return unconfirmed.contains(new Sending(runtime.state().current().link(), shown.ref()));
    }

    public boolean needsAuthentication(Approval approval) {
        return strategies.grants(approval.ask(), approval.decision());
    }

    public CompletableFuture<Outcome> send(Approval approval) {
        Sending key = new Sending(approval.link(), approval.ask().ref());
        unconfirmed.removeIf(known -> known.link() != approval.link());
        if (unconfirmed.contains(key) || !sending.add(key)) {
            return CompletableFuture.completedFuture(Outcome.STALE);
        }
        Action action = new Action.Answer(approval.ask().chat(), approval.ask().id(), approval.decision());
        return runtime.perform(approval.generation(), action, state -> isCurrent(state, approval))
                .whenComplete((outcome, failure) -> {
                    if (outcome instanceof Outcome.Uncertain) {
                        unconfirmed.add(key);
                    }
                    sending.remove(key);
                });
    }

    private boolean isCurrent(RuntimeState state, Approval approval) {
        Ask shown = approval.ask();
        ChatLog log = state.contents().chats().get(shown.chat());
        Harness harness = log == null ? null : log.state().harness();
        return state.generation() == approval.generation()
                && state.isSameLink(approval.link())
                && log != null
                && log.ask(shown.id()).filter(shown::equals).isPresent()
                && strategies.accepts(shown, harness, approval.decision());
    }
}
