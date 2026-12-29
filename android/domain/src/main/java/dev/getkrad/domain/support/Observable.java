package dev.getkrad.domain.support;

import java.util.function.Consumer;

public interface Observable<T> {
    T current();

    Subscription observe(Consumer<? super T> observer);
}
