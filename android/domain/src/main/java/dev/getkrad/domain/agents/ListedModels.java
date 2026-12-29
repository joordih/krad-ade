package dev.getkrad.domain.agents;

import java.util.List;

public record ListedModels(String host, Harness harness, List<ModelOffer> offers) {
    public ListedModels {
        offers = List.copyOf(offers);
    }
}
