package dev.getkrad.presentation.inbox;

import dev.getkrad.domain.agents.Harness;
import dev.getkrad.domain.agents.PermissionMode;
import dev.getkrad.domain.connection.Permission;
import dev.getkrad.domain.inbox.Ask;
import dev.getkrad.domain.inbox.AskKind;
import dev.getkrad.domain.inbox.AskOffer;
import dev.getkrad.domain.inbox.AskStrategies;
import dev.getkrad.domain.inbox.Question;
import dev.getkrad.domain.runtime.RuntimeState;
import dev.getkrad.domain.sessions.Environment;
import dev.getkrad.domain.sessions.Project;
import dev.getkrad.presentation.shell.LinkView;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import javax.inject.Inject;

public final class RequestScreens {
    private static final String CANNOT_ANSWER = "This device is not allowed to answer requests.";
    private static final String OFFLINE = "Connect to your computer to answer.";
    private static final String NO_LOCK =
            "Set a screen lock on this device to approve here. You can still read and reject.";

    record Local(PermissionMode mode, Map<Integer, List<String>> picked, boolean sending, String notice) {}

    private final AskStrategies strategies;
    private final Authentication authentication;

    @Inject
    public RequestScreens(AskStrategies strategies, Authentication authentication) {
        this.strategies = strategies;
        this.authentication = authentication;
    }

    RequestScreen of(RuntimeState state, Ask ask, Local local) {
        Harness harness = harness(state, ask);
        return new RequestScreen(
                RequestScreen.Stage.OPEN, LinkView.of(state), strategies.title(ask), RequestKind.of(ask.kind()).label,
                facts(state, ask, harness), body(state, ask, local.picked()),
                actions(state, ask, strategies.offer(ask, harness), local), local.notice());
    }

    private static Harness harness(RuntimeState state, Ask ask) {
        return state.chat(ask.chat()).map(log -> log.state().harness()).orElse(Harness.CLAUDE_CODE);
    }

    private static List<RequestScreen.Fact> facts(RuntimeState state, Ask ask, Harness harness) {
        Environment environment = state.environment(ask.chat().environment()).orElse(null);
        List<RequestScreen.Fact> facts = new ArrayList<>();
        String computer = state.computer() == null ? "" : state.computer().name();
        facts.add(new RequestScreen.Fact("Computer", computer));
        if (environment != null) {
            environment.holding(ask.chat().terminal()).ifPresent(session -> {
                environment.project(session.project()).map(Project::name)
                        .ifPresent(name -> facts.add(new RequestScreen.Fact("Project", name)));
                facts.add(new RequestScreen.Fact("Session", environment.titleOf(session)));
            });
        }
        facts.add(new RequestScreen.Fact("Agent", state.contents().settings().label(harness)));
        return facts;
    }

    private RequestScreen.Actions actions(RuntimeState state, Ask ask, AskOffer offer, Local local) {
        boolean allowed = state.allows(Permission.ANSWER);
        boolean free = allowed && !local.sending();
        boolean verifiable = authentication.isAvailable();
        boolean approves = offer.allow() != null || !offer.modes().isEmpty();
        boolean asks = ask.kind() instanceof AskKind.Questions && offer.handoff() == null;
        String blocked = offer.handoff();
        if (!allowed) {
            blocked = state.synced() ? CANNOT_ANSWER : OFFLINE;
        } else if (approves && !verifiable) {
            blocked = NO_LOCK;
        }
        return new RequestScreen.Actions(
                free && verifiable && approves && (offer.modes().isEmpty() || local.mode() != null),
                free && offer.deny() != null,
                free && asks,
                free && ask.kind() instanceof AskKind.Plan && offer.deny() != null,
                offer.modes(), local.mode(), local.sending(), blocked);
    }

    private static RequestBody body(RuntimeState state, Ask ask, Map<Integer, List<String>> picked) {
        AskKind kind = ask.kind();
        if (kind instanceof AskKind.Plan plan) {
            return new RequestBody.Plan(state.generation(), ask.ref(), plan.text());
        }
        if (kind instanceof AskKind.Questions asked) {
            List<RequestBody.QuestionView> views = new ArrayList<>();
            for (Question question : asked.questions()) {
                views.add(new RequestBody.QuestionView(question, picked.getOrDefault(views.size(), List.of())));
            }
            return new RequestBody.Questions(views);
        }
        if (kind instanceof AskKind.Permission permission) {
            return new RequestBody.Operation(
                    permission.edit() == null ? permission.summary() : permission.edit().path(),
                    permission.edit() == null ? List.of() : List.of(permission.edit()));
        }
        if (kind instanceof AskKind.AcpPermission permission) {
            return new RequestBody.Operation(permission.tool().target(), permission.tool().edits());
        }
        if (kind instanceof AskKind.Link link) {
            return new RequestBody.Operation(link.message() + "\n" + link.url(), List.of());
        }
        return new RequestBody.Operation(((AskKind.Unsupported) kind).name(), List.of());
    }
}
