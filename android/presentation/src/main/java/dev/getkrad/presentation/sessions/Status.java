package dev.getkrad.presentation.sessions;

import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.inbox.AttentionKind;
import dev.getkrad.domain.runtime.Contents;
import dev.getkrad.domain.sessions.AgentState;
import dev.getkrad.domain.sessions.Node;

public enum Status {
    NEEDS_YOU("Needs you"), FAILED("Stopped with an error"), WORKING("Working"), FINISHED("Finished"), IDLE("Idle");

    public final String label;

    Status(String label) {
        this.label = label;
    }

    public static Status of(Contents contents, AgentRef ref, Node node) {
        var log = contents.chats().get(ref);
        if (log != null && !log.asks().isEmpty()) {
            return NEEDS_YOU;
        }
        var raised = contents.attention().waiting().stream()
                .filter(entry -> entry.target().equals(ref)).findFirst();
        if (raised.isPresent() && raised.get().kind() != AttentionKind.FINISHED) {
            return raised.get().kind() == AttentionKind.ERROR ? FAILED : NEEDS_YOU;
        }
        if (log != null ? log.state().working() : node.state() == AgentState.WORKING) {
            return WORKING;
        }
        if (raised.isPresent()) {
            return FINISHED;
        }
        return node.state() == AgentState.WAITING ? NEEDS_YOU : IDLE;
    }
}
