package dev.getkrad.data.convert;

import static org.junit.Assert.assertEquals;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.node.ArrayNode;
import dev.getkrad.domain.agents.AgentChoice;
import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.agents.Harness;
import dev.getkrad.domain.agents.PermissionMode;
import dev.getkrad.domain.inbox.Decision;
import dev.getkrad.domain.inbox.PickedAnswer;
import dev.getkrad.domain.runtime.Action;
import dev.getkrad.protocol.json.JsonCodec;
import java.io.IOException;
import java.io.InputStream;
import java.util.List;
import org.junit.Test;

public final class ActionConverterTest {
    private static final AgentRef CHAT = new AgentRef("demo", 7);
    private static final List<Action> ACTIONS = List.of(
            new Action.Send(CHAT, "Hi"),
            new Action.Queue(CHAT, "Later"),
            new Action.Interrupt(CHAT),
            new Action.SetModel(CHAT, "opus"),
            new Action.SetEffort(CHAT, "high"),
            new Action.SetMode(CHAT, PermissionMode.ACCEPT_EDITS),
            new Action.SetAcpMode(CHAT, "ask"),
            new Action.ShowEarlier(CHAT),
            new Action.Answer(CHAT, 3, Decision.ALLOW_ONCE),
            new Action.Answer(CHAT, 3, new Decision.Deny("No")),
            new Action.Answer(CHAT, 3, new Decision.Choose("once")),
            new Action.Answer(CHAT, 3, new Decision.Answer(List.of(new PickedAnswer("Where?", List.of("Here"))))),
            new Action.Answer(CHAT, 3, new Decision.ApprovePlan(PermissionMode.MANUAL)),
            new Action.OpenSession("demo", 4, 1L),
            new Action.CaptureChanges("demo", 4),
            new Action.RenameSession("demo", 4, "Name"),
            new Action.ToggleSessionMute("demo", 4),
            new Action.OpenNode(CHAT, "New chat", Harness.CLAUDE_CODE, 1L),
            new Action.OpenChat(
                    CHAT, new AgentChoice(Harness.CLAUDE_CODE, "opus", "high", PermissionMode.MANUAL), null),
            new Action.OpenChat(CHAT, AgentChoice.of(Harness.CODEX), "thread-1"),
            new Action.Seen(CHAT),
            new Action.Dismiss(CHAT),
            new Action.ClearHistory(),
            new Action.RefreshUsage());

    private final JsonCodec codec = new JsonCodec();

    private static JsonNode withoutNewIds(JsonNode commands) {
        for (JsonNode command : commands) {
            if (command.at("/start/session/kind").asText().equals("start")) {
                command.withObject("/start/session").remove("from");
            }
        }
        return commands;
    }

    @Test
    public void writesTheCommandsTheServerReads() throws IOException {
        ActionConverter converter = new ActionConverter(codec);
        ArrayNode written = codec.object().putArray("commands");
        ACTIONS.forEach(action -> written.add(converter.command(action)));
        written.add(converter.page(CHAT, 40, 20));
        try (InputStream input = getClass().getResourceAsStream("/commands.json")) {
            JsonNode expected = codec.tree(input.readAllBytes());
            assertEquals(withoutNewIds(expected), withoutNewIds(codec.tree(codec.write(written))));
        }
    }
}
