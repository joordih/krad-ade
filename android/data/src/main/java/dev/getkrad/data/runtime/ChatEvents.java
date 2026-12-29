package dev.getkrad.data.runtime;

import dev.getkrad.data.convert.ChatConverter;
import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.chat.ChatLog;
import dev.getkrad.domain.runtime.Contents;
import dev.getkrad.protocol.chat.AgentRefDto;
import dev.getkrad.protocol.event.EventDto;
import javax.inject.Inject;

public final class ChatEvents implements EventStrategy {
    @Inject
    public ChatEvents() {}

    @Override
    public Contents apply(Contents contents, EventDto event) {
        if (event instanceof EventDto.MessageAppended piece) {
            return contents.withChat(log(contents, piece.chat()).appending(piece.index(), piece.text()));
        }
        if (event instanceof EventDto.MessageChanged changed) {
            return contents.withChat(log(contents, changed.chat())
                    .withMessage(changed.index(), ChatConverter.message(changed.message())));
        }
        if (event instanceof EventDto.MessageAdded added) {
            return contents.withChat(log(contents, added.chat())
                    .withMessage(added.index(), ChatConverter.message(added.message())));
        }
        if (event instanceof EventDto.ChatStateChanged changed) {
            return contents.withChat(
                    log(contents, changed.chat()).withState(ChatConverter.state(changed.state())));
        }
        if (event instanceof EventDto.ChatOpened opened) {
            return contents.withChat(log(contents, opened.chat()).withState(ChatConverter.state(opened.state())));
        }
        if (event instanceof EventDto.MessagesCut cut) {
            return contents.withChat(log(contents, cut.chat()).cutTo(cut.length()));
        }
        if (event instanceof EventDto.MessagesPrepended prepended) {
            return contents.withChat(log(contents, prepended.chat()).shifted(prepended.count()));
        }
        if (event instanceof EventDto.Asked asked) {
            return contents.withChat(log(contents, asked.chat())
                    .asking(ChatConverter.ask(asked.chat(), asked.ask(), asked.kind())));
        }
        if (event instanceof EventDto.AskSettled settled) {
            return contents.withChat(log(contents, settled.chat()).settled(settled.ask()));
        }
        if (event instanceof EventDto.ChatClosed closed) {
            return contents.withoutChat(ChatConverter.ref(closed.chat()));
        }
        return contents;
    }

    private static ChatLog log(Contents contents, AgentRefDto chat) {
        AgentRef ref = ChatConverter.ref(chat);
        ChatLog known = contents.chats().get(ref);
        return known == null ? ChatLog.empty(ref) : known;
    }
}
