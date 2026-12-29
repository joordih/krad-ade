package dev.getkrad.domain.support;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.function.Predicate;

public final class Lists {
    private Lists() {}

    public static <T> List<T> without(List<T> items, Predicate<? super T> dropped) {
        List<T> kept = new ArrayList<>(items);
        kept.removeIf(dropped);
        return Collections.unmodifiableList(kept);
    }

    public static <T> List<T> with(List<T> items, T item) {
        List<T> next = new ArrayList<>(items.size() + 1);
        next.addAll(items);
        next.add(item);
        return Collections.unmodifiableList(next);
    }

    public static <T> List<T> placed(List<T> items, T item, int index, Predicate<? super T> same) {
        List<T> next = new ArrayList<>(items);
        next.removeIf(same);
        next.add(Math.min(Math.max(index, 0), next.size()), item);
        return Collections.unmodifiableList(next);
    }

    public static <T> List<T> replaced(List<T> items, int index, T item) {
        List<T> next = new ArrayList<>(items);
        next.set(index, item);
        return Collections.unmodifiableList(next);
    }
}
