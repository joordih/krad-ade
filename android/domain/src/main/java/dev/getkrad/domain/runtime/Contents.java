package dev.getkrad.domain.runtime;

import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.agents.Harness;
import dev.getkrad.domain.agents.ListedModels;
import dev.getkrad.domain.agents.ModelOffer;
import dev.getkrad.domain.chat.ChatLog;
import dev.getkrad.domain.inbox.Attention;
import dev.getkrad.domain.sessions.Environment;
import dev.getkrad.domain.support.Lists;
import dev.getkrad.domain.usage.UsageShown;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.stream.Collectors;

public record Contents(
        List<Environment> environments,
        Map<AgentRef, ChatLog> chats,
        Attention attention,
        List<UsageShown> usage,
        List<ListedModels> models,
        Map<String, List<Harness>> detected,
        AgentSettings settings,
        boolean gatewayReady,
        String problem) {

    public static final String THIS_COMPUTER = "";
    public static final Contents EMPTY = new Contents(
            List.of(), Map.of(), Attention.NONE, List.of(), List.of(), Map.of(), AgentSettings.DEFAULT, false, null);

    public Contents {
        environments = List.copyOf(environments);
        chats = Map.copyOf(chats);
        usage = List.copyOf(usage);
        models = List.copyOf(models);
        detected = Map.copyOf(detected);
    }

    public List<Harness> harnesses(Environment environment) {
        String place = environment.local() ? THIS_COMPUTER : environment.name();
        return Harness.available(
                detected.getOrDefault(place, List.of()), settings.custom(), gatewayReady, settings.prefersAcp());
    }

    public List<ModelOffer> offers(Harness harness, String host) {
        List<ListedModels> own = models.stream().filter(listed -> listed.harness().equals(harness))
                .collect(Collectors.toList());
        List<ListedModels> here = own.stream().filter(listed -> Objects.equals(listed.host(), host))
                .collect(Collectors.toList());
        List<ModelOffer> offers = (here.isEmpty() ? own : here).stream()
                .flatMap(listed -> listed.offers().stream()).distinct().collect(Collectors.toList());
        return offers.isEmpty()
                ? settings.typedModels().getOrDefault(harness, List.of()).stream().map(ModelOffer::named)
                        .collect(Collectors.toList())
                : offers;
    }

    public Contents withEnvironments(List<Environment> next) {
        return new Contents(
                next, chats, attention, usage, models, detected, settings, gatewayReady, problem);
    }

    public Contents withEnvironment(Environment changed) {
        return withEnvironments(environments.stream()
                .map(known -> known.name().equals(changed.name()) ? changed : known).collect(Collectors.toList()));
    }

    public Contents withChat(ChatLog log) {
        Map<AgentRef, ChatLog> next = new HashMap<>(chats);
        next.put(log.ref(), log);
        return withChats(next);
    }

    public Contents withoutChat(AgentRef ref) {
        Map<AgentRef, ChatLog> next = new HashMap<>(chats);
        next.remove(ref);
        return withChats(next);
    }

    private Contents withChats(Map<AgentRef, ChatLog> next) {
        return new Contents(
                environments, next, attention, usage, models, detected, settings, gatewayReady, problem);
    }

    public Contents withAttention(Attention next) {
        return new Contents(environments, chats, next, usage, models, detected, settings, gatewayReady, problem);
    }

    public Contents withUsage(UsageShown shown) {
        List<UsageShown> next = Lists.with(Lists.without(usage, known -> known.isSameSource(shown)), shown);
        return new Contents(
                environments, chats, attention, next, models, detected, settings, gatewayReady, problem);
    }

    public Contents withModels(ListedModels listed) {
        List<ListedModels> next = Lists.with(
                Lists.without(models, known -> known.harness().equals(listed.harness())
                        && Objects.equals(known.host(), listed.host())),
                listed);
        return new Contents(environments, chats, attention, usage, next, detected, settings, gatewayReady, problem);
    }

    public Contents withDetected(String place, List<Harness> agents) {
        Map<String, List<Harness>> next = new HashMap<>(detected);
        next.put(place, List.copyOf(agents));
        return new Contents(environments, chats, attention, usage, models, next, settings, gatewayReady, problem);
    }

    public Contents withSettings(AgentSettings next) {
        return new Contents(environments, chats, attention, usage, models, detected, next, gatewayReady, problem);
    }

    public Contents withGateway(boolean ready) {
        return new Contents(environments, chats, attention, usage, models, detected, settings, ready, problem);
    }

    public Contents withProblem(String next) {
        return new Contents(
                environments, chats, attention, usage, models, detected, settings, gatewayReady, next);
    }
}
