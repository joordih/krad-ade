package dev.getkrad.app.wiring;

import android.content.Context;
import dagger.Module;
import dagger.Provides;
import dagger.hilt.InstallIn;
import dagger.hilt.android.qualifiers.ApplicationContext;
import dagger.hilt.components.SingletonComponent;
import dev.getkrad.data.pairing.ComputerHttp;
import dev.getkrad.data.support.Bytes;
import dev.getkrad.data.themes.BuiltInThemes;
import dev.getkrad.data.themes.HttpThemes;
import dev.getkrad.data.themes.StoredThemes;
import dev.getkrad.domain.connection.ComputerRepository;
import dev.getkrad.domain.themes.ThemeRepository;
import dev.getkrad.protocol.json.JsonCodec;
import java.io.IOException;
import java.io.InputStream;
import java.util.concurrent.Executor;
import javax.inject.Singleton;

@Module
@InstallIn(SingletonComponent.class)
final class ThemeModule {
    private static final String FOLDER = "themes";

    private ThemeModule() {}

    @Provides
    @Singleton
    static ThemeRepository themes(
            @ApplicationContext Context context, JsonCodec codec, ComputerHttp http, ComputerRepository computers,
            @Io Executor io) {
        return new StoredThemes(
                context.getDir(FOLDER, Context.MODE_PRIVATE), codec, builtIn(context, codec),
                new HttpThemes(http, codec),
                computer -> computers.book().current().computers().contains(computer), io);
    }

    private static BuiltInThemes builtIn(Context context, JsonCodec codec) {
        try (InputStream input = context.getAssets().open(BuiltInThemes.ASSET)) {
            return BuiltInThemes.read(codec, Bytes.read(input, Integer.MAX_VALUE));
        } catch (IOException missing) {
            throw new IllegalStateException("the theme catalog ships with the app", missing);
        }
    }
}
