package dev.getkrad.domain.sessions;

import dev.getkrad.domain.agents.AgentChoice;
import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.connection.Outcome;
import dev.getkrad.domain.runtime.Action;
import dev.getkrad.domain.runtime.RuntimeRepository;
import dev.getkrad.domain.runtime.RuntimeState;
import dev.getkrad.domain.support.Lines;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.function.Function;
import javax.inject.Inject;

public final class StartChat {
    public record Request(long generation, String environment, Long project, AgentChoice choice, String prompt) {}

    public record Started(AgentRef chat, Outcome outcome, int steps) {
        public boolean isPartial() {
            return outcome instanceof Outcome.Uncertain || steps > 0 && !outcome.isAccepted();
        }
    }

    private record Progress(Outcome outcome, int steps) {
        Progress and(Outcome next) {
            return new Progress(next, next.isAccepted() ? steps + 1 : steps);
        }
    }

    private static final String CHAT_TITLE = "New chat · ";
    private static final int TITLE_LIMIT = 48;
    private static final String ELLIPSIS = "…";

    private final RuntimeRepository runtime;

    @Inject
    public StartChat(RuntimeRepository runtime) {
        this.runtime = runtime;
    }

    public CompletableFuture<Started> start(Request request) {
        RuntimeState state = runtime.state().current();
        Environment environment = state.environment(request.environment()).orElse(null);
        if (!state.isCurrent(request.generation()) || environment == null) {
            return CompletableFuture.completedFuture(new Started(null, Outcome.STALE, 0));
        }
        long session = environment.nextSession();
        long node = environment.nextNode();
        AgentRef chat = new AgentRef(environment.name(), node);
        List<Action> steps = List.of(
                new Action.OpenSession(environment.name(), session, request.project()),
                new Action.CaptureChanges(environment.name(), session),
                new Action.OpenNode(chat, CHAT_TITLE + node, request.choice().harness(), request.project()),
                new Action.OpenChat(chat, request.choice(), null),
                new Action.RenameSession(environment.name(), session, title(request.prompt())),
                new Action.Send(chat, request.prompt()));
        return inOrder(steps, action -> runtime.perform(
                        request.generation(), action,
                        now -> now.isSameLink(state.link()) && isStillOurs(now, action, session, chat)))
                .thenApply(progress -> new Started(chat, progress.outcome(), progress.steps()));
    }

    private static boolean isStillOurs(RuntimeState state, Action action, long session, AgentRef chat) {
        Environment environment = state.environment(chat.environment()).orElse(null);
        if (environment == null) {
            return false;
        }
        if (action instanceof Action.OpenSession) {
            return environment.nextSession() == session && environment.nextNode() == chat.terminal();
        }
        if (action instanceof Action.OpenNode) {
            return environment.nextNode() == chat.terminal();
        }
        if (action instanceof Action.OpenChat) {
            return state.chat(chat).isEmpty();
        }
        return true;
    }

    private static CompletableFuture<Progress> inOrder(
            List<Action> steps, Function<Action, CompletableFuture<Outcome>> perform) {
        CompletableFuture<Progress> last = CompletableFuture.completedFuture(new Progress(Outcome.ACCEPTED, 0));
        for (Action step : steps) {
            last = last.thenCompose(progress -> progress.outcome().isAccepted()
                    ? perform.apply(step).thenApply(progress::and) : CompletableFuture.completedFuture(progress));
        }
        return last;
    }

    static String title(String prompt) {
        String line = Lines.first(prompt, any -> true);
        if (line.codePointCount(0, line.length()) <= TITLE_LIMIT) {
            return line;
        }
        String cut = line.substring(0, line.offsetByCodePoints(0, TITLE_LIMIT));
        int space = cut.lastIndexOf(' ');
        return (space > 0 ? cut.substring(0, space) : cut) + ELLIPSIS;
    }
}
