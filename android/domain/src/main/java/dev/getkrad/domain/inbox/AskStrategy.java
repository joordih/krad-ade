package dev.getkrad.domain.inbox;

import dev.getkrad.domain.agents.Harness;

public interface AskStrategy<K extends AskKind> {
    String title(K kind);

    AskOffer offer(K kind, Harness harness);

    boolean accepts(K kind, Harness harness, Decision decision);

    boolean grants(K kind, Decision decision);
}
