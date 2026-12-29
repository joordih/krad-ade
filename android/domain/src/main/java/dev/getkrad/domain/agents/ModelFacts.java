package dev.getkrad.domain.agents;

import java.util.List;
import java.util.Optional;

public record ModelFacts(String label, String chosen, List<ModelOffer> offers, List<String> efforts, String effort) {
    private static final String FALLBACK = "Model";

    public static ModelFacts of(
            Harness harness, String chosen, String running, String effort, List<ModelOffer> offers) {
        Optional<ModelOffer> shown = chosen == null
                ? offers.stream().filter(ModelOffer::recommended).findFirst().or(() -> offers.stream().findFirst())
                : offers.stream().filter(offer -> offer.answersTo(chosen)).findFirst();
        String fallback = chosen != null ? chosen : running != null ? running : FALLBACK;
        List<String> efforts = shown.map(ModelOffer::efforts)
                .orElse(harness.equals(Harness.CLAUDE_CODE) ? Effort.CLAUDE : List.of());
        return new ModelFacts(
                shown.map(ModelOffer::name).orElse(fallback),
                shown.map(ModelOffer::value).orElse(chosen),
                List.copyOf(offers),
                efforts,
                effort != null ? effort : shown.map(ModelOffer::defaultEffort).orElse(null));
    }
}
