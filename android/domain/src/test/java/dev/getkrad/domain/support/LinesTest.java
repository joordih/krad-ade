package dev.getkrad.domain.support;

import static org.junit.Assert.assertEquals;

import org.junit.Test;

public final class LinesTest {
    @Test
    public void findsTheFirstLineThatIsWanted() {
        assertEquals("Fix it", Lines.first("\r\n  \n  Fix it \r\nThen test", any -> true));
        assertEquals("1. Move it", Lines.first("# Plan\n\n1. Move it", line -> !line.startsWith("#")));
        assertEquals("", Lines.first(" \n", any -> true));
    }
}
