package dev.getkrad.app;

import android.hardware.biometrics.BiometricManager;
import org.robolectric.annotation.Implementation;
import org.robolectric.annotation.Implements;

@Implements(BiometricManager.class)
public final class DeviceLockShadow {
    static boolean available = true;

    @Implementation
    protected int canAuthenticate(int authenticators) {
        return available ? BiometricManager.BIOMETRIC_SUCCESS : BiometricManager.BIOMETRIC_ERROR_NONE_ENROLLED;
    }
}
