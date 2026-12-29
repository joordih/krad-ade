package dev.getkrad.domain.connection;

import dev.getkrad.domain.support.Lists;
import java.util.List;
import java.util.Optional;

public record ComputerBook(List<Computer> computers, String active) {
    public static final ComputerBook EMPTY = new ComputerBook(List.of(), null);

    public ComputerBook {
        computers = List.copyOf(computers);
    }

    public Optional<Computer> find(String id) {
        return computers.stream().filter(computer -> computer.id().equals(id)).findFirst();
    }

    public Optional<Computer> current() {
        return find(active).or(() -> computers.stream().findFirst());
    }

    public ComputerBook adding(Computer computer) {
        return new ComputerBook(
                Lists.with(Lists.without(computers, known -> known.id().equals(computer.id())), computer),
                computer.id());
    }

    public ComputerBook removing(String id) {
        List<Computer> left = Lists.without(computers, known -> known.id().equals(id));
        return new ComputerBook(left, id.equals(active) ? null : active);
    }

    public ComputerBook using(String id) {
        return new ComputerBook(computers, id);
    }
}
