package dev.getkrad.domain.connection;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

public final class PairingLinkTest {
    @Test
    public void readsTheCodeKradConnectShows() {
        PairingLink link = PairingLink.parse("krad://pc.tail.ts.net:7421/#pair=ABCD2345&at=100.64.0.9").orElseThrow();
        assertEquals("https://pc.tail.ts.net:7421", link.computer().origin());
        assertEquals("pc", link.computer().name());
        assertEquals("100.64.0.9", link.computer().machine());
        assertEquals("ABCD2345", link.code());
        assertFalse(link.toString().contains("ABCD2345"));
    }

    @Test
    public void ignoresAMachineThatIsNotAnAddress() {
        assertNull(PairingLink.parse("krad://pc.ts.net/#pair=ABCD2345&at=evil.example").orElseThrow()
                .computer().machine());
    }

    @Test
    public void refusesOtherCodes() {
        assertTrue(PairingLink.parse("https://example.com").isEmpty());
        assertTrue(PairingLink.parse("krad://pc.ts.net/#pair=SHORT").isEmpty());
        assertTrue(PairingLink.parse("WIFI:S:home;;#pair=ABCD2345").isEmpty());
    }

    @Test
    public void onlyLoopbackMayGoWithoutTls() {
        assertTrue(Computer.parse("http://pc.ts.net:7421").isEmpty());
        assertTrue(Computer.parse("ftp://pc.ts.net").isEmpty());
        assertTrue(Computer.parse("").isEmpty());
        assertEquals("https://pc.ts.net:7421", Computer.parse("pc.ts.net").orElseThrow().origin());
        assertEquals("http://127.0.0.1:7421", Computer.parse("127.0.0.1").orElseThrow().origin());
    }

    @Test
    public void leavesOutTheDefaultPortAsTheHostHeaderDoes() {
        assertEquals("https://pc.ts.net", Computer.parse("https://pc.ts.net:443").orElseThrow().origin());
        assertEquals("https://pc.ts.net", Computer.parse("pc.ts.net:443").orElseThrow().origin());
        assertEquals("http://127.0.0.1", Computer.parse("http://127.0.0.1:80").orElseThrow().origin());
        assertEquals("https://pc.ts.net:80", Computer.parse("https://pc.ts.net:80").orElseThrow().origin());
    }
}
