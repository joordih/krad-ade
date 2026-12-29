package dev.getkrad.data.runtime;

import dev.getkrad.data.convert.CatalogConverter;
import dev.getkrad.data.convert.ChatConverter;
import dev.getkrad.domain.runtime.Contents;
import dev.getkrad.protocol.event.EventDto;
import dev.getkrad.protocol.state.AttentionDto;
import javax.inject.Inject;

public final class AttentionEvents implements EventStrategy {
    @Inject
    public AttentionEvents() {}

    @Override
    public Contents apply(Contents contents, EventDto event) {
        if (event instanceof EventDto.AttentionRaised raised) {
            return contents.withAttention(contents.attention().raising(CatalogConverter.attention(
                    new AttentionDto.Entry(raised.target(), raised.kind(), raised.title(), raised.at()))));
        }
        if (event instanceof EventDto.AttentionLeft left) {
            return contents.withAttention(contents.attention().leaving(ChatConverter.ref(left.target())));
        }
        if (event instanceof EventDto.AttentionCleared) {
            return contents.withAttention(contents.attention().forgetting());
        }
        return contents;
    }
}
