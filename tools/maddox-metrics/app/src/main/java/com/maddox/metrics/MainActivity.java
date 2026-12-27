package com.maddox.metrics;

import android.Manifest;
import android.app.Activity;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.PackageManager;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.os.BatteryManager;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.view.Gravity;
import android.view.View;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.io.File;
import java.io.FileWriter;
import java.io.IOException;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;

/**
 * Maddox Metrics: a panel you keep open over a game that shows the Quest's own performance
 * stats live, like OVR Metrics Tool.
 */
public class MainActivity extends Activity implements LogReader.Listener {
    private static final String GRANT_COMMAND =
            "adb shell pm grant com.maddox.metrics android.permission.READ_LOGS";

    private static final int BG = Color.rgb(0x10, 0x14, 0x18);
    private static final int CARD = Color.rgb(0x1C, 0x22, 0x28);
    private static final int ACCENT = Color.rgb(0x46, 0xDE, 0xC6);
    private static final int MUTED = Color.rgb(0x9A, 0xA4, 0xAE);
    private static final int GOOD = Color.rgb(0x4C, 0xD9, 0x7B);
    private static final int WARN = Color.rgb(0xF5, 0xB4, 0x2A);
    private static final int BAD = Color.rgb(0xF0, 0x5A, 0x5A);

    private final Handler handler = new Handler(Looper.getMainLooper());
    private LogReader reader;

    private TextView status;
    private View setupCard;
    private GraphView graph;
    private TextView rawLine;
    private Button recordButton;

    private Tile fpsTile, predTile, gpuTile, cpuTile, levelsTile, tempTile;
    private Tile appTile, frameTile, staleTile, memoryTile, fovTile, batteryTile;

    private long lastStatsAt = -1;
    private FileWriter recording;
    private File recordingFile;

    private final Runnable statusTick = new Runnable() {
        @Override
        public void run() {
            updateStatus();
            handler.postDelayed(this, 1000);
        }
    };

