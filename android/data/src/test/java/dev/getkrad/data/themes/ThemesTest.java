package dev.getkrad.data.themes;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotEquals;
import static org.junit.Assert.assertThrows;
import static org.junit.Assert.assertTrue;

import com.fasterxml.jackson.databind.node.ObjectNode;
import dev.getkrad.domain.connection.Computer;
import dev.getkrad.domain.themes.ComputerThemes;
import dev.getkrad.domain.themes.InvalidTheme;
import dev.getkrad.domain.themes.Palette;
import dev.getkrad.domain.themes.Theme;
import dev.getkrad.domain.themes.ThemeCatalog;
import dev.getkrad.domain.themes.ThemeKey;
import dev.getkrad.domain.themes.ThemeRepository;
import dev.getkrad.protocol.json.JsonCodec;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.concurrent.atomic.AtomicReference;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import org.junit.Before;
import org.junit.Rule;
import org.junit.Test;
import org.junit.rules.TemporaryFolder;

public final class ThemesTest {
    private static final Path ASSET = Path.of("src/main/assets", BuiltInThemes.ASSET);
    private static final Path DESKTOP = Path.of("../../assets/themes");
    private static final Computer FIRST = Computer.parse("https://one.example").orElseThrow();
    private static final Computer SECOND = Computer.parse("https://two.example").orElseThrow();
    private static final int SHIPPED = 28;

    @Rule public final TemporaryFolder folder = new TemporaryFolder();

    private final JsonCodec codec = new JsonCodec();
    private final ThemeReader reader = new ThemeReader(codec);
    private final Set<Computer> paired = new HashSet<>(Set.of(FIRST, SECOND));
    private BuiltInThemes builtIn;

    @Before
    public void read() throws IOException {
        builtIn = BuiltInThemes.read(codec, Files.readAllBytes(ASSET));
    }

    private StoredThemes stored(ThemeSource source) {
        return new StoredThemes(folder.getRoot(), codec, builtIn, source, paired::contains, Runnable::run);
    }

    private static ThemeSource missing() {
        return computer -> new ThemeSource.Answer.Unavailable();
    }

    private static List<Path> desktopFiles() throws IOException {
        try (Stream<Path> files = Files.walk(DESKTOP)) {
            return files.filter(file -> file.toString().endsWith(".json")).toList();
        }
    }

    @Test
    public void shipsTheDesktopCatalog() throws Exception {
        assertEquals(SHIPPED, builtIn.themes().size());
        Set<Theme> shipped = Set.copyOf(builtIn.themes());
        for (Path file : desktopFiles()) {
            assertTrue(file.toString(), shipped.contains(reader.read(Files.readAllBytes(file))));
        }
        Set<String> ids = builtIn.themes().stream().map(Theme::id).collect(Collectors.toSet());
        assertTrue(ids.containsAll(Set.of(ThemeCatalog.LIGHT, ThemeCatalog.DARK)));
    }

    @Test
    public void paintsImportedThemesLikeTheDesktop() throws Exception {
        for (Path file : desktopFiles()) {
            Theme theme = reader.read(Files.readAllBytes(file));
            assertEquals(theme.id(), builtIn.palettes().get(theme.id()), Palette.of(theme));
        }
    }

    private ObjectNode dusk() throws IOException {
        return (ObjectNode) codec.tree(Files.readAllBytes(DESKTOP.resolve("builtin/krad-dusk.json")));
    }

    private void assertInvalid(ObjectNode theme) {
        assertThrows(InvalidTheme.class, () -> reader.read(codec.write(theme)));
    }

    @Test
    public void refusesBrokenThemes() throws IOException {
        assertInvalid(dusk().put("name", " "));
        assertInvalid(dusk().put("appearance", "dim"));
        assertInvalid(dusk().without("syntax"));
        ObjectNode ansi = dusk();
        ansi.withObject("/terminal").withArray("ansi").remove(0);
        assertInvalid(ansi);
        ObjectNode color = dusk();
        color.withObject("/interface").put("accent", "red");
        assertInvalid(color);
        assertThrows(InvalidTheme.class, () -> reader.read(new byte[ThemeReader.LARGEST_FILE + 1]));
        assertThrows(InvalidTheme.class, () -> reader.read("[]".getBytes(StandardCharsets.UTF_8)));
    }

    @Test
    public void keepsImportsAndChoicesAcrossStarts() throws Exception {
        StoredThemes themes = stored(missing());
        Theme theme = themes.read(dusk().put("id", "mine").put("name", "Mine").toString());
        themes.keep(theme);
        themes.choose(FIRST.id(), ThemeKey.imported("mine"));
        ThemeCatalog again = stored(missing()).catalog().current();
        assertEquals(theme, again.resolve(FIRST.id(), true, true).theme());
        assertEquals(ThemeCatalog.LIGHT, again.resolve(SECOND.id(), false, true).theme().id());
    }

