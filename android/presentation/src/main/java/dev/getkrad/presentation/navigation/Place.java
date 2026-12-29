package dev.getkrad.presentation.navigation;

import dev.getkrad.domain.support.Lists;
import java.util.EnumMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;

public record Place(Section section, Map<Section, List<Route>> stacks, List<Tool> tools) {
    public static final Place START = new Place(Section.HOME, Map.of(), List.of());

    public Place {
        stacks = Map.copyOf(stacks);
        tools = List.copyOf(tools);
    }

    public Optional<Route> route() {
        return last(stack());
    }

    public Optional<Tool> tool() {
        return last(tools);
    }

    public boolean canGoBack() {
        return !tools.isEmpty() || !stack().isEmpty() || section != Section.HOME;
    }

    private List<Route> stack() {
        return stacks.getOrDefault(section, List.of());
    }

    Place going(Section next) {
        return new Place(next, stacks, List.of());
    }

    Place showing(Route route) {
        return withStack(List.of(route));
    }

    Place pushing(Route route) {
        return route().filter(route::equals).isPresent() ? this : withStack(Lists.with(stack(), route));
    }

    Place using(Tool tool) {
        return new Place(section, stacks, Lists.with(Lists.without(tools, known -> known == tool), tool));
    }

    Place withoutTools() {
        return new Place(section, stacks, List.of());
    }

    Place withoutRoutes() {
        return new Place(section, Map.of(), tools);
    }

    Place back() {
        if (!tools.isEmpty()) {
            return new Place(section, stacks, tools.subList(0, tools.size() - 1));
        }
        List<Route> stack = stack();
        return stack.isEmpty() ? going(Section.HOME) : withStack(stack.subList(0, stack.size() - 1));
    }

    private Place withStack(List<Route> stack) {
        Map<Section, List<Route>> next = new EnumMap<>(Section.class);
        next.putAll(stacks);
        next.put(section, List.copyOf(stack));
        return new Place(section, next, tools);
    }

    private static <T> Optional<T> last(List<T> items) {
        return items.isEmpty() ? Optional.empty() : Optional.of(items.get(items.size() - 1));
    }
}
