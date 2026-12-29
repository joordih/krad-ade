package dev.getkrad.presentation.chat;

import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.presentation.inbox.RequestRow;
import dev.getkrad.presentation.sessions.ChatRow;
import dev.getkrad.presentation.shell.LinkView;
import java.util.List;

public record ChatScreen(
        AgentRef chat,
        String title,
        String place,
        LinkView link,
        List<MessageView> messages,
        boolean hasEarlier,
        boolean loadingEarlier,
        boolean loading,
        List<RequestRow> requests,
        List<ChatRow> team,
        List<String> queued,
        List<String> notices,
        String notice,
        Composer composer) {
    static final ChatScreen NONE = new ChatScreen(
            null, "", "", null, List.of(), false, false, false, List.of(), List.of(), List.of(), List.of(), null,
            null);

    public record Composer(
            AgentOptions options, boolean canSend, boolean canSteer, boolean working, boolean sending,
            String blocked, String context) {}

    public ChatScreen {
        messages = List.copyOf(messages);
        requests = List.copyOf(requests);
        team = List.copyOf(team);
        queued = List.copyOf(queued);
        notices = List.copyOf(notices);
    }

    public boolean isOpen() {
        return chat != null;
    }
}
