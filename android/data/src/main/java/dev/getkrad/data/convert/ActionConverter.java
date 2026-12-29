package dev.getkrad.data.convert;

import com.fasterxml.jackson.databind.JsonNode;
import dev.getkrad.domain.agents.AgentChoice;
import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.inbox.Decision;
import dev.getkrad.domain.runtime.Action;
import dev.getkrad.protocol.chat.AgentRefDto;
import dev.getkrad.protocol.json.JsonCodec;
import dev.getkrad.protocol.wire.Commands;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import javax.inject.Inject;

public final class ActionConverter {
    private static final String START = "start";
    private static final String RESUME = "resume";

    private final Commands commands;

    @Inject
    public ActionConverter(JsonCodec codec) {
        commands = new Commands(codec);
    }

    public JsonNode page(AgentRef chat, int before, int count) {
        return commands.page(ref(chat), before, count);
    }

    public JsonNode command(Action action) {
        if (action instanceof Action.Send send) {
            return commands.send(ref(send.chat()), send.text());
        }
        if (action instanceof Action.Queue queue) {
            return commands.queue(ref(queue.chat()), queue.text());
        }
        if (action instanceof Action.Interrupt interrupt) {
            return commands.interrupt(ref(interrupt.chat()));
        }
        if (action instanceof Action.SetModel set) {
            return commands.setModel(ref(set.chat()), set.model());
        }
        if (action instanceof Action.SetEffort set) {
            return commands.setEffort(ref(set.chat()), set.effort());
        }
        if (action instanceof Action.SetMode set) {
            return commands.setPermissionMode(ref(set.chat()), set.mode().wire);
        }
        if (action instanceof Action.SetAcpMode set) {
            return commands.setAcpMode(ref(set.chat()), set.mode());
        }
        if (action instanceof Action.ShowEarlier show) {
            return commands.showEarlier(ref(show.chat()));
        }
        if (action instanceof Action.Answer answer) {
            return answer(ref(answer.chat()), answer.ask(), answer.decision());
        }
        if (action instanceof Action.OpenChat open) {
            return commands.openChat(ref(open.chat()), start(open.choice(), open.resume()));
        }
        if (action instanceof Action.OpenNode open) {
            return commands.openNode(ref(open.chat()), open.title(), open.harness().id(), open.project());
        }
        return session(action);
    }

    private JsonNode session(Action action) {
        if (action instanceof Action.OpenSession open) {
            return commands.openSession(open.environment(), open.session(), open.project());
        }
        if (action instanceof Action.CaptureChanges capture) {
            return commands.captureChanges(capture.environment(), capture.session());
        }
        if (action instanceof Action.RenameSession rename) {
            return commands.renameSession(rename.environment(), rename.session(), rename.name());
        }
        if (action instanceof Action.ToggleSessionMute toggle) {
            return commands.toggleSessionMute(toggle.environment(), toggle.session());
        }
        if (action instanceof Action.Seen seen) {
            return commands.seen(ref(seen.target()));
        }
        if (action instanceof Action.Dismiss dismiss) {
            return commands.dismiss(ref(dismiss.target()));
        }
        if (action instanceof Action.ClearHistory) {
            return commands.clearHistory();
        }
        return commands.refreshUsage();
    }

    private JsonNode answer(AgentRefDto chat, long ask, Decision decision) {
        if (decision instanceof Decision.Deny deny) {
            return commands.deny(chat, ask, deny.message());
        }
        if (decision instanceof Decision.Choose choose) {
            return commands.choose(chat, ask, choose.option());
        }
        if (decision instanceof Decision.ApprovePlan approve) {
            return commands.approvePlan(chat, ask, approve.mode().wire);
        }
        if (decision instanceof Decision.Answer answer) {
            Map<String, List<String>> picked = new LinkedHashMap<>();
            answer.answers().forEach(known -> picked.put(known.question(), known.labels()));
            return commands.answer(chat, ask, picked);
        }
        return commands.allow(chat, ask);
    }

    private static Commands.Start start(AgentChoice choice, String resume) {
        return new Commands.Start(
                choice.harness().id(),
                choice.model(),
                choice.effort(),
                choice.mode() == null ? null : choice.mode().wire,
                resume == null ? START : RESUME,
                resume == null ? UUID.randomUUID().toString() : resume);
    }

    private static AgentRefDto ref(AgentRef ref) {
        return new AgentRefDto(ref.environment(), ref.terminal());
    }
}
