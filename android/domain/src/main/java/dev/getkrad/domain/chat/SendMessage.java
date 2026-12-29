package dev.getkrad.domain.chat;

import dev.getkrad.domain.agents.AgentChoice;
import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.agents.Harness;
import dev.getkrad.domain.connection.Outcome;
import dev.getkrad.domain.runtime.Action;
import dev.getkrad.domain.runtime.RuntimeRepository;
import dev.getkrad.domain.runtime.RuntimeState;
import dev.getkrad.domain.sessions.Node;
import java.util.concurrent.CompletableFuture;
import javax.inject.Inject;

public final class SendMessage {
    private final RuntimeRepository runtime;

    @Inject
    public SendMessage(RuntimeRepository runtime) {
        this.runtime = runtime;
    }

    public CompletableFuture<Outcome> send(long generation, AgentRef chat, String text) {
        String prompt = text.strip();
        RuntimeState state = runtime.state().current();
        if (prompt.isEmpty() || !state.isCurrent(generation)) {
            return CompletableFuture.completedFuture(Outcome.STALE);
        }
        ChatState known = state.chat(chat).map(ChatLog::state).orElse(null);
        if (known != null && known.working()) {
            return runtime.perform(generation, new Action.Queue(chat, prompt));
        }
        return wake(generation, chat).thenCompose(outcome -> outcome.isAccepted()
                ? runtime.perform(generation, new Action.Send(chat, prompt))
                : CompletableFuture.completedFuture(outcome));
    }

    public CompletableFuture<Outcome> wake(long generation, AgentRef chat) {
        RuntimeState state = runtime.state().current();
        ChatLog log = state.chat(chat).orElse(null);
        if (log != null && log.state().alive()) {
            return CompletableFuture.completedFuture(Outcome.ACCEPTED);
        }
        Node node = state.node(chat).orElse(null);
        if (!state.isCurrent(generation) || node == null) {
            return CompletableFuture.completedFuture(Outcome.STALE);
        }
        Harness harness = node.harness() == null ? Harness.CLAUDE_CODE : node.harness().forChat();
        return runtime.perform(generation, new Action.OpenChat(chat, AgentChoice.of(harness), node.resume()));
    }
}
