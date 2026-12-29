package dev.getkrad.presentation.inbox;

import dev.getkrad.domain.chat.FileEdit;
import dev.getkrad.domain.inbox.Ask;
import dev.getkrad.domain.inbox.AskKind;
import dev.getkrad.domain.inbox.AskRef;
import dev.getkrad.domain.inbox.Question;
import java.util.List;

public sealed interface RequestBody {
    record Operation(String text, List<FileEdit> edits) implements RequestBody {
        public Operation {
            edits = List.copyOf(edits);
        }
    }

    record Plan(long generation, AskRef request, String text) implements RequestBody {
        boolean shows(long wanted, Ask ask) {
            return generation == wanted && request.equals(ask.ref())
                    && ask.kind() instanceof AskKind.Plan plan && plan.text().equals(text);
        }
    }

    record Questions(List<QuestionView> questions) implements RequestBody {
        public Questions {
            questions = List.copyOf(questions);
        }
    }

    record QuestionView(Question question, List<String> picked) {
        public QuestionView {
            picked = List.copyOf(picked);
        }
    }
}
