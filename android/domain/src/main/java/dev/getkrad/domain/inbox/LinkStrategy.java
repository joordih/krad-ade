package dev.getkrad.domain.inbox;

import dev.getkrad.domain.agents.Harness;
import javax.inject.Inject;

public final class LinkStrategy implements AskStrategy<AskKind.Link> {
    private static final String REASON = "Links open on your computer, where the agent is signed in.";

    @Inject
    public LinkStrategy() {}

    @Override
    public String title(AskKind.Link kind) {
        return kind.agent() + " wants to open a link";
    }

    @Override
    public AskOffer offer(AskKind.Link kind, Harness harness) {
        return AskOffer.choice(null, Denials.DECLINED).withHandoff(REASON);
    }

    @Override
    public boolean accepts(AskKind.Link kind, Harness harness, Decision decision) {
        return Denials.isExplained(decision);
    }

    @Override
    public boolean grants(AskKind.Link kind, Decision decision) {
        return !(decision instanceof Decision.Deny);
    }
}
