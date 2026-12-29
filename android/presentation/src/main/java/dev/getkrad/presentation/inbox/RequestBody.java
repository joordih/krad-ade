package dev.getkrad.presentation.inbox;

import dev.getkrad.domain.chat.FileEdit;
import dev.getkrad.domain.inbox.Question;
import dev.getkrad.presentation.markdown.Block;
import java.util.List;

public sealed interface RequestBody {
    record Operation(String text, List<FileEdit> edits) implements RequestBody {
        public Operation {
            edits = List.copyOf(edits);
        }
    }

    record Plan(List<Block> blocks) implements RequestBody {
        public Plan {
            blocks = List.copyOf(blocks);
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
