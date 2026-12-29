package dev.getkrad.domain.support;

import java.util.Objects;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.function.Consumer;

public final class ObservableValue<T> implements Observable<T> {
    private final CopyOnWriteArrayList<Consumer<? super T>> observers = new CopyOnWriteArrayList<>();
    private volatile T value;

    public ObservableValue(T initial) {
        value = Objects.requireNonNull(initial);
    }

    @Override
    public T current() {
        return value;
    }

    public void set(T next) {
        value = Objects.requireNonNull(next);
        for (Consumer<? super T> observer : observers) {
            observer.accept(next);
        }
    }

    @Override
    public Subscription observe(Consumer<? super T> observer) {
        observers.add(observer);
        observer.accept(value);
        return () -> observers.remove(observer);
    }
}
