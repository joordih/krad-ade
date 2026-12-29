package dev.getkrad.app.security;

import android.content.Context;
import android.hardware.biometrics.BiometricManager;
import android.hardware.biometrics.BiometricManager.Authenticators;
import dagger.hilt.android.qualifiers.ApplicationContext;
import dev.getkrad.presentation.inbox.Authentication;
import javax.inject.Inject;

public final class DeviceLock implements Authentication {
    static final int ACCEPTED = Authenticators.BIOMETRIC_STRONG | Authenticators.DEVICE_CREDENTIAL;

    private final BiometricManager biometrics;

    @Inject
    public DeviceLock(@ApplicationContext Context context) {
        biometrics = context.getSystemService(BiometricManager.class);
    }

    @Override
    public boolean isAvailable() {
        return biometrics != null && biometrics.canAuthenticate(ACCEPTED) == BiometricManager.BIOMETRIC_SUCCESS;
    }
}
