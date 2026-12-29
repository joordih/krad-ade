package dev.getkrad.domain.inbox;

import dev.getkrad.domain.agents.Harness;
import dev.getkrad.domain.agents.PermissionMode;
import javax.inject.Inject;

public final class PlanStrategy implements AskStrategy<AskKind.Plan> {
    private static final String TITLE = "Ready to review the plan";
    private static final String EMPTY = "The plan is empty. Open it on your computer.";
    private static final Decision DECLINED = new Decision.Deny("The user declined this plan.");

    @Inject
    public PlanStrategy() {}

    @Override
    public String title(AskKind.Plan kind) {
        return TITLE;
    }

    @Override
    public AskOffer offer(AskKind.Plan kind, Harness harness) {
        return kind.text().isBlank()
                ? AskOffer.choice(null, DECLINED).withHandoff(EMPTY)
                : AskOffer.plan(PermissionMode.APPROVABLE, DECLINED);
    }

    @Override
    public boolean accepts(AskKind.Plan kind, Harness harness, Decision decision) {
        return Denials.isExplained(decision)
                || (decision instanceof Decision.ApprovePlan approval
                        && !kind.text().isBlank()
                        && PermissionMode.APPROVABLE.contains(approval.mode()));
    }

    @Override
    public boolean grants(AskKind.Plan kind, Decision decision) {
        return decision instanceof Decision.ApprovePlan;
    }
}
