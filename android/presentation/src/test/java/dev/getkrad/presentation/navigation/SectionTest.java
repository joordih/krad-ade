package dev.getkrad.presentation.navigation;

import static org.junit.Assert.assertEquals;

import java.util.List;
import org.junit.Test;

public final class SectionTest {
    @Test
    public void thereAreThreeDestinations() {
        assertEquals(List.of(Section.HOME, Section.SESSIONS, Section.INBOX), List.of(Section.values()));
    }
}
