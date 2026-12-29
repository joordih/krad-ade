package dev.getkrad.domain.inbox;

import dev.getkrad.domain.chat.FileEdit;
import dev.getkrad.domain.chat.ToolCall;
import dev.getkrad.domain.chat.ToolKind;
import java.util.List;

public sealed interface AskKind {
    record Permission(String tool, ToolKind kind, String summary, String title, FileEdit edit) implements AskKind {}

    record AcpPermission(ToolCall tool, List<PermissionOption> options) implements AskKind {
        public AcpPermission {
            options = List.copyOf(options);
        }
    }

    record Questions(List<Question> questions) implements AskKind {
        public Questions {
            questions = List.copyOf(questions);
        }
    }

    record Plan(String text) implements AskKind {
        public boolean isEmpty() {
            return PlanText.isEmpty(text);
        }

        public boolean hidesText() {
            return PlanText.hidesText(text);
        }
    }

    record Link(String agent, String message, String url) implements AskKind {}

    record Unsupported(String name) implements AskKind {}
}
