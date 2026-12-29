package dev.getkrad.domain.inbox;

import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.support.Lists;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.stream.Collectors;

public record Attention(List<AttentionEntry> waiting, List<AttentionEntry> history) {
    private static final int HISTORY_LIMIT = 100;
    private static final Comparator<AttentionEntry> ORDER =
            Comparator.comparing(AttentionEntry::kind).thenComparing(AttentionEntry::at);

    public static final Attention NONE = new Attention(List.of(), List.of());

    public Attention {
        waiting = waiting.stream().sorted(ORDER).collect(Collectors.toList());
        history = List.copyOf(history);
    }

    public Attention raising(AttentionEntry entry) {
        List<AttentionEntry> past = new ArrayList<>(history);
        past.add(0, entry);
        return new Attention(
                Lists.with(Lists.without(waiting, known -> known.target().equals(entry.target())), entry),
                past.subList(0, Math.min(past.size(), HISTORY_LIMIT)));
    }

    public Attention leaving(AgentRef target) {
        return new Attention(Lists.without(waiting, known -> known.target().equals(target)), history);
    }

    public Attention forgetting() {
        return new Attention(waiting, List.of());
    }
}
