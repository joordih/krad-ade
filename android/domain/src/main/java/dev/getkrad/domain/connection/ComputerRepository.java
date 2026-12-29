package dev.getkrad.domain.connection;

import dev.getkrad.domain.support.Observable;

public interface ComputerRepository {
    Observable<ComputerBook> book();

    void save(ComputerBook book);
}
