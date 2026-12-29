package dev.getkrad.data.convert;

import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.agents.Harness;
import dev.getkrad.domain.chat.AcpMode;
import dev.getkrad.domain.chat.AnswerPart;
import dev.getkrad.domain.chat.ChatLog;
import dev.getkrad.domain.chat.ChatMessage;
import dev.getkrad.domain.chat.ChatState;
import dev.getkrad.domain.chat.ChecklistItem;
import dev.getkrad.domain.chat.EditLine;
import dev.getkrad.domain.chat.FileEdit;
import dev.getkrad.domain.chat.LineChange;
import dev.getkrad.domain.chat.ToolCall;
import dev.getkrad.domain.chat.ToolKind;
import dev.getkrad.domain.chat.ToolOutput;
import dev.getkrad.domain.inbox.Ask;
import dev.getkrad.domain.inbox.AskKind;
import dev.getkrad.domain.inbox.PermissionOption;
import dev.getkrad.domain.inbox.Question;
import dev.getkrad.protocol.chat.AgentRefDto;
import dev.getkrad.protocol.chat.AnswerPartDto;
import dev.getkrad.protocol.chat.AskKindDto;
import dev.getkrad.protocol.chat.ChatStateDto;
import dev.getkrad.protocol.chat.ChatSummaryDto;
import dev.getkrad.protocol.chat.FileEditDto;
import dev.getkrad.protocol.chat.MessageDto;
import dev.getkrad.protocol.chat.ToolCallDto;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.stream.Collectors;

public final class ChatConverter {
    private static final String IN_PROGRESS = "in_progress";

    private ChatConverter() {}

    public static AgentRef ref(AgentRefDto dto) {
        return new AgentRef(dto.environment(), dto.terminal());
    }

    public static ChatLog log(ChatSummaryDto dto) {
        AgentRef ref = ref(dto.tail().chat());
        List<Ask> asks = dto.asks().stream().map(ask -> ask(ask.chat(), ask.id(), ask.kind()))
                .collect(Collectors.toList());
        return new ChatLog(ref, state(dto.state()), dto.tail().from(), messages(dto.tail().messages()), asks);
    }

    public static List<ChatMessage> messages(List<MessageDto> messages) {
        return messages.stream().map(ChatConverter::message).collect(Collectors.toList());
    }

    public static ChatState state(ChatStateDto dto) {
        ChatStateDto.Modes modes = dto.acp() == null ? null : dto.acp().modes();
        List<AcpMode> offered = modes == null ? List.of() : modes.available().stream()
                .filter(mode -> mode.id() != null)
                .map(mode -> new AcpMode(mode.id(), mode.name() == null ? mode.id() : mode.name()))
                .collect(Collectors.toList());
        return new ChatState(
                dto.harness() == null ? Harness.CLAUDE_CODE : new Harness(dto.harness()),
                dto.working(),
                dto.alive() || dto.isStarting(),
                dto.resume(),
                dto.model(),
                dto.chosenModel(),
                dto.effort(),
                dto.permissionMode(),
                dto.context() == null ? null : dto.context().tokens(),
                dto.context() == null ? null : dto.context().window(),
                dto.queued().stream().map(ChatStateDto.Prompt::text).collect(Collectors.toList()),
                dto.problem(),
                dto.notices(),
                dto.earlier(),
                offered,
                modes == null ? null : modes.current());
    }

    public static ChatMessage message(MessageDto dto) {
        List<ChecklistItem> checklist = dto.checklist().stream()
                .map(item -> new ChecklistItem(item.text(), status(item.status()))).collect(Collectors.toList());
        Map<String, ToolOutput> outputs = new HashMap<>();
        dto.outputs().forEach((id, output) -> outputs.put(id, new ToolOutput(output.text(), output.failure())));
        List<AnswerPart> parts = dto.parts().stream().flatMap(part -> part(part).stream()).collect(Collectors.toList());
        return new ChatMessage(
                dto.isFromUser(), dto.text(), parts, dto.error(), dto.running(), checklist, outputs);
    }

    private static ChecklistItem.Status status(String wire) {
        return IN_PROGRESS.equals(wire)
                ? ChecklistItem.Status.ACTIVE
                : Enums.named(ChecklistItem.Status.class, wire, ChecklistItem.Status.PENDING);
    }

    private static Optional<AnswerPart> part(AnswerPartDto dto) {
        if (dto instanceof AnswerPartDto.Thinking thinking) {
            return Optional.of(new AnswerPart.Thinking(thinking.text()));
        }
        if (dto instanceof AnswerPartDto.Text text) {
            return Optional.of(new AnswerPart.Text(text.text()));
        }
        if (dto instanceof AnswerPartDto.Tool tool) {
            return Optional.of(new AnswerPart.Tool(tool(tool.call())));
        }
        if (dto instanceof AnswerPartDto.Asked asked) {
            return Optional.of(new AnswerPart.Decision(asked.subject(), asked.verdict()));
        }
        return Optional.empty();
    }

    private static ToolCall tool(ToolCallDto dto) {
        return new ToolCall(
                dto.id(), dto.name(), Enums.named(ToolKind.class, dto.kind(), ToolKind.OTHER), dto.summary(),
                dto.edits().stream().map(ChatConverter::edit).collect(Collectors.toList()));
    }

    private static FileEdit edit(FileEditDto dto) {
        return new FileEdit(dto.path(), dto.lines().stream()
                .map(line -> new EditLine(Enums.named(LineChange.class, line.change(), LineChange.KEPT), line.text()))
                .collect(Collectors.toList()));
    }

    public static Ask ask(AgentRefDto chat, long id, AskKindDto kind) {
        return new Ask(ref(chat), id, kind(kind));
    }

    private static AskKind kind(AskKindDto dto) {
        if (dto instanceof AskKindDto.Permission permission) {
            return new AskKind.Permission(
                    permission.tool(),
                    Enums.named(ToolKind.class, permission.kind(), ToolKind.OTHER),
                    permission.summary(),
                    permission.title(),
                    permission.edit() == null ? null : edit(permission.edit()));
        }
        if (dto instanceof AskKindDto.AcpPermission permission) {
            return new AskKind.AcpPermission(tool(permission.tool()), permission.options().stream()
                    .map(option -> new PermissionOption(
                            option.id(),
                            option.name() == null ? option.id() : option.name(),
                            Enums.named(PermissionOption.Grant.class, option.kind(), PermissionOption.Grant.UNKNOWN)))
                    .collect(Collectors.toList()));
        }
        if (dto instanceof AskKindDto.Questions questions) {
            return new AskKind.Questions(questions.questions().stream().map(ChatConverter::question)
                    .collect(Collectors.toList()));
        }
        if (dto instanceof AskKindDto.Plan plan) {
            return new AskKind.Plan(plan.text());
        }
        if (dto instanceof AskKindDto.Link link) {
            return new AskKind.Link(link.agent(), link.message(), link.url());
        }
        return new AskKind.Unsupported(dto instanceof AskKindDto.Unknown unknown ? unknown.tag() : "");
    }

    private static Question question(AskKindDto.Question dto) {
        return new Question(dto.text(), dto.header(), dto.options().stream()
                .map(option -> new Question.Option(option.label(), option.description()))
                .collect(Collectors.toList()), dto.many());
    }
}
