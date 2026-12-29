package dev.getkrad.presentation;

import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.agents.Harness;
import dev.getkrad.domain.chat.ChatLog;
import dev.getkrad.domain.chat.ChatState;
import dev.getkrad.domain.connection.Computer;
import dev.getkrad.domain.connection.LinkStatus;
import dev.getkrad.domain.connection.Outcome;
import dev.getkrad.domain.connection.Permission;
import dev.getkrad.domain.inbox.Ask;
import dev.getkrad.domain.runtime.Action;
import dev.getkrad.domain.runtime.Contents;
import dev.getkrad.domain.runtime.RuntimeRepository;
import dev.getkrad.domain.runtime.RuntimeState;
import dev.getkrad.domain.sessions.AgentState;
import dev.getkrad.domain.sessions.Environment;
import dev.getkrad.domain.sessions.Node;
import dev.getkrad.domain.sessions.NodeKind;
import dev.getkrad.domain.sessions.Project;
import dev.getkrad.domain.sessions.Session;
import dev.getkrad.domain.support.Observable;
import dev.getkrad.domain.support.ObservableValue;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.CompletableFuture;
import java.util.function.Predicate;
import java.util.function.UnaryOperator;

public final class FakeRuntime implements RuntimeRepository {
    public static final AgentRef CHAT = new AgentRef("home", 1);

    public final List<Action> performed = new ArrayList<>();
    public final Deque<Outcome> next = new ArrayDeque<>();
    public CompletableFuture<Outcome> answer = CompletableFuture.completedFuture(Outcome.ACCEPTED);

    private final ObservableValue<RuntimeState> state = new ObservableValue<>(RuntimeState.EMPTY);

    public FakeRuntime() {
        connect(1, "https://one.example");
    }

    public void connect(long generation, String origin) {
        Node node = new Node(1, "Chat", AgentState.IDLE, Harness.CLAUDE_CODE, null, 1L, NodeKind.CHAT);
        Environment home = new Environment(
                "home", null, "{\"kind\":\"local\"}", true, List.of(node), List.of(new Project(1, "krad", "/krad")),
                List.of(new Session(1, 1L, "Work", List.of(1L), 1L, false)), 2);
        ChatState alive = new ChatState(
                Harness.CLAUDE_CODE, false, true, null, null, null, null, null, null, null, List.of(), null,
                List.of(), false, List.of(), null);
        Map<AgentRef, ChatLog> chats = new HashMap<>();
        chats.put(CHAT, new ChatLog(CHAT, alive, 0, List.of(), List.of()));
        Contents contents = Contents.EMPTY.withEnvironments(List.of(home)).withChat(chats.get(CHAT));
        state.set(new RuntimeState(
                generation, generation, Computer.parse(origin).orElseThrow(),
                new LinkStatus.Open(Set.of(Permission.values())),
                true, contents));
    }

    public void change(UnaryOperator<RuntimeState> edit) {
        state.set(edit.apply(state.current()));
    }

    public void drop() {
        change(known -> known.connecting(known.link() + 1));
    }

    public void comeBack() {
        change(known -> known.withStatus(new LinkStatus.Open(Set.of(Permission.values()))));
        change(known -> known.synced(known.contents()));
    }

    public void changeChat(UnaryOperator<ChatLog> edit) {
        change(known -> known.withContents(
                known.contents().withChat(edit.apply(known.contents().chats().get(CHAT)))));
    }

    public void ask(Ask ask) {
        changeChat(log -> log.asking(ask));
    }

    @Override
    public Observable<RuntimeState> state() {
        return state;
    }

    @Override
    public CompletableFuture<Outcome> perform(
            long generation, Action action, Predicate<RuntimeState> stillValid) {
        if (!state.current().isCurrent(generation) || !stillValid.test(state.current())) {
            return CompletableFuture.completedFuture(Outcome.STALE);
        }
        performed.add(action);
        return next.isEmpty() ? answer : CompletableFuture.completedFuture(next.poll());
    }

    @Override
    public CompletableFuture<Outcome> loadEarlier(long generation, AgentRef chat) {
        return answer;
    }

    @Override
    public void use(Computer computer) {}

    @Override
    public void leave() {}

    @Override
    public void resume() {}

    @Override
    public void pause() {}

    @Override
    public void reconnect() {}
}
