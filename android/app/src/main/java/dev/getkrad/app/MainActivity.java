package dev.getkrad.app;

import android.Manifest;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.net.Uri;
import android.os.Bundle;
import android.os.SystemClock;
import androidx.activity.ComponentActivity;
import androidx.activity.result.ActivityResultLauncher;
import androidx.activity.result.contract.ActivityResultContracts;
import androidx.lifecycle.ViewModelProvider;
import dagger.hilt.android.AndroidEntryPoint;
import dev.getkrad.app.pairing.ScannerActivity;
import dev.getkrad.app.security.DeviceCheck;
import dev.getkrad.app.themes.ThemeFile;
import dev.getkrad.presentation.arcade.ArcadeViewModel;
import dev.getkrad.presentation.chat.ChatViewModel;
import dev.getkrad.presentation.chat.NewChatViewModel;
import dev.getkrad.presentation.home.HomeViewModel;
import dev.getkrad.presentation.inbox.InboxViewModel;
import dev.getkrad.presentation.inbox.RequestViewModel;
import dev.getkrad.presentation.lock.LockViewModel;
import dev.getkrad.presentation.pairing.PairingViewModel;
import dev.getkrad.presentation.search.SearchViewModel;
import dev.getkrad.presentation.sessions.SessionsViewModel;
import dev.getkrad.presentation.settings.SettingsViewModel;
import dev.getkrad.presentation.shell.ShellViewModel;
import dev.getkrad.presentation.support.Threads;
import dev.getkrad.presentation.themes.ThemesViewModel;
import dev.getkrad.presentation.usage.UsageViewModel;
import dev.getkrad.ui.shell.KradHost;
import dev.getkrad.ui.shell.KradModels;
import dev.getkrad.ui.shell.KradUi;
import javax.inject.Inject;

@AndroidEntryPoint
public final class MainActivity extends ComponentActivity implements KradHost {
    private static final String SCHEME = "krad";
    private static final String UNLOCK = "Unlock Krad";
    private static final String UNLOCK_REASON = "Your agents stay private until you confirm it is you";
    private static final String[] THEME_TYPES = {"application/json", "text/plain", "application/octet-stream"};

    @Inject Threads threads;

    private PairingViewModel pairing;
    private ThemesViewModel themes;
    private LockViewModel lock;
    private DeviceCheck approving;
    private DeviceCheck unlocking;
    private ActivityResultLauncher<String> camera;
    private ActivityResultLauncher<Intent> scanner;
    private ActivityResultLauncher<String[]> files;

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        ViewModelProvider models = new ViewModelProvider(this);
        ShellViewModel shell = models.get(ShellViewModel.class);
        RequestViewModel request = models.get(RequestViewModel.class);
        pairing = models.get(PairingViewModel.class);
        themes = models.get(ThemesViewModel.class);
        int night = getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK;
        shell.systemIsDark(night == Configuration.UI_MODE_NIGHT_YES);
        listen();
        lock = models.get(LockViewModel.class);
        approving = new DeviceCheck(this);
        unlocking = new DeviceCheck(this);
        request.challenge().observe(this, asked -> {
            if (asked == null) {
                approving.cancel();
            } else {
                approving.show(asked.title(), asked.detail(), passed -> request.verified(asked.id(), passed));
            }
        });
        KradUi.mount(this, new KradModels(
                shell,
                models.get(HomeViewModel.class),
                models.get(SessionsViewModel.class),
                models.get(ChatViewModel.class),
                models.get(NewChatViewModel.class),
                models.get(InboxViewModel.class),
                request,
                models.get(SearchViewModel.class),
                pairing,
                models.get(SettingsViewModel.class),
                themes,
                models.get(UsageViewModel.class),
                models.get(ArcadeViewModel.class),
                lock), this);
        if (saved == null) {
            open(getIntent());
        }
    }

    private void listen() {
        camera = registerForActivityResult(new ActivityResultContracts.RequestPermission(), granted -> {
            if (granted) {
                scan();
            } else {
                pairing.cameraDenied();
            }
        });
        scanner = registerForActivityResult(new ActivityResultContracts.StartActivityForResult(), result -> {
            Intent data = result.getData();
            String code = data == null ? null : data.getStringExtra(ScannerActivity.CODE);
            if (code != null) {
                pairing.receive(code);
            } else if (result.getResultCode() == ScannerActivity.UNAVAILABLE) {
                pairing.cameraDenied();
            }
        });
        files = registerForActivityResult(new ActivityResultContracts.OpenDocument(), this::readTheme);
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        open(intent);
    }

    private void open(Intent intent) {
        Uri link = intent.getData();
        if (link != null && SCHEME.equals(link.getScheme())) {
            pairing.receive(link.toString());
            intent.setData(null);
        }
    }

    @Override
    public void scanCode() {
        if (checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) {
            scan();
        } else {
            camera.launch(Manifest.permission.CAMERA);
        }
    }

    private void scan() {
        scanner.launch(new Intent(this, ScannerActivity.class));
    }

    @Override
    public void pickTheme() {
        files.launch(THEME_TYPES);
    }

    private void readTheme(Uri file) {
        if (file != null) {
            threads.work().execute(() -> ThemeFile.read(getContentResolver(), file)
                    .ifPresentOrElse(themes::preview, themes::unreadable));
        }
    }

    @Override
    public void unlock() {
        unlocking.show(UNLOCK, UNLOCK_REASON, passed -> {
            if (passed) {
                lock.unlock();
            }
        });
    }

    @Override
    protected void onStart() {
        super.onStart();
        lock.returned(SystemClock.elapsedRealtime());
    }

    @Override
    protected void onStop() {
        if (!isChangingConfigurations()) {
            lock.left(SystemClock.elapsedRealtime());
        }
        if (isFinishing()) {
            approving.cancel();
            unlocking.cancel();
        }
        super.onStop();
    }
}
