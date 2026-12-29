package dev.getkrad.app.security;

import android.app.Activity;
import android.hardware.biometrics.BiometricPrompt;
import android.os.CancellationSignal;
import java.util.function.Consumer;

public final class DeviceCheck {
    private final Activity activity;
    private CancellationSignal cancelling;

    public DeviceCheck(Activity activity) {
        this.activity = activity;
    }

    public void show(String title, String detail, Consumer<Boolean> answered) {
        cancelling = new CancellationSignal();
        new BiometricPrompt.Builder(activity)
                .setTitle(title)
                .setSubtitle(detail)
                .setAllowedAuthenticators(DeviceLock.ACCEPTED)
                .setConfirmationRequired(true)
                .build()
                .authenticate(cancelling, activity.getMainExecutor(), new BiometricPrompt.AuthenticationCallback() {
                    @Override
                    public void onAuthenticationSucceeded(BiometricPrompt.AuthenticationResult result) {
                        answered.accept(true);
                    }

                    @Override
                    public void onAuthenticationError(int code, CharSequence message) {
                        answered.accept(false);
                    }
                });
    }

    public void cancel() {
        if (cancelling != null) {
            cancelling.cancel();
        }
    }
}
