package dev.getkrad.data.runtime;

import dev.getkrad.domain.runtime.Contents;
import dev.getkrad.protocol.event.EventDto;

public interface EventStrategy {
    Contents apply(Contents contents, EventDto event);
}
