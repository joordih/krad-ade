package dev.getkrad.app.pairing;

import android.content.Intent;
import android.os.Bundle;
import android.view.WindowInsets;
import androidx.activity.ComponentActivity;
import androidx.activity.EdgeToEdge;
import androidx.camera.core.CameraSelector;
import androidx.camera.core.ImageAnalysis;
import androidx.camera.core.ImageProxy;
import androidx.camera.core.Preview;
import androidx.camera.lifecycle.ProcessCameraProvider;
import androidx.camera.view.PreviewView;
import com.google.common.util.concurrent.ListenableFuture;
import dev.getkrad.app.R;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

public final class ScannerActivity extends ComponentActivity {
    public static final String CODE = "code";
    public static final int UNAVAILABLE = RESULT_FIRST_USER;

    private final ExecutorService reading = Executors.newSingleThreadExecutor();
    private final QrReader reader = new QrReader();
    private boolean found;

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        EdgeToEdge.enable(this);
        setContentView(R.layout.scanner);
        findViewById(R.id.close).setOnClickListener(view -> finish());
        findViewById(R.id.scanner).setOnApplyWindowInsetsListener((view, insets) -> {
            var bars = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            view.setPadding(bars.left, bars.top, bars.right, bars.bottom);
            return WindowInsets.CONSUMED;
        });
        ListenableFuture<ProcessCameraProvider> opening = ProcessCameraProvider.getInstance(this);
        opening.addListener(() -> {
            try {
                show(opening.get());
            } catch (ExecutionException | IllegalArgumentException | IllegalStateException missing) {
                stopWithoutCamera();
            } catch (InterruptedException interrupted) {
                Thread.currentThread().interrupt();
                stopWithoutCamera();
            }
        }, getMainExecutor());
    }

    private void stopWithoutCamera() {
        setResult(UNAVAILABLE);
        finish();
    }

    private void show(ProcessCameraProvider cameras) {
        PreviewView view = findViewById(R.id.preview);
        Preview preview = new Preview.Builder().build();
        preview.setSurfaceProvider(view.getSurfaceProvider());
        ImageAnalysis analysis = new ImageAnalysis.Builder()
                .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST).build();
        analysis.setAnalyzer(reading, this::read);
        cameras.unbindAll();
        cameras.bindToLifecycle(this, CameraSelector.DEFAULT_BACK_CAMERA, preview, analysis);
    }

    private void read(ImageProxy frame) {
        try (frame) {
            ImageProxy.PlaneProxy light = frame.getPlanes()[0];
            reader.read(light.getBuffer(), light.getRowStride(), frame.getWidth(), frame.getHeight())
                    .ifPresent(text -> runOnUiThread(() -> finishWith(text)));
        }
    }

    private void finishWith(String text) {
        if (!found) {
            found = true;
            setResult(RESULT_OK, new Intent().putExtra(CODE, text));
            finish();
        }
    }

    @Override
    protected void onDestroy() {
        reading.shutdown();
        super.onDestroy();
    }
}
