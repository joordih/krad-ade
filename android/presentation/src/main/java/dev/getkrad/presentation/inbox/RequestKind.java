package dev.getkrad.presentation.inbox;

import dev.getkrad.domain.inbox.AskKind;
import dev.getkrad.domain.inbox.AttentionKind;

public enum RequestKind {
    PLAN("Plan"), QUESTION("Question"), LINK("Link"), PERMISSION("Permission"), OTHER("Request"),
    ERROR("Error"), FINISHED("Finished");

    public final String label;

    RequestKind(String label) {
        this.label = label;
    }

    static RequestKind of(AskKind kind) {
        if (kind instanceof AskKind.Plan) {
            return PLAN;
        }
        if (kind instanceof AskKind.Questions) {
            return QUESTION;
        }
        if (kind instanceof AskKind.Link) {
            return LINK;
        }
        return kind instanceof AskKind.Unsupported ? OTHER : PERMISSION;
    }

    static RequestKind of(AttentionKind kind) {
        return switch (kind) {
            case PERMISSION -> PERMISSION;
            case ASK -> QUESTION;
            case ERROR -> ERROR;
            case FINISHED -> FINISHED;
        };
    }
}
