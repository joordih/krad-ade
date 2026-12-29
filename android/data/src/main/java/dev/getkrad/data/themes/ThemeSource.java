package dev.getkrad.data.themes;

import dev.getkrad.domain.connection.Computer;
import dev.getkrad.domain.themes.ComputerThemes;
import java.io.IOException;

public interface ThemeSource {
    sealed interface Answer {
        record Found(ComputerThemes themes) implements Answer {}

        record Unavailable() implements Answer {}

        record Forbidden() implements Answer {}
    }

    Answer fetch(Computer computer) throws IOException;
}
