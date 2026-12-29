package dev.getkrad.presentation.chat;

import dev.getkrad.domain.chat.FileEdit;
import dev.getkrad.presentation.markdown.Block;
import java.util.List;

public sealed interface PartView {
    record Thinking(String text) implements PartView {}

    record Text(List<Block> blocks) implements PartView {
        public Text {
            blocks = List.copyOf(blocks);
        }
    }

    record Tool(String verb, String target, State state, String output, List<FileEdit> edits) implements PartView {
        public enum State {
            RUNNING("Running"), DONE("Done"), FAILED("Failed");

            public final String label;

            State(String label) {
                this.label = label;
            }
        }

        public Tool {
            edits = List.copyOf(edits);
        }

        public boolean hasDetail() {
            return !output.isEmpty() || !edits.isEmpty();
        }
    }

    record Decision(String subject, String verdict) implements PartView {}
}
