package dev.getkrad.presentation.inbox;

import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.agents.Harness;
import dev.getkrad.domain.chat.ChatLog;
import dev.getkrad.domain.inbox.Ask;
import dev.getkrad.domain.inbox.AskKind;
import dev.getkrad.domain.inbox.AskStrategies;
import dev.getkrad.domain.inbox.AttentionEntry;
import dev.getkrad.domain.runtime.Contents;
import dev.getkrad.domain.runtime.RuntimeState;
import dev.getkrad.domain.support.Lines;
import dev.getkrad.presentation.sessions.ChatRow;
import dev.getkrad.presentation.sessions.SessionRows;
import dev.getkrad.presentation.support.Times;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;
import javax.inject.Inject;

public final class Requests {
    private static final String HEADING = "#";
    private static final String CLOSED = "Closed chat";

    private final AskStrategies strategies;

    @Inject
    public Requests(AskStrategies strategies) {
        this.strategies = strategies;
    }

    public List<RequestRow> waiting(RuntimeState state) {
        Contents contents = state.contents();
        Map<AgentRef, ChatRow> chats = chats(contents);
        Map<AgentRef, AttentionEntry> raised = new LinkedHashMap<>();
        contents.attention().waiting().forEach(entry -> raised.put(entry.target(), entry));
        List<RequestRow> rows = new ArrayList<>();
        raised.values().forEach(entry -> {
            ChatLog log = contents.chats().get(entry.target());
            if (log == null || log.asks().isEmpty()) {
                rows.add(row(entry, chats.get(entry.target())));
            } else {
                log.asks().forEach(ask ->
                        rows.add(row(ask, chats.get(ask.chat()), Times.shown(entry.at()))));
            }
        });
        contents.chats().values().stream()
                .filter(log -> !raised.containsKey(log.ref()))
                .flatMap(log -> log.asks().stream())
                .sorted((left, right) -> Long.compare(left.id(), right.id()))
                .forEach(ask -> rows.add(row(ask, chats.get(ask.chat()), "")));
        return rows;
    }

    public List<RequestRow> history(RuntimeState state) {
        Map<AgentRef, ChatRow> chats = chats(state.contents());
        return state.contents().attention().history().stream()
                .map(entry -> row(entry, chats.get(entry.target()))).collect(Collectors.toList());
    }

    public List<RequestRow> of(ChatLog log) {
        return log.asks().stream().map(ask -> row(ask, null, "")).collect(Collectors.toList());
    }

    private static Map<AgentRef, ChatRow> chats(Contents contents) {
        Map<AgentRef, ChatRow> chats = new HashMap<>();
        SessionRows.all(contents).forEach(row -> chats.put(row.chat(), row));
        return chats;
    }

    private static String place(ChatRow chat) {
        return chat.project().isEmpty() ? chat.title() : chat.project() + " · " + chat.title();
    }

    private static Harness harness(ChatRow chat) {
        return chat == null ? null : chat.harness();
    }

    private static RequestRow row(AttentionEntry entry, ChatRow chat) {
        String place = chat == null ? CLOSED : place(chat);
        boolean named = !entry.title().isEmpty();
        return new RequestRow(
                entry.target(), null, RequestKind.of(entry.kind()), harness(chat), named ? entry.title() : place, "",
                named ? place : "", Times.shown(entry.at()));
    }

    private RequestRow row(Ask ask, ChatRow chat, String at) {
        return new RequestRow(
                ask.chat(), ask.ref(), RequestKind.of(ask.kind()), harness(chat), strategies.title(ask),
                preview(ask.kind()), chat == null ? "" : place(chat), at);
    }

    private static String preview(AskKind kind) {
        String text = "";
        if (kind instanceof AskKind.Permission permission) {
            text = permission.edit() == null ? permission.summary() : permission.edit().path();
        } else if (kind instanceof AskKind.AcpPermission permission) {
            text = permission.tool().target();
        } else if (kind instanceof AskKind.Questions asked && !asked.questions().isEmpty()) {
            text = asked.questions().get(0).text();
        } else if (kind instanceof AskKind.Plan plan) {
            text = Lines.first(plan.text(), line -> !line.startsWith(HEADING));
        }
        return text.strip();
    }
}
