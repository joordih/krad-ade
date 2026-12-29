package dev.getkrad.domain.inbox;

import dev.getkrad.domain.agents.Harness;
import dev.getkrad.domain.inbox.PermissionOption.Grant;
import java.util.List;
import java.util.stream.Collectors;
import javax.inject.Inject;

public final class AcpPermissionStrategy implements AskStrategy<AskKind.AcpPermission> {
    private static final String AMBIGUOUS =
            "This agent offers choices that are not a clear one-time answer. Decide on your computer.";

    @Inject
    public AcpPermissionStrategy() {}

    @Override
    public String title(AskKind.AcpPermission kind) {
        return ToolTitles.of(kind.tool().name(), kind.tool().kind(), kind.tool().target());
    }

    @Override
    public AskOffer offer(AskKind.AcpPermission kind, Harness harness) {
        Decision allow = only(kind, Grant.ALLOW_ONCE);
        AskOffer offer = AskOffer.choice(allow, only(kind, Grant.REJECT_ONCE));
        return allow == null ? offer.withHandoff(AMBIGUOUS) : offer;
    }

    @Override
    public boolean accepts(AskKind.AcpPermission kind, Harness harness, Decision decision) {
        return decision instanceof Decision.Choose
                && (decision.equals(only(kind, Grant.ALLOW_ONCE)) || decision.equals(only(kind, Grant.REJECT_ONCE)));
    }

    @Override
    public boolean grants(AskKind.AcpPermission kind, Decision decision) {
        return !decision.equals(only(kind, Grant.REJECT_ONCE));
    }

    private static Decision only(AskKind.AcpPermission kind, Grant grant) {
        List<PermissionOption> matching =
                kind.options().stream().filter(option -> option.grant() == grant).collect(Collectors.toList());
        if (matching.size() != 1) {
            return null;
        }
        String id = matching.get(0).id();
        boolean shared = kind.options().stream().filter(option -> option.id().equals(id)).count() > 1;
        return shared ? null : new Decision.Choose(id);
    }
}
