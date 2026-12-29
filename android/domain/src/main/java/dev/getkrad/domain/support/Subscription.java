package dev.getkrad.domain.support;

public interface Subscription extends AutoCloseable {
    @Override
    void close();
}
