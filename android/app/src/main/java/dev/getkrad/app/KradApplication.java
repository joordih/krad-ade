package dev.getkrad.app;

import android.app.Application;
import androidx.lifecycle.DefaultLifecycleObserver;
import androidx.lifecycle.LifecycleOwner;
import androidx.lifecycle.ProcessLifecycleOwner;
import dagger.hilt.android.HiltAndroidApp;
import dev.getkrad.domain.runtime.RuntimeRepository;
import javax.inject.Inject;

@HiltAndroidApp
public class KradApplication extends Application {
    @Inject RuntimeRepository runtime;

    @Override
    public void onCreate() {
        super.onCreate();
        ProcessLifecycleOwner.get().getLifecycle().addObserver(new DefaultLifecycleObserver() {
            @Override
            public void onStart(LifecycleOwner owner) {
                runtime.resume();
            }

            @Override
            public void onStop(LifecycleOwner owner) {
                runtime.pause();
            }
        });
    }
}
