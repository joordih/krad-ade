package dev.getkrad.domain.inbox;

import dev.getkrad.domain.agents.PermissionMode;
import java.util.List;

public sealed interface Decision {
    Decision ALLOW_ONCE = new AllowOnce();

    record AllowOnce() implements Decision {}

    record Deny(String message) implements Decision {}

    record Choose(String option) implements Decision {}

    record Answer(List<PickedAnswer> answers) implements Decision {
        public Answer {
            answers = List.copyOf(answers);
        }
    }

    record ApprovePlan(PermissionMode mode) implements Decision {}
}
