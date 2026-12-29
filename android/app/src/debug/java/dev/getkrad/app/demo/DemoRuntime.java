package dev.getkrad.app.demo;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.node.ObjectNode;
import dev.getkrad.protocol.json.JsonCodec;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Consumer;

final class DemoRuntime {
    interface Clock {
        void later(Runnable step, long millis);
    }

    private static final long PIECE_MILLIS = 60;
    private static final int LAST = 99;
    private static final Map<Long, Integer> SCRIPTED = Map.of(1L, 26, 2L, 2, 3L, 2, 4L, 2, 5L, 2);
    private static final List<String> ANSWER = List.of(
            "This is ", "the demo, ", "so nothing ", "runs on a computer.\n\n", "A real agent ", "would answer ",
            "here with **Markdown**, ", "code and tool activity:\n\n", "```kotlin\n", "val ready = true\n", "```\n");

    private final JsonCodec codec;
    private final Consumer<ObjectNode> publish;
    private final Clock clock;
    private final Map<Long, Integer> lengths = new HashMap<>(SCRIPTED);
    private final Map<Long, ObjectNode> states = new HashMap<>();
    private final Map<Long, Integer> turns = new HashMap<>();
    private JsonNode group;
    private long opened;

    DemoRuntime(JsonCodec codec, Consumer<ObjectNode> publish, Clock clock) {
        this.codec = codec;
        this.publish = publish;
        this.clock = clock;
    }

    void take(JsonNode command) {
        switch (command.path("area").asText()) {
            case "chat" -> chat(command);
            case "session" -> session(command.path("edit"));
            case "node" -> node(command.path("edit").path("node"));
            case "attention" -> attention(command);
            default -> { }
        }
    }

    private void chat(JsonNode command) {
        JsonNode chat = command.path("chat");
        long id = chat.path("terminal").asLong();
        switch (command.path("verb").asText()) {
            case "open" -> open(chat, command.path("start"));
            case "send", "queue" -> answer(chat, command.path("prompt").path("text").asText());
            case "interrupt" -> {
                turns.merge(id, 1, Integer::sum);
                show(chat, state(id).put("working", false));
            }
            case "set_model" -> show(chat, state(id).put("chosen_model", command.path("model").asText()));
            case "set_effort" -> show(chat, state(id).put("effort", command.path("effort").asText()));
            case "set_permission_mode" ->
                    show(chat, state(id).put("permission_mode", command.path("mode").asText()));
            case "answer_ask", "answer_question", "approve_plan" -> settle(chat, command.path("ask").asLong());
            default -> { }
        }
    }

    private ObjectNode state(long id) {
        return states.computeIfAbsent(id, missing -> codec.object()
                .put("harness", "ClaudeCode").put("alive", true).put("working", false).put("chosen_model", "opus")
                .put("effort", "high").put("permission_mode", "manual"));
    }

    private void open(JsonNode chat, JsonNode start) {
        long id = chat.path("terminal").asLong();
        if (!lengths.containsKey(id)) {
            lengths.put(id, 0);
            ObjectNode state = state(id);
            state.set("harness", start.path("harness"));
            state.set("chosen_model", start.path("model"));
            state.set("effort", start.path("effort"));
            state.set("permission_mode", start.path("permission_mode"));
            ObjectNode opened = event("chat_opened", chat);
            opened.set("state", state.deepCopy());
            publish.accept(opened);
        }
    }

    private void show(JsonNode chat, ObjectNode state) {
        ObjectNode changed = event("chat_state", chat);
        changed.set("state", state.deepCopy());
        publish.accept(changed);
    }

    private void answer(JsonNode chat, String prompt) {
        long id = chat.path("terminal").asLong();
        int turn = turns.merge(id, 1, Integer::sum);
        int index = lengths.merge(id, 2, Integer::sum) - 1;
        message("chat_message_added", chat, index - 1, "user", prompt, false);
        show(chat, state(id).put("working", true));
        message("chat_message_added", chat, index, "assistant", "", true);
        for (int piece = 0; piece < ANSWER.size(); piece++) {
            String text = ANSWER.get(piece);
            clock.later(() -> {
                if (turns.get(id) == turn) {
                    publish.accept(event("chat_message_appended", chat).put("index", index).put("text", text));
                }
            }, PIECE_MILLIS * (piece + 1));
        }
        clock.later(() -> {
            if (turns.get(id) == turn) {
                message("chat_message_changed", chat, index, "assistant", String.join("", ANSWER), false);
                show(chat, state(id).put("working", false));
            }
        }, PIECE_MILLIS * (ANSWER.size() + 1));
    }

    private void message(
            String type, JsonNode chat, int index, String speaker, String text, boolean running) {
        ObjectNode event = event(type, chat).put("index", index);
        ObjectNode message = event.putObject("message")
                .put("speaker", speaker).put("text", text).put("running", running);
        if (!text.isEmpty()) {
            message.putArray("parts").addObject().put("text", text);
        }
        publish.accept(event);
    }

    private void settle(JsonNode chat, long ask) {
        publish.accept(event("chat_ask_settled", chat).put("ask", ask));
        leave(chat);
    }

    private void attention(JsonNode command) {
        if (command.path("verb").asText().equals("clear_history")) {
            publish.accept(codec.object().put("type", "attention_history_cleared"));
        } else {
            leave(command.path("target"));
        }
    }

    private void leave(JsonNode target) {
        ObjectNode left = codec.object().put("type", "attention_left");
        left.set("target", target);
        publish.accept(left);
    }

    private void session(JsonNode edit) {
        if (edit.path("verb").asText().equals("open")) {
            group = edit.path("group");
            opened = 0;
        }
        place(edit.path("session").asLong(), edit.path("name").asText());
    }

    private void place(long session, String name) {
        ObjectNode changed = changed();
        ObjectNode change = changed.withArray("changes").addObject().put("change", "session").put("index", LAST);
        ObjectNode shown = change.putObject("session").put("id", session).put("name", name);
        shown.set("group", group);
        if (opened > 0) {
            shown.put("last_chat", opened).putObject("tabs").putArray("tabs").addObject()
                    .putArray("tiles").addObject().put("id", opened);
        }
        publish.accept(changed);
    }

    private void node(JsonNode node) {
        opened = node.path("id").asLong();
        ObjectNode changed = changed();
        ObjectNode change = changed.withArray("changes").addObject().put("change", "node").put("index", LAST);
        change.set("node", node);
        changed.withArray("changes").addObject().put("change", "next_id").put("next", opened + 1);
        publish.accept(changed);
    }

    private ObjectNode changed() {
        return codec.object().put("type", "environment_changed").put("environment", "demo");
    }

    private ObjectNode event(String type, JsonNode chat) {
        ObjectNode event = codec.object().put("type", type);
        event.set("chat", chat);
        return event;
    }
}