    private final BroadcastReceiver battery = new BroadcastReceiver() {
        @Override
        public void onReceive(Context context, Intent intent) {
            int level = intent.getIntExtra(BatteryManager.EXTRA_LEVEL, -1);
            int scale = intent.getIntExtra(BatteryManager.EXTRA_SCALE, 100);
            int tenths = intent.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, Integer.MIN_VALUE);
            int plugged = intent.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0);
            String value = level >= 0 ? Math.round(100f * level / scale) + "%" : "–";
            String sub = (tenths != Integer.MIN_VALUE ? String.format(Locale.US, "%.1f°C", tenths / 10f) : "")
                    + (plugged != 0 ? "  charging" : "");
            batteryTile.set(value, sub, Color.WHITE);
        }
    };

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);

        LinearLayout column = new LinearLayout(this);
        column.setOrientation(LinearLayout.VERTICAL);
        int padding = dp(20);
        column.setPadding(padding, padding, padding, padding);
        column.setBackgroundColor(BG);

        TextView title = text("Maddox Metrics", 24, ACCENT, true);
        column.addView(title);
        status = text("", 14, MUTED, false);
        column.addView(status);

        setupCard = buildSetupCard();
        column.addView(setupCard);

        fpsTile = new Tile("FPS");
        predTile = new Tile("PRED (prediction)");
        gpuTile = new Tile("GPU use");
        cpuTile = new Tile("CPU use");
        levelsTile = new Tile("CPU / GPU level");
        tempTile = new Tile("Temperature");
        appTile = new Tile("App GPU time");
        frameTile = new Tile("Frame time (CPU+GPU)");
        staleTile = new Tile("Stale frames /s");
        memoryTile = new Tile("Free memory");
        fovTile = new Tile("Foveation / VSync");
        batteryTile = new Tile("Battery");
        column.addView(row(fpsTile, predTile, gpuTile));
        column.addView(row(cpuTile, levelsTile, tempTile));
        column.addView(row(appTile, frameTile, staleTile));
        column.addView(row(memoryTile, fovTile, batteryTile));

        graph = new GraphView(this);
        LinearLayout.LayoutParams graphParams = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, dp(200));
        graphParams.topMargin = dp(12);
        column.addView(graph, graphParams);

        LinearLayout buttons = new LinearLayout(this);
        buttons.setOrientation(LinearLayout.HORIZONTAL);
        buttons.setPadding(0, dp(12), 0, 0);
        recordButton = new Button(this);
        recordButton.setAllCaps(false);
        recordButton.setText("Record to CSV");
        recordButton.setOnClickListener(v -> toggleRecording());
        buttons.addView(recordButton);
        Button rawButton = new Button(this);
        rawButton.setAllCaps(false);
        rawButton.setText("Show raw line");
        rawButton.setOnClickListener(v -> {
            boolean show = rawLine.getVisibility() != View.VISIBLE;
            rawLine.setVisibility(show ? View.VISIBLE : View.GONE);
            rawButton.setText(show ? "Hide raw line" : "Show raw line");
        });
        buttons.addView(rawButton);
        column.addView(buttons);

        rawLine = text("", 12, MUTED, false);
        rawLine.setTypeface(Typeface.MONOSPACE);
        rawLine.setTextIsSelectable(true);
        rawLine.setVisibility(View.GONE);
        column.addView(rawLine);

        TextView note = text(
                "Keep this panel open next to your game. The numbers come from the Quest's own "
                        + "performance log, the same source OVR Metrics Tool uses, once a second "
                        + "while a VR app is running.",
                12, MUTED, false);
        note.setPadding(0, dp(12), 0, 0);
        column.addView(note);

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(BG);
        scroll.addView(column);
        setContentView(scroll);

        clearTiles();
        reader = new LogReader(this);
        reader.start();
        registerReceiver(battery, new IntentFilter(Intent.ACTION_BATTERY_CHANGED));
        handler.post(statusTick);
    }

    @Override
    protected void onResume() {
        super.onResume();
        updateStatus();
    }

    @Override
    protected void onDestroy() {
        handler.removeCallbacks(statusTick);
        reader.stop();
        unregisterReceiver(battery);
        stopRecording();
        super.onDestroy();
    }

    private boolean canReadLogs() {
        return checkSelfPermission(Manifest.permission.READ_LOGS) == PackageManager.PERMISSION_GRANTED;
    }

    private void updateStatus() {
        boolean allowed = canReadLogs();
        setupCard.setVisibility(allowed ? View.GONE : View.VISIBLE);
        String text;
        if (!allowed) {
            text = "One-time setup needed (see below).";
        } else if (lastStatsAt < 0) {
            text = "Waiting for stats… Start a VR game. If the Quest asks whether Maddox Metrics "
                    + "may read device logs, choose Allow.";
        } else {
            long age = (SystemClock.elapsedRealtime() - lastStatsAt) / 1000;
            text = age <= 2 ? "Live" : "No new stats for " + age + " s (is a VR app running?)";
        }
        if (recording != null && recordingFile != null) {
            text += "  •  Recording to " + recordingFile.getName();
        }
        status.setText(text);
    }

    @Override
    public void onStats(StatsLine s, String raw) {
        lastStatsAt = SystemClock.elapsedRealtime();
        rawLine.setText(raw);

        float fps = s.fps();
        float refresh = s.refreshRate();
        float share = Float.isNaN(refresh) || refresh <= 0 ? Float.NaN : fps / refresh;
        int fpsColor = Float.isNaN(share) ? Color.WHITE : share >= 0.95f ? GOOD : share >= 0.8f ? WARN : BAD;
        fpsTile.set(fmt(fps, 0), Float.isNaN(refresh) ? "" : "of " + fmt(refresh, 0) + " Hz", fpsColor);

        predTile.set(fmt(s.predictionMs(), 0) + " ms", "how far ahead poses are predicted", Color.WHITE);

        float gpu = s.gpuUse();
        gpuTile.set(percent(gpu), "", useColor(gpu));
        float cpu = s.cpuUse();
        float worst = s.cpuWorstCore();
        cpuTile.set(percent(cpu), Float.isNaN(worst) ? "" : "busiest core " + percent(worst), useColor(Float.isNaN(worst) ? cpu : worst));

        String levels = s.cpuGpuLevels();
        String clocks = s.cpuGpuClocks();
        levelsTile.set(levels == null ? "–" : levels, clocks == null ? "" : clocks, Color.WHITE);

        float temp = s.temperatureC();
        tempTile.set(Float.isNaN(temp) ? "–" : fmt(temp, 1) + "°C", "", temp >= 45 ? BAD : temp >= 40 ? WARN : Color.WHITE);

        appTile.set(ms(s.appGpuMs()), "", Color.WHITE);
        frameTile.set(ms(s.frameMs()), "compositor " + ms(s.compositorMs()), Color.WHITE);

        float stale = s.staleFrames();
        staleTile.set(fmt(stale, 0), "tears " + fmt(s.tears(), 0), stale > 0 ? WARN : GOOD);

        float free = s.freeMemoryMb();
        memoryTile.set(Float.isNaN(free) ? "–" : fmt(free, 0) + " MB", "", Color.WHITE);

        String fov = s.foveation();
        String vsync = s.swapInterval();
        fovTile.set(fov == null ? "–" : fov, vsync == null ? "" : "swap interval " + vsync, Color.WHITE);

        graph.add(fps, refresh, s.predictionMs());
        writeRecording(s);
        updateStatus();
    }

    private void clearTiles() {
        for (Tile t : new Tile[] {fpsTile, predTile, gpuTile, cpuTile, levelsTile, tempTile,
                appTile, frameTile, staleTile, memoryTile, fovTile}) {
            t.set("–", "", Color.WHITE);
        }
        batteryTile.set("–", "", Color.WHITE);
    }

    // ---- recording ----

    private void toggleRecording() {
        if (recording != null) {
            stopRecording();
        } else {
            startRecording();
        }
        updateStatus();
    }

    private void startRecording() {
        File dir = getExternalFilesDir(null);
        if (dir == null) {
            status.setText("Can't record: no storage folder available.");
            return;
        }
        String stamp = new SimpleDateFormat("yyyyMMdd-HHmmss", Locale.US).format(new Date());
        recordingFile = new File(dir, "maddox-metrics-" + stamp + ".csv");
        try {
            recording = new FileWriter(recordingFile);
            recording.write("time,fps,refresh_hz,prediction_ms,gpu_use,cpu_use,cpu_busiest_core,"
                    + "cpu_gpu_levels,cpu_gpu_clocks,temp_c,app_gpu_ms,frame_ms,stale,free_mb,foveation\n");
            recordButton.setText("Stop recording");
        } catch (IOException e) {
            recording = null;
            status.setText("Can't record: " + e.getMessage());
        }
    }

    private void stopRecording() {
        if (recording == null) {
            return;
        }
        try {
            recording.close();
        } catch (IOException ignored) {
        }
        recording = null;
        if (recordButton != null) {
            recordButton.setText("Record to CSV");
        }
    }

    private void writeRecording(StatsLine s) {
        if (recording == null) {
            return;
        }
        String time = new SimpleDateFormat("HH:mm:ss", Locale.US).format(new Date());
        String row = String.join(",",
                time,
                csv(s.fps()), csv(s.refreshRate()), csv(s.predictionMs()),
                csv(s.gpuUse()), csv(s.cpuUse()), csv(s.cpuWorstCore()),
                quote(s.cpuGpuLevels()), quote(s.cpuGpuClocks()),
                csv(s.temperatureC()), csv(s.appGpuMs()), csv(s.frameMs()),
                csv(s.staleFrames()), csv(s.freeMemoryMb()), quote(s.foveation()));
        try {
            recording.write(row + "\n");
            recording.flush();
        } catch (IOException e) {
            stopRecording();
        }
    }

    private static String csv(float v) {
        return Float.isNaN(v) ? "" : String.format(Locale.US, "%.2f", v);
    }

    private static String quote(String v) {
        return v == null ? "" : "\"" + v.replace("\"", "'") + "\"";
    }

    // ---- setup card ----

    private View buildSetupCard() {
        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setPadding(dp(16), dp(14), dp(16), dp(14));
        card.setBackground(rounded(Color.rgb(0x2A, 0x22, 0x10)));
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        params.topMargin = dp(10);
        params.bottomMargin = dp(4);
        card.setLayoutParams(params);

        card.addView(text("One-time setup (needs your PC once)", 17, WARN, true));
        card.addView(text(
                "Maddox Metrics needs permission to read the Quest's performance log. "
                        + "Android only lets you give that from a PC:\n\n"
                        + "1. Plug your Quest into your PC and open SideQuest.\n"
                        + "2. Click the ADB command button (the wrench icon at the top), choose "
                        + "Custom command and paste:",
                14, Color.WHITE, false));
        TextView command = text(GRANT_COMMAND, 14, ACCENT, false);
        command.setTypeface(Typeface.MONOSPACE);
        command.setTextIsSelectable(true);
        command.setPadding(0, dp(6), 0, dp(6));
        card.addView(command);
        card.addView(text(
                "3. Close Maddox Metrics and open it again.\n\n"
                        + "You only do this once. It stays after restarts and updates.",
                14, Color.WHITE, false));
        return card;
    }

    // ---- small helpers ----

    private final class Tile {
        final LinearLayout view;
        final TextView value;
        final TextView sub;

        Tile(String name) {
            view = new LinearLayout(MainActivity.this);
            view.setOrientation(LinearLayout.VERTICAL);
            view.setPadding(dp(12), dp(10), dp(12), dp(10));
            view.setBackground(rounded(CARD));
            view.addView(text(name, 12, MUTED, false));
            value = text("–", 26, Color.WHITE, true);
            view.addView(value);
            sub = text("", 11, MUTED, false);
            view.addView(sub);
        }

        void set(String v, String s, int color) {
            value.setText(v);
            value.setTextColor(color);
            sub.setText(s);
            sub.setVisibility(s == null || s.isEmpty() ? View.INVISIBLE : View.VISIBLE);
        }
    }

    private LinearLayout row(Tile... tiles) {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPadding(0, dp(8), 0, 0);
        for (int i = 0; i < tiles.length; i++) {
            LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(0,
                    LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
            if (i > 0) {
                p.leftMargin = dp(8);
            }
            row.addView(tiles[i].view, p);
        }
        return row;
    }

    private GradientDrawable rounded(int color) {
        GradientDrawable d = new GradientDrawable();
        d.setColor(color);
        d.setCornerRadius(dp(12));
        return d;
    }

    private static int useColor(float share) {
        if (Float.isNaN(share)) {
            return Color.WHITE;
        }
        return share >= 0.9f ? BAD : share >= 0.75f ? WARN : GOOD;
    }

    private static String percent(float share) {
        return Float.isNaN(share) ? "–" : Math.round(share * 100) + "%";
    }

    private static String ms(float v) {
        return Float.isNaN(v) ? "–" : fmt(v, 1) + " ms";
    }

    private static String fmt(float v, int decimals) {
        if (Float.isNaN(v)) {
            return "–";
        }
        return String.format(Locale.US, "%." + decimals + "f", v);
    }

    private TextView text(String value, float sizeSp, int color, boolean bold) {
        TextView view = new TextView(this);
        view.setText(value);
        view.setTextSize(sizeSp);
        view.setTextColor(color);
        if (bold) {
            view.setTypeface(Typeface.DEFAULT_BOLD);
        }
        view.setPadding(0, dp(2), 0, dp(2));
        return view;
    }

    private int dp(int value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }
}
