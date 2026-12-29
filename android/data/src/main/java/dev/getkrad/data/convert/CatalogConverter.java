package dev.getkrad.data.convert;

import dev.getkrad.domain.agents.AgentChoice;
import dev.getkrad.domain.agents.Harness;
import dev.getkrad.domain.agents.ListedModels;
import dev.getkrad.domain.agents.ModelOffer;
import dev.getkrad.domain.agents.PermissionMode;
import dev.getkrad.domain.inbox.Attention;
import dev.getkrad.domain.inbox.AttentionEntry;
import dev.getkrad.domain.inbox.AttentionKind;
import dev.getkrad.domain.runtime.AgentSettings;
import dev.getkrad.domain.usage.UsageShown;
import dev.getkrad.domain.usage.UsageWindow;
import dev.getkrad.protocol.state.AttentionDto;
import dev.getkrad.protocol.state.ListedModelsDto;
import dev.getkrad.protocol.state.SettingsDto;
import dev.getkrad.protocol.state.UsageShownDto;
import java.time.DateTimeException;
import java.time.Duration;
import java.time.Instant;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;

public final class CatalogConverter {
    private static final String LIMIT = "Limit";
    private static final Map<String, String> SPANS = Map.of(
            "five_hours", "5 hours", "weekly", "Weekly", "monthly", "Monthly", "rolling", "Rolling");
    private static final Map<String, String> FAILURES = Map.of(
            "signed_out", "Signed out",
            "no_subscription", "No subscription",
            "rate_limited", "Asked too often",
            "unreachable", "Could not reach the provider");
    private static final String UNREADABLE = "Could not read the limits";
    private static final String WAITING = "Waiting for a reading";

    private CatalogConverter() {}

    public static List<Harness> harnesses(List<String> agents) {
        return agents.stream().map(Harness::new).collect(Collectors.toList());
    }

    public static ListedModels models(ListedModelsDto dto) {
        List<ModelOffer> offers = dto.models().stream()
                .map(offer -> new ModelOffer(
                        offer.value(),
                        offer.name() == null ? offer.value() : offer.name(),
                        offer.description(),
                        offer.efforts(),
                        offer.defaultEffort(),
                        offer.recommended(),
                        offer.aliases()))
                .collect(Collectors.toList());
        return new ListedModels(EnvironmentConverter.host(dto.host()), new Harness(dto.harness()), offers);
    }

    public static Attention attention(AttentionDto dto) {
        if (dto == null) {
            return Attention.NONE;
        }
        List<AttentionEntry> newestFirst = new ArrayList<>(
                dto.history().stream().map(CatalogConverter::attention).collect(Collectors.toList()));
        Collections.reverse(newestFirst);
        return new Attention(dto.waiting().stream().map(CatalogConverter::attention)
                .collect(Collectors.toList()), newestFirst);
    }

    public static AttentionEntry attention(AttentionDto.Entry dto) {
        return new AttentionEntry(
                ChatConverter.ref(dto.target()),
                Enums.named(AttentionKind.class, dto.kind(), AttentionKind.ASK),
                dto.title(),
                instant(dto.at()));
    }

    private static Instant instant(String text) {
        try {
            return text == null ? Instant.now() : Instant.parse(text);
        } catch (DateTimeException unreadable) {
            return Instant.now();
        }
    }

    public static UsageShown usage(UsageShownDto dto) {
        UsageShownDto.Reading reading = dto.reading();
        UsageShownDto.Failed failed = reading == null ? null : reading.failed();
        UsageShownDto.Plan plan = reading == null ? null : failed == null ? reading.fresh() : failed.last();
        return new UsageShown(
                EnvironmentConverter.host(dto.host()),
                new Harness(dto.harness()),
                plan == null ? null : plan.plan(),
                plan == null ? List.of() : plan.windows().stream().map(CatalogConverter::window)
                        .collect(Collectors.toList()),
                problem(dto, failed));
    }

    private static String problem(UsageShownDto dto, UsageShownDto.Failed failed) {
        if (dto.note() != null) {
            return switch (dto.note().name()) {
                case "starting" -> "Starting";
                case "host_not_ready" -> "The machine is not ready";
                case "broken" -> dto.note().value().asText("The reader stopped");
                default -> null;
            };
        }
        if (failed != null) {
            return failed.reason() == null
                    ? UNREADABLE : FAILURES.getOrDefault(failed.reason().name(), UNREADABLE);
        }
        return dto.reading() == null ? WAITING : null;
    }

    private static UsageWindow window(UsageShownDto.Window dto) {
        Instant resets = dto.resetsAt() == null ? null : Instant.ofEpochSecond(dto.resetsAt().longValue());
        return new UsageWindow(span(dto.span()), dto.scope(), (int) Math.round(dto.used()), resets, dto.limited());
    }

    private static String span(UsageShownDto.Tag span) {
        if (span == null) {
            return LIMIT;
        }
        return switch (span.name()) {
            case "named" -> span.value().asText(LIMIT);
            case "lasting" -> lasting(Duration.ofSeconds(span.value().path("secs").asLong()));
            default -> SPANS.getOrDefault(span.name(), LIMIT);
        };
    }

    private static String lasting(Duration length) {
        if (length.toDays() > 0) {
            return length.toDays() + (length.toDays() == 1 ? " day" : " days");
        }
        return length.toHours() > 0 ? length.toHours() + " h" : length.toMinutes() + " min";
    }

    public static AgentSettings settings(SettingsDto dto) {
        if (dto == null) {
            return AgentSettings.DEFAULT;
        }
        Map<Harness, AgentChoice> defaults = new HashMap<>();
        dto.chatDefaults().forEach((id, choice) -> defaults.put(new Harness(id), new AgentChoice(
                new Harness(id), choice.model(), choice.effort(), PermissionMode.of(choice.mode()).orElse(null))));
        Map<String, String> preferred = dto.preferences() == null ? Map.of() : dto.preferences().defaults();
        preferred.forEach((id, model) -> {
            Harness harness = new Harness(id);
            AgentChoice known = defaults.getOrDefault(harness, AgentChoice.of(harness));
            defaults.put(harness, new AgentChoice(harness, model, known.effort(), known.mode()));
        });
        Map<Harness, List<String>> typed = new HashMap<>();
        dto.harnessModels().forEach((id, models) -> typed.put(new Harness(id), models));
        List<SettingsDto.Agent> agents = dto.acp() == null ? List.of()
                : dto.acp().agents().stream().filter(agent -> agent.id() != null).collect(Collectors.toList());
        Map<Harness, String> names = new HashMap<>();
        agents.stream().filter(agent -> agent.name() != null)
                .forEach(agent -> names.put(Harness.acp(agent.id()), agent.name()));
        return new AgentSettings(
                dto.defaultHarness() == null ? Harness.CLAUDE_CODE : new Harness(dto.defaultHarness()).forChat(),
                dto.prefersAcp(),
                agents.stream().map(agent -> Harness.acp(agent.id())).collect(Collectors.toList()),
                defaults,
                typed,
                names);
    }
}
