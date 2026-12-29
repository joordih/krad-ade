package dev.getkrad.app.wiring;

import android.content.Context;
import dagger.Module;
import dagger.Provides;
import dagger.hilt.InstallIn;
import dagger.hilt.android.qualifiers.ApplicationContext;
import dagger.hilt.components.SingletonComponent;
import dev.getkrad.app.BuildConfig;
import dev.getkrad.data.storage.StoredPreferences;
import dev.getkrad.domain.preferences.PreferencesRepository;
import dev.getkrad.presentation.settings.AppVersion;
import dev.getkrad.presentation.support.Threads;
import dev.getkrad.protocol.json.JsonCodec;
import java.util.concurrent.Executor;
import java.util.concurrent.Executors;
import javax.inject.Singleton;
import okhttp3.OkHttpClient;

@Module
@InstallIn(SingletonComponent.class)
final class SupportModule {
    private static final String PREFERENCES = "preferences";

    private SupportModule() {}

    @Provides
    @Singleton
    static PreferencesRepository preferences(@ApplicationContext Context context) {
        return new StoredPreferences(context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE));
    }

    @Provides
    @Singleton
    static Threads threads(@ApplicationContext Context context) {
        return new Threads(
                context.getMainExecutor(),
                Executors.newSingleThreadExecutor(step -> new Thread(step, "krad-render")));
    }

    @Provides
    @Singleton
    @Io
    static Executor io() {
        return Executors.newCachedThreadPool(step -> new Thread(step, "krad-io"));
    }

    @Provides
    @Singleton
    static JsonCodec codec() {
        return new JsonCodec();
    }

    @Provides
    @Singleton
    static OkHttpClient http() {
        return new OkHttpClient();
    }

    @Provides
    static AppVersion version() {
        return new AppVersion(BuildConfig.VERSION_NAME);
    }
}
