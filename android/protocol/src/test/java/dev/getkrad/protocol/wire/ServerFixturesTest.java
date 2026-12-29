package dev.getkrad.protocol.wire;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import com.fasterxml.jackson.databind.JsonNode;
import dev.getkrad.protocol.chat.AnswerPartDto;
import dev.getkrad.protocol.chat.AskKindDto;
import dev.getkrad.protocol.chat.MessageDto;
import dev.getkrad.protocol.event.EventDto;
import dev.getkrad.protocol.json.JsonCodec;
import dev.getkrad.protocol.state.ChangeDto;
import dev.getkrad.protocol.state.SnapshotDto;
import java.io.IOException;
import java.io.InputStream;
import java.util.ArrayList;
import java.util.List;
import org.junit.Test;

public final class ServerFixturesTest {
    private final JsonCodec codec = new JsonCodec();
    private final Frames frames = new Frames(codec);

    private JsonNode fixture(String name) throws IOException {
        try (InputStream input = getClass().getResourceAsStream("/wire/" + name)) {
            return codec.tree(input.readAllBytes());
        }
    }

    private ServerMessage received(JsonNode message) throws IOException {
        return frames.decode(frames.encode(message)).orElseThrow();
    }

    private List<EventDto> events() throws IOException {
        List<EventDto> events = new ArrayList<>();
        for (JsonNode message : fixture("messages.json")) {
            if (received(message) instanceof ServerMessage.Event event) {
                events.add(event.event());
            }
        }
        return events;
    }

    private <T> List<T> events(Class<T> type) throws IOException {
        return events().stream().filter(type::isInstance).map(type::cast).toList();
    }

    @Test
    public void readsTheWholeSnapshot() throws IOException {
        SnapshotDto snapshot = ((ServerMessage.Snapshot) received(fixture("snapshot.json"))).snapshot();
        assertEquals(5, snapshot.chats().size());
        assertEquals(5, snapshot.environments().get(0).nodes().size());
        assertEquals(List.of(2L, 3L), snapshot.environments().get(0).sessions().get(1).terminals());
        assertEquals(4, snapshot.attention().waiting().size());
        assertEquals("Max", snapshot.usage().shown().get(0).reading().fresh().plan());
        assertEquals(3, snapshot.models().listed().get(0).models().size());
        assertTrue(snapshot.hosts().local().get(0).isNative());
        assertTrue(snapshot.chats().get(1).asks().get(0).kind() instanceof AskKindDto.Plan);
        assertTrue(snapshot.chats().get(2).asks().get(0).kind() instanceof AskKindDto.Permission);
        assertTrue(snapshot.chats().get(3).asks().get(0).kind() instanceof AskKindDto.Questions);
    }

    @Test
    public void readsToolsOutputsAndTheChecklist() throws IOException {
        SnapshotDto snapshot = ((ServerMessage.Snapshot) received(fixture("snapshot.json"))).snapshot();
        List<MessageDto> messages = snapshot.chats().get(0).tail().messages();
        MessageDto last = messages.get(messages.size() - 1);
        assertEquals("done", last.checklist().get(0).status());
        assertEquals("Edited", last.outputs().get("t2").text());
        assertEquals(4, ((AnswerPartDto.Tool) last.parts().get(2)).call().edits().get(0).lines().size());
    }

    @Test
    public void knowsEveryEventItFollows() throws IOException {
        List<EventDto> events = events();
        assertEquals(26, events.size());
        assertTrue(events.stream().noneMatch(EventDto.Unknown.class::isInstance));
        assertEquals(77, events(EventDto.Pong.class).get(0).request());
        assertEquals("ask", events(EventDto.ChatStateChanged.class).get(0).state().acp().modes().current());
        List<EventDto.Asked> asked = events(EventDto.Asked.class);
        assertTrue(asked.get(0).kind() instanceof AskKindDto.AcpPermission);
        assertTrue(asked.get(1).kind() instanceof AskKindDto.Link);
        List<ChangeDto> changes = events(EventDto.EnvironmentChanged.class).get(0).changes();
        assertEquals(1, changes.stream().filter(ChangeDto.Unknown.class::isInstance).count());
    }

    @Test
    public void readsAnswers() throws IOException {
        List<ServerMessage> answers = new ArrayList<>();
        for (JsonNode message : fixture("messages.json")) {
            ServerMessage read = received(message);
            if (!(read instanceof ServerMessage.Event)) {
                answers.add(read);
            }
        }
        assertEquals(2, ((ServerMessage.Page) answers.get(0)).page().messages().size());
        assertEquals(new ServerMessage.Reply(5, null), answers.get(1));
        assertEquals("No", ((ServerMessage.Reply) answers.get(2)).refusal().message());
        assertEquals("unsupported", ((ServerMessage.Refused) answers.get(3)).code());
        assertEquals("No page", ((ServerMessage.Reply) answers.get(4)).refusal().message());
    }

    @Test
    public void toleratesWhatNewerServersAdd() throws IOException {
        JsonNode event = codec.tree(("{\"type\":\"feed\",\"feed\":\"event\",\"seq\":4,\"new\":1,"
                + "\"kind\":{\"type\":\"brand_new\",\"x\":{}}}").getBytes());
        assertTrue(((ServerMessage.Event) received(event)).event() instanceof EventDto.Unknown);
        JsonNode other = codec.tree("{\"type\":\"later\"}".getBytes());
        assertTrue(received(other) instanceof ServerMessage.Other);
        JsonNode ask = codec.tree("{\"new_kind\":{\"a\":1}}".getBytes());
        assertEquals(new AskKindDto.Unknown("new_kind"), codec.read(ask, AskKindDto.class));
    }

    @Test
    public void anOldWelcomeWithoutPermissionsIsStillRead() throws IOException {
        JsonNode message = codec.tree(("{\"type\":\"welcome\",\"protocol\":1,\"revision\":3,\"build\":\"b\","
                + "\"run\":\"r\"}").getBytes());
        Welcome welcome = ((ServerMessage.Welcomed) received(message)).welcome();
        assertTrue(welcome.isCompatible());
        assertFalse(new Welcome(2, 1, 1, "b", "r", null, null).isCompatible());
        assertFalse(new Welcome(1, 99, Welcome.REVISION + 1, "b", "r", null, null).isCompatible());
    }
}