    @Test
    public void twoComputersKeepTheirOwnThemeUnderOneId() throws Exception {
        ObjectNode red = dusk().put("id", "shared").put("name", "Red");
        ObjectNode blue = red.deepCopy().put("name", "Blue");
        red.withObject("/interface").put("accent", "#ff0000");
        blue.withObject("/interface").put("accent", "#0000ff");
        Theme first = reader.read(codec.write(red));
        Theme second = reader.read(codec.write(blue));
        ThemeSource source = computer -> new ThemeSource.Answer.Found(
                new ComputerThemes("shared", List.of(computer.equals(FIRST) ? first : second)));
        StoredThemes themes = stored(source);
        assertEquals(ThemeRepository.Sync.UPDATED, themes.refresh(FIRST).join());
        themes.refresh(SECOND).join();
        assertEquals(first, themes.catalog().current().resolve(FIRST.id(), true, true).theme());
        assertEquals(second, themes.catalog().current().resolve(SECOND.id(), true, true).theme());
        themes.forget(FIRST);
        assertNotEquals(first, themes.catalog().current().resolve(FIRST.id(), true, true).theme());
        assertEquals(second, stored(missing()).catalog().current().resolve(SECOND.id(), true, true).theme());
    }

    @Test
    public void anUnreachableComputerKeepsItsLastThemes() throws Exception {
        Theme theme = reader.read(codec.write(dusk().put("id", "kept")));
        stored(computer -> new ThemeSource.Answer.Found(new ComputerThemes("kept", List.of(theme))))
                .refresh(FIRST).join();
        StoredThemes themes = stored(computer -> {
            throw new IOException("unreachable");
        });
        assertEquals(ThemeRepository.Sync.UNAVAILABLE, themes.refresh(FIRST).join());
        assertEquals(theme, themes.catalog().current().resolve(FIRST.id(), true, true).theme());
    }

    @Test
    public void followsThisDeviceWhenTheComputerFollowsItsSystem() throws Exception {
        Theme personal = reader.read(codec.write(dusk().put("id", "mine")));
        AtomicReference<String> active = new AtomicReference<>("mine");
        StoredThemes themes = stored(computer -> new ThemeSource.Answer.Found(
                new ComputerThemes(active.get(), List.of(personal))));
        themes.refresh(FIRST).join();
        assertEquals(personal, themes.catalog().current().resolve(FIRST.id(), false, true).theme());
        assertEquals(ThemeCatalog.LIGHT, themes.catalog().current().resolve(FIRST.id(), false, false).theme().id());
        active.set(null);
        themes.refresh(FIRST).join();
        ThemeCatalog again = stored(missing()).catalog().current();
        assertEquals(ThemeCatalog.LIGHT, again.resolve(FIRST.id(), false, true).theme().id());
        assertEquals(ThemeCatalog.DARK, again.resolve(FIRST.id(), true, true).theme().id());
        themes.choose(FIRST.id(), ThemeKey.of(FIRST.id(), "mine"));
        assertEquals(personal, themes.catalog().current().resolve(FIRST.id(), false, true).theme());
    }

    @Test
    public void aDownloadThatEndsAfterForgettingIsDropped() {
        StoredThemes[] themes = new StoredThemes[1];
        ThemeSource.Answer late =
                new ThemeSource.Answer.Found(new ComputerThemes(ThemeCatalog.DARK, List.of()));
        themes[0] = stored(computer -> {
            themes[0].forget(computer);
            return late;
        });
        themes[0].refresh(FIRST).join();
        assertFalse(themes[0].catalog().current().computers().containsKey(FIRST.id()));
        assertFalse(stored(computer -> late).catalog().current().computers().containsKey(FIRST.id()));
    }

    @Test
    public void onlyThePairedComputerAndItsLastDownloadAreKept() {
        ThemeSource.Answer first = new ThemeSource.Answer.Found(new ComputerThemes("first", List.of()));
        ThemeSource.Answer second = new ThemeSource.Answer.Found(new ComputerThemes("second", List.of()));
        List<Runnable> downloads = new ArrayList<>();
        AtomicReference<ThemeSource.Answer> next = new AtomicReference<>(second);
        StoredThemes themes = new StoredThemes(
                folder.getRoot(), codec, builtIn, computer -> next.get(), paired::contains, downloads::add);
        themes.refresh(FIRST);
        themes.refresh(FIRST);
        downloads.remove(1).run();
        next.set(first);
        downloads.remove(0).run();
        assertEquals("second", themes.catalog().current().computers().get(FIRST.id()).active());

        paired.remove(SECOND);
        themes.refresh(SECOND);
        List.copyOf(downloads).forEach(Runnable::run);
        assertFalse(themes.catalog().current().computers().containsKey(SECOND.id()));
    }
}
