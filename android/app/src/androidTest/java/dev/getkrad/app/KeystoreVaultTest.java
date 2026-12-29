package dev.getkrad.app;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import android.content.Context;
import android.content.SharedPreferences;
import androidx.test.ext.junit.runners.AndroidJUnit4;
import androidx.test.platform.app.InstrumentationRegistry;
import dev.getkrad.data.pairing.KeystoreVault;
import dev.getkrad.data.pairing.PairingToken;
import org.junit.After;
import org.junit.Before;
import org.junit.Test;
import org.junit.runner.RunWith;

@RunWith(AndroidJUnit4.class)
public final class KeystoreVaultTest {
    private static final String FILE = "vault-test";
    private static final String COMPUTER = "https://studio.example";
    private static final String OTHER = "https://laptop.example";
    private static final PairingToken TOKEN = new PairingToken("android-1.a-secret");

    private SharedPreferences kept;
    private KeystoreVault vault;

    @Before
    public void open() {
        kept = InstrumentationRegistry.getInstrumentation().getTargetContext()
                .getSharedPreferences(FILE, Context.MODE_PRIVATE);
        vault = new KeystoreVault(kept);
    }

    @After
    public void clear() {
        kept.edit().clear().commit();
    }

    @Test
    public void readsBackWhatItSealed() throws Exception {
        vault.save(COMPUTER, TOKEN);
        assertEquals(TOKEN, new KeystoreVault(kept).read(COMPUTER).orElseThrow());
        assertFalse(kept.getAll().toString().contains("a-secret"));
    }

    @Test
    public void refusesATokenMovedToAnotherComputer() throws Exception {
        vault.save(COMPUTER, TOKEN);
        kept.edit().putString(OTHER, kept.getString(COMPUTER, "")).commit();
        assertTrue(vault.read(OTHER).isEmpty());
        vault.forget(COMPUTER);
        assertTrue(vault.read(COMPUTER).isEmpty());
    }
}
