package dev.getkrad.protocol.wire;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.node.ArrayNode;
import com.fasterxml.jackson.databind.node.ObjectNode;
import dev.getkrad.protocol.chat.AgentRefDto;
import dev.getkrad.protocol.json.JsonCodec;
import java.util.List;
import java.util.Map;
import java.util.function.Consumer;

public final class Commands {
    private static final String AREA = "area";
    private static final String VERB = "verb";
    private static final String CHAT = "chat";
    private static final String MODE = "mode";
    private static final String TERMINAL = "terminal";
    private static final String ENVIRONMENT = "environment";
    private static final String SESSION = "session";

    private final JsonCodec codec;

    public Commands(JsonCodec codec) {
        this.codec = codec;
    }

    public record Start(
            String harness, String model, String effort, String mode, String sessionKind, String sessionId) {}

    public JsonNode ping() {
        return area("runtime").put(VERB, "ping");
    }

    public JsonNode send(AgentRefDto chat, String text) {
        return prompted("send", chat, text);
    }

    public JsonNode queue(AgentRefDto chat, String text) {
        return prompted("queue", chat, text);
    }

    private JsonNode prompted(String verb, AgentRefDto chat, String text) {
        ObjectNode command = chat(verb, chat);
        command.putObject("prompt").put("text", text).putArray("mentions");
        return command;
    }

    public JsonNode interrupt(AgentRefDto chat) {
        return chat("interrupt", chat);
    }

    public JsonNode setModel(AgentRefDto chat, String model) {
        return chat("set_model", chat).put("model", model);
    }

    public JsonNode setEffort(AgentRefDto chat, String effort) {
        return chat("set_effort", chat).put("effort", effort);
    }

    public JsonNode setPermissionMode(AgentRefDto chat, String mode) {
        return chat("set_permission_mode", chat).put(MODE, mode);
    }

    public JsonNode setAcpMode(AgentRefDto chat, String mode) {
        return chat("set_acp_mode", chat).put(MODE, mode);
    }

    public JsonNode showEarlier(AgentRefDto chat) {
        return chat("show_earlier", chat);
    }

    public JsonNode page(AgentRefDto chat, int before, int count) {
        return chat("page", chat).put("before", before).put("count", count);
    }

    public JsonNode allow(AgentRefDto chat, long ask) {
        return chat("answer_ask", chat).put("ask", ask).put("answer", "allow");
    }

    public JsonNode deny(AgentRefDto chat, long ask, String message) {
        ObjectNode command = chat("answer_ask", chat).put("ask", ask);
        command.putObject("answer").putObject("deny").put("message", message);
        return command;
    }

    public JsonNode choose(AgentRefDto chat, long ask, String option) {
        ObjectNode command = chat("answer_ask", chat).put("ask", ask);
        command.putObject("answer").put("chosen", option);
        return command;
    }

    public JsonNode answer(AgentRefDto chat, long ask, Map<String, List<String>> answers) {
        ObjectNode command = chat("answer_question", chat).put("ask", ask);
        ArrayNode picked = command.putArray("answers");
        answers.forEach((question, labels) -> {
            ArrayNode chosen = picked.addObject().put("question", question).putArray("labels");
            labels.forEach(chosen::add);
        });
        return command;
    }

    public JsonNode approvePlan(AgentRefDto chat, long ask, String mode) {
        return chat("approve_plan", chat).put("ask", ask).put(MODE, mode);
    }

    public JsonNode openChat(AgentRefDto chat, Start wanted) {
        ObjectNode command = chat("open", chat);
        ObjectNode start = command.putObject("start")
                .put("harness", wanted.harness())
                .put("model", wanted.model())
                .put("effort", wanted.effort())
                .put("permission_mode", wanted.mode());
        start.putNull("mcp_servers");
        start.putObject("acp").putNull(MODE).putNull("effort").putArray("options");
        start.putObject(SESSION).put("kind", wanted.sessionKind()).put("from", wanted.sessionId());
        start.putArray("messages");
        start.putArray("notices");
        return command;
    }

    public JsonNode openSession(String environment, long session, Long group) {
        return session(environment, "open", session,
                edit -> edit.put("group", group).put("name", "").put("shown", true));
    }

    public JsonNode renameSession(String environment, long session, String name) {
        return session(environment, "rename", session, edit -> edit.put("name", name));
    }

    public JsonNode toggleSessionMute(String environment, long session) {
        return session(environment, "toggle_attention", session, edit -> { });
    }

    public JsonNode captureChanges(String environment, long session) {
        ObjectNode command = area("changes").put(ENVIRONMENT, environment).put(SESSION, session);
        command.putObject("act").put(VERB, "capture");
        return command;
    }

    public JsonNode openNode(AgentRefDto chat, String title, String harness, Long group) {
        ObjectNode command = area("node").put(ENVIRONMENT, chat.environment());
        ObjectNode edit = command.putObject("edit").put(VERB, "open");
        edit.putObject("node")
                .put("id", chat.terminal())
                .put("title", title)
                .put("state", "Idle")
                .put("harness", harness)
                .put("group", group)
                .put("text_scale", 1)
                .put("kind", "Chat");
        edit.putObject("place").put("at", "tab").putNull("anchor");
        return command;
    }

    public JsonNode seen(AgentRefDto target) {
        return attention("seen", target);
    }

    public JsonNode dismiss(AgentRefDto target) {
        return attention("dismiss", target);
    }

    public JsonNode clearHistory() {
        return area("attention").put(VERB, "clear_history");
    }

    public JsonNode refreshUsage() {
        return area("usage").put(VERB, "refresh");
    }

    private JsonNode attention(String verb, AgentRefDto target) {
        ObjectNode command = area("attention").put(VERB, verb);
        putRef(command, "target", target);
        return command;
    }

    private JsonNode session(
            String environment, String verb, long session, Consumer<ObjectNode> fields) {
        ObjectNode command = area(SESSION).put(ENVIRONMENT, environment);
        ObjectNode edit = command.putObject("edit").put(VERB, verb).put(SESSION, session);
        fields.accept(edit);
        return command;
    }

    private ObjectNode chat(String verb, AgentRefDto chat) {
        ObjectNode command = area(CHAT).put(VERB, verb);
        putRef(command, CHAT, chat);
        return command;
    }

    private static void putRef(ObjectNode command, String field, AgentRefDto ref) {
        command.putObject(field).put(ENVIRONMENT, ref.environment()).put(TERMINAL, ref.terminal());
    }

    private ObjectNode area(String area) {
        return codec.object().put(AREA, area);
    }
}
