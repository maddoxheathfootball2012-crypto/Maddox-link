package com.maddox.metrics;

import android.Manifest;
import android.app.Activity;
import android.content.pm.PackageManager;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.Locale;

/**
 * Maddox Metrics: a panel you keep open over a game that shows the Quest's FPS and PRED live,
 * from the same performance log OVR Metrics Tool reads.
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
    private TextView fpsValue, fpsSub, predValue;
    private GraphView graph;
    private long lastStatsAt = -1;

    private final Runnable statusTick = new Runnable() {
        @Override
        public void run() {
            updateStatus();
            handler.postDelayed(this, 1000);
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

        column.addView(text("Maddox Metrics", 22, ACCENT, true));
        status = text("", 13, MUTED, false);
        column.addView(status);

        setupCard = buildSetupCard();
        column.addView(setupCard);

        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setPadding(0, dp(10), 0, 0);

        LinearLayout fpsCard = card("FPS");
        fpsValue = text("–", 72, Color.WHITE, true);
        fpsCard.addView(fpsValue);
        fpsSub = text("", 14, MUTED, false);
        fpsCard.addView(fpsSub);

        LinearLayout predCard = card("PRED");
        predValue = text("–", 72, Color.WHITE, true);
        predCard.addView(predValue);
        predCard.addView(text("preds", 14, MUTED, false));

        LinearLayout.LayoutParams left = new LinearLayout.LayoutParams(0,
                LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        LinearLayout.LayoutParams right = new LinearLayout.LayoutParams(0,
                LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        right.leftMargin = dp(10);
        row.addView(fpsCard, left);
        row.addView(predCard, right);
        column.addView(row);

        graph = new GraphView(this);
        LinearLayout.LayoutParams graphParams = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, dp(180));
        graphParams.topMargin = dp(10);
        column.addView(graph, graphParams);

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(BG);
        scroll.addView(column);
        setContentView(scroll);

        reader = new LogReader(this);
        reader.start();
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
        super.onDestroy();
    }

    @Override
    public void onStats(StatsLine s, String raw) {
        lastStatsAt = SystemClock.elapsedRealtime();

        float fps = s.fps();
        float refresh = s.refreshRate();
        float share = Float.isNaN(refresh) || refresh <= 0 ? Float.NaN : fps / refresh;
        fpsValue.setText(whole(fps));
        fpsValue.setTextColor(Float.isNaN(share) ? Color.WHITE
                : share >= 0.95f ? GOOD : share >= 0.8f ? WARN : BAD);
        fpsSub.setText(Float.isNaN(refresh) ? "" : "of " + whole(refresh) + " Hz");

        predValue.setText(whole(s.predictionMs()));

        graph.add(fps, refresh, s.predictionMs());
        updateStatus();
    }

    private boolean canReadLogs() {
        return checkSelfPermission(Manifest.permission.READ_LOGS) == PackageManager.PERMISSION_GRANTED;
    }

    private void updateStatus() {
        boolean allowed = canReadLogs();
        setupCard.setVisibility(allowed ? View.GONE : View.VISIBLE);
        if (!allowed) {
            status.setText("One-time setup needed (see below).");
        } else if (lastStatsAt < 0) {
            status.setText("Waiting… Start a VR game. If the Quest asks whether Maddox Metrics may "
                    + "read device logs, choose Allow.");
        } else {
            long age = (SystemClock.elapsedRealtime() - lastStatsAt) / 1000;
            status.setText(age <= 2 ? "Live" : "No new numbers for " + age + " s (is a VR game running?)");
        }
    }

    private View buildSetupCard() {
        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setPadding(dp(16), dp(14), dp(16), dp(14));
        card.setBackground(rounded(Color.rgb(0x2A, 0x22, 0x10)));
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        params.topMargin = dp(10);
        card.setLayoutParams(params);

        card.addView(text("One-time setup (needs your PC once)", 17, WARN, true));
        card.addView(text(
                "1. Plug your Quest into your PC and open SideQuest.\n"
                        + "2. Click the ADB command button (wrench icon), choose Custom command "
                        + "and paste:",
                14, Color.WHITE, false));
        TextView command = text(GRANT_COMMAND, 14, ACCENT, false);
        command.setTypeface(Typeface.MONOSPACE);
        command.setTextIsSelectable(true);
        command.setPadding(0, dp(6), 0, dp(6));
        card.addView(command);
        card.addView(text("3. Close Maddox Metrics and open it again. You only do this once.",
                14, Color.WHITE, false));
        return card;
    }

    private LinearLayout card(String name) {
        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setGravity(Gravity.CENTER_HORIZONTAL);
        card.setPadding(dp(14), dp(12), dp(14), dp(12));
        card.setBackground(rounded(CARD));
        card.addView(text(name, 16, MUTED, true));
        return card;
    }

    private GradientDrawable rounded(int color) {
        GradientDrawable d = new GradientDrawable();
        d.setColor(color);
        d.setCornerRadius(dp(14));
        return d;
    }

    private static String whole(float v) {
        return Float.isNaN(v) ? "–" : String.format(Locale.US, "%.0f", v);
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
