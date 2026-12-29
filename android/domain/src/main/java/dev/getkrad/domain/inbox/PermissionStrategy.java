package dev.getkrad.domain.inbox;

import dev.getkrad.domain.agents.Harness;
import javax.inject.Inject;

public final class PermissionStrategy implements AskStrategy<AskKind.Permission> {
    @Inject
    public PermissionStrategy() {}

    @Override
    public String title(AskKind.Permission kind) {
        return ToolTitles.of(kind.tool(), kind.kind(), kind.edit() == null ? kind.summary() : kind.edit().path());
    }

    @Override
    public AskOffer offer(AskKind.Permission kind, Harness harness) {
        return AskOffer.choice(Decision.ALLOW_ONCE, Denials.DECLINED);
    }

    @Override
    public boolean accepts(AskKind.Permission kind, Harness harness, Decision decision) {
        return decision instanceof Decision.AllowOnce || Denials.isExplained(decision);
    }

    @Override
    public boolean grants(AskKind.Permission kind, Decision decision) {
        return !(decision instanceof Decision.Deny);
    }
}
