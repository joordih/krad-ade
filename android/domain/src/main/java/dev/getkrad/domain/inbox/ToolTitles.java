package dev.getkrad.domain.inbox;

import dev.getkrad.domain.chat.ToolKind;

final class ToolTitles {
    private ToolTitles() {}

    static String of(String tool, ToolKind kind, String path) {
        String file = path.substring(Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\')) + 1);
        return switch (kind) {
            case SHELL -> tool + " wants to run a command";
            case EDIT -> tool + " wants to edit " + (file.isEmpty() ? "a file" : file);
            case READ -> tool + " wants to read " + (file.isEmpty() ? "a file" : file);
            case SEARCH -> tool + " wants to search";
            case FETCH -> tool + " wants to fetch a URL";
            case SUBAGENT -> tool + " wants to launch a subagent";
            default -> tool + " wants permission";
        };
    }
}
