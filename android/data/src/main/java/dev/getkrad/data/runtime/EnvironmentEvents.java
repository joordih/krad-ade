package dev.getkrad.data.runtime;

import dev.getkrad.data.convert.EnvironmentConverter;
import dev.getkrad.domain.runtime.Contents;
import dev.getkrad.domain.sessions.Environment;
import dev.getkrad.domain.support.Lists;
import dev.getkrad.protocol.event.EventDto;
import dev.getkrad.protocol.state.ChangeDto;
import java.util.ArrayList;
import java.util.List;
import javax.inject.Inject;

public final class EnvironmentEvents implements EventStrategy {
    @Inject
    public EnvironmentEvents() {}

    @Override
    public Contents apply(Contents contents, EventDto event) {
        if (event instanceof EventDto.EnvironmentChanged changed) {
            return changed(contents, changed);
        }
        if (event instanceof EventDto.EnvironmentOpened opened) {
            Environment environment = EnvironmentConverter.environment(opened.environment());
            return contents.withEnvironments(
                    Lists.with(without(contents, environment.name()), environment));
        }
        if (event instanceof EventDto.EnvironmentClosed closed) {
            return contents.withEnvironments(without(contents, closed.environment()));
        }
        if (event instanceof EventDto.EnvironmentsOrdered ordered) {
            return contents.withEnvironments(ordered(contents.environments(), ordered.order()));
        }
        return contents;
    }

    private static Contents changed(Contents contents, EventDto.EnvironmentChanged event) {
        for (Environment known : contents.environments()) {
            if (known.name().equals(event.environment())) {
                Environment next = known;
                for (ChangeDto change : event.changes()) {
                    next = EnvironmentConverter.apply(next, change);
                }
                return next.equals(known) ? contents : contents.withEnvironment(next);
            }
        }
        return contents;
    }

    private static List<Environment> without(Contents contents, String name) {
        return Lists.without(contents.environments(), known -> known.name().equals(name));
    }

    private static List<Environment> ordered(List<Environment> environments, List<String> order) {
        List<Environment> next = new ArrayList<>(environments);
        next.sort((left, right) -> Integer.compare(place(order, left), place(order, right)));
        return next;
    }

    private static int place(List<String> order, Environment environment) {
        int index = order.indexOf(environment.name());
        return index < 0 ? order.size() : index;
    }
}
