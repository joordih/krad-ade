package dev.getkrad.domain.chat;

import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.agents.Harness;
import dev.getkrad.domain.inbox.Ask;
import dev.getkrad.domain.support.Lists;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;

public record ChatLog(AgentRef ref, ChatState state, int from, List<ChatMessage> messages, List<Ask> asks) {
    public ChatLog {
        messages = List.copyOf(messages);
        asks = List.copyOf(asks);
    }

    public static ChatLog empty(AgentRef ref) {
        return new ChatLog(ref, ChatState.of(Harness.CLAUDE_CODE), 0, List.of(), List.of());
    }

    public int length() {
        return from + messages.size();
    }

    public boolean hasEarlier() {
        return from > 0 || state.earlier();
    }

    public Optional<Ask> ask(long id) {
        return asks.stream().filter(ask -> ask.id() == id).findFirst();
    }

    public ChatLog withState(ChatState next) {
        return new ChatLog(ref, next, from, messages, asks);
    }

    private ChatLog withMessages(int nextFrom, List<ChatMessage> next) {
        return new ChatLog(ref, state, nextFrom, next, asks);
    }

    public ChatLog withMessage(int index, ChatMessage message) {
        int local = index - from;
        if (local < 0 || local > messages.size()) {
            return this;
        }
        return withMessages(from, local == messages.size()
                ? Lists.with(messages, message) : Lists.replaced(messages, local, message));
    }

    public ChatLog appending(int index, String piece) {
        int local = index - from;
        if (local < 0 || local >= messages.size()) {
            return this;
        }
        return withMessages(from, Lists.replaced(messages, local, messages.get(local).appending(piece)));
    }

    public ChatLog cutTo(int length) {
        if (length < from) {
            return withMessages(length, List.of());
        }
        int kept = length - from;
        return kept >= messages.size() ? this : withMessages(from, messages.subList(0, kept));
    }

    public ChatLog shifted(int count) {
        return withMessages(from + count, messages);
    }

    public ChatLog prepending(int pageFrom, List<ChatMessage> page) {
        if (pageFrom + page.size() != from) {
            return this;
        }
        List<ChatMessage> next = new ArrayList<>(page);
        next.addAll(messages);
        return withMessages(pageFrom, next);
    }

    public ChatLog asking(Ask ask) {
        return new ChatLog(ref, state, from, messages,
                Lists.with(Lists.without(asks, known -> known.id() == ask.id()), ask));
    }

    public ChatLog settled(long ask) {
        return new ChatLog(ref, state, from, messages, Lists.without(asks, known -> known.id() == ask));
    }
}
