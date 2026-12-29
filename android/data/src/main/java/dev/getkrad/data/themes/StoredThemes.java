package dev.getkrad.data.themes;

import android.util.Log;
import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.node.ObjectNode;
import dev.getkrad.domain.connection.Computer;
import dev.getkrad.domain.support.Observable;
import dev.getkrad.domain.support.ObservableValue;
import dev.getkrad.domain.themes.ComputerThemes;
import dev.getkrad.domain.themes.InvalidTheme;
import dev.getkrad.domain.themes.Theme;
import dev.getkrad.domain.themes.ThemeCatalog;
import dev.getkrad.domain.themes.ThemeKey;
import dev.getkrad.domain.themes.ThemeRepository;
import dev.getkrad.protocol.json.JsonCodec;
import dev.getkrad.protocol.theme.ThemeDto;
import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;
import java.util.function.Predicate;
import java.util.function.UnaryOperator;
import java.util.stream.Collectors;

public final class StoredThemes implements ThemeRepository {
    private static final String TAG = "Krad";
    private static final String FILE = "themes.json";
    private static final String DRAFT = "themes.json.new";
    private static final String IMPORTED = "imported";
    private static final String COMPUTERS = "computers";
    private static final String CHOSEN = "chosen";
    private static final String ACTIVE = "active";
    private static final String THEMES = "themes";
    private static final String SOURCE = "source";
    private static final String COMPUTER = "computer";
    private static final String ID = "id";

    private final Path folder;
    private final JsonCodec codec;
    private final ThemeReader reader;
    private final ThemeSource source;
    private final Predicate<Computer> known;
    private final Executor io;
    private final Map<String, Long> tickets = new HashMap<>();
    private final ObservableValue<ThemeCatalog> catalog;

    public StoredThemes(
            File folder, JsonCodec codec, BuiltInThemes builtIn, ThemeSource source, Predicate<Computer> known,
            Executor io) {
        this.folder = folder.toPath();
        this.codec = codec;
        this.source = source;
        this.known = known;
        this.io = io;
        reader = new ThemeReader(codec);
        catalog = new ObservableValue<>(load(
                new ThemeCatalog(builtIn.themes(), builtIn.palettes(), List.of(), Map.of(), Map.of())));
    }

    @Override
    public Observable<ThemeCatalog> catalog() {
        return catalog;
    }

    @Override
    public Theme read(String json) throws InvalidTheme {
        return reader.read(json.getBytes(StandardCharsets.UTF_8));
    }

    @Override
    public void keep(Theme theme) {
        change(known -> known.importing(theme));
    }

    @Override
    public void choose(String computer, ThemeKey key) {
        change(known -> known.choosing(computer, key));
    }

    @Override
    public synchronized void forget(Computer computer) {
        nextTicket(computer);
        change(known -> known.forgetting(computer.id()));
    }

    private synchronized long nextTicket(Computer computer) {
        return tickets.merge(computer.id(), 1L, Long::sum);
    }

    @Override
    public CompletableFuture<Sync> refresh(Computer computer) {
        long ticket = nextTicket(computer);
        return CompletableFuture.supplyAsync(() -> {
            try {
                ThemeSource.Answer answer = source.fetch(computer);
                if (answer instanceof ThemeSource.Answer.Found found) {
                    return receive(computer, ticket, found.themes()) ? Sync.UPDATED : Sync.UNAVAILABLE;
                }
                return answer instanceof ThemeSource.Answer.Forbidden ? Sync.FORBIDDEN : Sync.UNAVAILABLE;
            } catch (IOException unreachable) {
                return Sync.UNAVAILABLE;
            }
        }, io);
    }

    private synchronized boolean receive(Computer computer, long ticket, ComputerThemes themes) {
        if (tickets.get(computer.id()) != ticket || !known.test(computer)) {
            return false;
        }
        change(catalog -> catalog.receiving(computer.id(), themes));
        return true;
    }

    private synchronized void change(UnaryOperator<ThemeCatalog> edit) {
        ThemeCatalog next = edit.apply(catalog.current());
        if (!next.equals(catalog.current())) {
            catalog.set(next);
            io.execute(this::save);
        }
    }

    private synchronized void save() {
        ThemeCatalog known = catalog.current();
        ObjectNode kept = codec.object();
        kept.set(IMPORTED, themes(known.imported()));
        ObjectNode computers = kept.putObject(COMPUTERS);
        known.computers().forEach((computer, themes) -> {
            ObjectNode saved = computers.putObject(computer).put(ACTIVE, themes.active());
            saved.set(THEMES, themes(themes.themes()));
        });
        ObjectNode chosen = kept.putObject(CHOSEN);
        known.chosen().forEach((computer, key) -> chosen.putObject(computer)
                .put(SOURCE, key.source().name()).put(COMPUTER, key.computer()).put(ID, key.id()));
        try {
            Files.createDirectories(folder);
            Path draft = folder.resolve(DRAFT);
            Files.write(draft, codec.write(kept));
            Files.move(draft, folder.resolve(FILE), StandardCopyOption.REPLACE_EXISTING);
        } catch (IOException unwritable) {
            Log.w(TAG, "themes could not be saved");
        }
    }

    private JsonNode themes(List<Theme> themes) {
        List<ThemeDto> written = themes.stream().map(ThemeReader::write).collect(Collectors.toList());
        return codec.toTree(written);
    }

    private ThemeCatalog load(ThemeCatalog empty) {
        Path file = folder.resolve(FILE);
        if (!Files.exists(file)) {
            return empty;
        }
        try {
            JsonNode kept = codec.tree(Files.readAllBytes(file));
            Map<String, ComputerThemes> computers = new HashMap<>();
            for (Map.Entry<String, JsonNode> saved : kept.path(COMPUTERS).properties()) {
                computers.put(saved.getKey(), new ComputerThemes(
                        saved.getValue().path(ACTIVE).textValue(), themes(saved.getValue().path(THEMES))));
            }
            Map<String, ThemeKey> chosen = new HashMap<>();
            for (Map.Entry<String, JsonNode> saved : kept.path(CHOSEN).properties()) {
                JsonNode key = saved.getValue();
                chosen.put(saved.getKey(), new ThemeKey(
                        ThemeKey.Source.valueOf(key.path(SOURCE).asText()),
                        key.path(COMPUTER).textValue(),
                        key.path(ID).asText()));
            }
            return new ThemeCatalog(
                    empty.builtIn(), empty.paintedPalettes(), themes(kept.path(IMPORTED)), computers, chosen);
        } catch (IOException | IllegalArgumentException unreadable) {
            return empty;
        }
    }

    private List<Theme> themes(JsonNode saved) throws IOException {
        List<Theme> themes = new ArrayList<>();
        for (JsonNode theme : saved) {
            try {
                themes.add(reader.theme(codec.read(theme, ThemeDto.class)));
            } catch (InvalidTheme skipped) {
                continue;
            }
        }
        return themes;
    }
}
