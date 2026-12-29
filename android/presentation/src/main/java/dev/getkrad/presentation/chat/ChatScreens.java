package dev.getkrad.presentation.chat;

import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.agents.Harness;
import dev.getkrad.domain.agents.ModelFacts;
import dev.getkrad.domain.chat.ChatLog;
import dev.getkrad.domain.chat.ChatState;
import dev.getkrad.domain.connection.Permission;
import dev.getkrad.domain.runtime.Contents;
import dev.getkrad.domain.runtime.RuntimeState;
import dev.getkrad.domain.sessions.Environment;
import dev.getkrad.domain.sessions.Node;
import dev.getkrad.domain.sessions.Project;
import dev.getkrad.domain.sessions.Session;
import dev.getkrad.domain.support.Lists;
import dev.getkrad.presentation.inbox.Requests;
import dev.getkrad.presentation.sessions.ChatRow;
import dev.getkrad.presentation.sessions.SessionRows;
import dev.getkrad.presentation.shell.LinkView;
import java.util.List;
import java.util.stream.Collectors;
import javax.inject.Inject;

public final class ChatScreens {
    private static final int FULL = 100;
    private static final String CLOSED = "This chat is no longer open on your computer.";
    private static final String CANNOT_DRIVE = "This device is not allowed to send messages.";
    private static final String OFFLINE = "Connect to your computer to send messages.";

    record Local(boolean sending, boolean loadingEarlier, String notice) {}

    private final Requests requests;
    private final MessageReader reader = new MessageReader();

    @Inject
    public ChatScreens(Requests requests) {
        this.requests = requests;
    }

    ChatScreen of(RuntimeState state, AgentRef ref, Local local) {
        Contents contents = state.contents();
        ChatLog known = state.chat(ref).orElse(null);
        ChatLog log = known == null ? ChatLog.empty(ref) : known;
        Environment environment = state.environment(ref.environment()).orElse(null);
        Node node = state.node(ref).orElse(null);
        Session session = environment == null ? null : environment.holding(ref.terminal()).orElse(null);
        Harness harness = known != null ? log.state().harness()
                : node == null || node.harness() == null ? Harness.CLAUDE_CODE : node.harness();
        String project = session == null
                ? "" : environment.project(session.project()).map(Project::name).orElse("");
        String agent = contents.settings().label(harness);
        String problem = log.state().problem();
        return new ChatScreen(
                ref,
                title(environment, session, node, agent),
                project.isEmpty() ? agent : agent + " · " + project,
                LinkView.of(state),
                reader.read(log),
                log.hasEarlier(),
                local.loadingEarlier(),
                known == null && node != null,
                requests.of(log),
                session == null ? List.of() : team(contents, environment, session, ref),
                log.state().queued(),
                problem == null ? log.state().notices() : Lists.with(log.state().notices(), problem),
                local.notice(),
                composer(state, harness, agent, environment, log.state(), node != null, local.sending()));
    }

    private static String title(Environment environment, Session session, Node node, String agent) {
        if (node == null) {
            return agent;
        }
        boolean main = session != null
                && environment.mainChat(session).filter(first -> first.id() == node.id()).isPresent();
        if (main) {
            return environment.titleOf(session);
        }
        return node.title().isEmpty() ? agent : node.title();
    }

    private static List<ChatRow> team(
            Contents contents, Environment environment, Session session, AgentRef shown) {
        List<Long> members = environment.chats(session).stream().map(Node::id).collect(Collectors.toList());
        return SessionRows.all(contents).stream()
                .filter(row -> row.chat().environment().equals(environment.name()))
                .filter(row -> members.contains(row.chat().terminal()) && !row.chat().equals(shown))
                .collect(Collectors.toList());
    }

    private static ChatScreen.Composer composer(
            RuntimeState state, Harness harness, String agent, Environment environment, ChatState chat,
            boolean exists, boolean sending) {
        boolean drives = state.allows(Permission.DRIVE);
        String host = environment == null ? null : environment.host();
        ModelFacts model = ModelFacts.of(
                harness, chat.chosenModel(), chat.model(), chat.effort(), state.contents().offers(harness, host));
        boolean acp = !chat.acpModes().isEmpty();
        List<ModeOption> modes = acp
                ? chat.acpModes().stream().map(mode -> new ModeOption(mode.id(), mode.name(), ""))
                        .collect(Collectors.toList())
                : harness.setsPermissionMode() ? AgentOptions.PERMISSION_MODES : List.of();
        AgentOptions options = new AgentOptions(
                List.of(), harness, agent, model, modes, acp ? chat.acpMode() : chat.permissionMode());
        String blocked = !exists ? CLOSED : drives ? null : state.synced() ? CANNOT_DRIVE : OFFLINE;
        return new ChatScreen.Composer(
                options, drives && exists && !sending, drives && exists, chat.working(), sending, blocked,
                context(chat));
    }

    private static String context(ChatState chat) {
        if (chat.contextTokens() == null || chat.contextWindow() == null || chat.contextWindow() <= 0) {
            return "";
        }
        long used = Math.min(chat.contextTokens() * FULL / chat.contextWindow(), FULL);
        return used + "% context used";
    }
}
