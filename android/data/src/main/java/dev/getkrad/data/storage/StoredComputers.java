package dev.getkrad.data.storage;

import android.content.SharedPreferences;
import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.node.ArrayNode;
import com.fasterxml.jackson.databind.node.ObjectNode;
import dev.getkrad.domain.connection.Computer;
import dev.getkrad.domain.connection.ComputerBook;
import dev.getkrad.domain.connection.ComputerRepository;
import dev.getkrad.domain.support.Observable;
import dev.getkrad.domain.support.ObservableValue;
import dev.getkrad.protocol.json.JsonCodec;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;

public final class StoredComputers implements ComputerRepository {
    private static final String BOOK = "computers";
    private static final String ORIGIN = "origin";
    private static final String NAME = "name";
    private static final String MACHINE = "machine";
    private static final String ACTIVE = "active";

    private final SharedPreferences preferences;
    private final JsonCodec codec;
    private final ObservableValue<ComputerBook> book;

    public StoredComputers(SharedPreferences preferences, JsonCodec codec) {
        this.preferences = preferences;
        this.codec = codec;
        book = new ObservableValue<>(read());
    }

    @Override
    public Observable<ComputerBook> book() {
        return book;
    }

    @Override
    public void save(ComputerBook next) {
        try {
            ObjectNode kept = codec.object().put(ACTIVE, next.active());
            ArrayNode computers = kept.putArray(BOOK);
            next.computers().forEach(computer -> computers.addObject()
                    .put(ORIGIN, computer.origin()).put(NAME, computer.name()).put(MACHINE, computer.machine()));
            String json = new String(codec.write(kept), StandardCharsets.UTF_8);
            preferences.edit().putString(BOOK, json).apply();
        } catch (IOException impossible) {
            throw new IllegalStateException("a computer list is always JSON", impossible);
        }
        book.set(next);
    }

    private ComputerBook read() {
        String kept = preferences.getString(BOOK, null);
        if (kept == null) {
            return ComputerBook.EMPTY;
        }
        try {
            JsonNode saved = codec.tree(kept.getBytes(StandardCharsets.UTF_8));
            List<Computer> computers = new ArrayList<>();
            for (JsonNode computer : saved.path(BOOK)) {
                Computer.parse(computer.path(ORIGIN).asText(""))
                        .map(known -> new Computer(known.origin(), computer.path(NAME).asText(known.name()), null)
                                .at(computer.path(MACHINE).textValue()))
                        .ifPresent(computers::add);
            }
            return new ComputerBook(computers, saved.path(ACTIVE).textValue());
        } catch (IOException unreadable) {
            return ComputerBook.EMPTY;
        }
    }
}
