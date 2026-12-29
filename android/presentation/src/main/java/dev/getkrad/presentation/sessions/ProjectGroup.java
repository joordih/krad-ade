package dev.getkrad.presentation.sessions;

import java.util.List;

public record ProjectGroup(String environment, Long project, String name, String place, List<ChatRow> chats) {
    public ProjectGroup {
        chats = List.copyOf(chats);
    }

    public String key() {
        return environment + "/" + project;
    }
}
