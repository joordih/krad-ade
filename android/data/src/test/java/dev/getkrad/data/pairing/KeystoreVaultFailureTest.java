package dev.getkrad.data.pairing;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertTrue;

import android.content.Context;
import android.content.SharedPreferences;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.annotation.Config;

@RunWith(RobolectricTestRunner.class)
@Config(sdk = 31)
public final class KeystoreVaultFailureTest {
    private static final String COMPUTER = "https://studio.example";
    private static final String SEALED = "c2VhbGVkLWJ5LWEta2V5LW91dC1vZi1yZWFjaA==";

    @Test
    public void aKeystoreThatDoesNotAnswerLosesNoPairing() {
        SharedPreferences kept =
                RuntimeEnvironment.getApplication().getSharedPreferences("vault", Context.MODE_PRIVATE);
        kept.edit().putString(COMPUTER, SEALED).commit();
        assertTrue(new KeystoreVault(kept).read(COMPUTER).isEmpty());
        assertEquals(SEALED, kept.getString(COMPUTER, null));
    }
}
