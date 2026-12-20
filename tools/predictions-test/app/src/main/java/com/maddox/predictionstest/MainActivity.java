package com.maddox.predictionstest;

import android.app.Activity;
import android.content.SharedPreferences;
import android.graphics.Color;
import android.graphics.Typeface;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.view.InputDevice;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.SeekBar;
import android.widget.TextView;

/**
 * Test for the "keep an app open above your head while you play" idea.
 *
 * It opens as a normal Quest panel with a prediction slider, and a live readout of what the app
 * can actually see while a game runs: whether it stays running, whether it has the controllers,
 * how many controller events reach it, and which input devices Android shows it.
 */
public class MainActivity extends Activity {
    private static final int MAX_PREDICTION_MS = 150;
    private static final int ACCENT = Color.rgb(0x46, 0xDE, 0xC6);
    private static final int MUTED = Color.rgb(0x9A, 0xA4, 0xAE);

    private final Handler handler = new Handler(Looper.getMainLooper());

    private SharedPreferences prefs;
    private TextView predictionLabel;
    private TextView status;
    private PredictionPad pad;

    private long startedAt;
    private boolean focused;
    private boolean visible;
    private int timesGameTookOver;
    private long backgroundSince = -1;
    private long backgroundTotalMs;
    private int eventsThisSecond;
    private int eventsLastSecond;
    private int ticksWhileInBackground;

    private final Runnable tick = new Runnable() {
        @Override
        public void run() {
            eventsLastSecond = eventsThisSecond;
            eventsThisSecond = 0;
            if (!focused) {
                ticksWhileInBackground++;
            }
            updateStatus();
            handler.postDelayed(this, 1000);
        }
    };

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        prefs = getSharedPreferences("settings", MODE_PRIVATE);
        startedAt = SystemClock.elapsedRealtime();

        LinearLayout column = new LinearLayout(this);
        column.setOrientation(LinearLayout.VERTICAL);
        int padding = dp(24);
        column.setPadding(padding, padding, padding, padding);
        column.setBackgroundColor(Color.rgb(0x10, 0x14, 0x18));

        column.addView(text("Maddox Predictions (test)", 26, ACCENT, true));
        column.addView(text(
                "How to test: first check predictions work in the box below. Then start "
                        + "Gorilla Tag, open this app on top of it, push the panel above your head "
                        + "and play with the slider at 150 ms. Check whether your hands in the "
                        + "game lead ahead like the teal dot does.",
                16, Color.WHITE, false));

        predictionLabel = text("", 20, Color.WHITE, true);
        predictionLabel.setPadding(0, dp(20), 0, dp(6));
        column.addView(predictionLabel);

        SeekBar slider = new SeekBar(this);
        slider.setMax(MAX_PREDICTION_MS);
        slider.setProgress(prefs.getInt("prediction_ms", 40));
        slider.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
            @Override
            public void onProgressChanged(SeekBar bar, int value, boolean fromUser) {
                prefs.edit().putInt("prediction_ms", value).apply();
                showPrediction(value);
            }

            @Override
            public void onStartTrackingTouch(SeekBar bar) {
            }

            @Override
            public void onStopTrackingTouch(SeekBar bar) {
            }
        });
        column.addView(slider);

        TextView padHeading = text("Predictions inside this app", 20, ACCENT, true);
        padHeading.setPadding(0, dp(20), 0, dp(6));
        column.addView(padHeading);
        pad = new PredictionPad(this);
        column.addView(pad, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, dp(240)));
        showPrediction(slider.getProgress());

        TextView heading = text("What this app can actually reach (live)", 20, ACCENT, true);
        heading.setPadding(0, dp(24), 0, dp(6));
        column.addView(heading);

        status = text("", 16, Color.WHITE, false);
        status.setTypeface(Typeface.MONOSPACE);
        column.addView(status);

        TextView note = text(
                "Reading it: if \"controller events\" stays at 0 while you play, the game's "
                        + "controllers never reach this app, so the predictions in the box can't "
                        + "reach the game either. If your hands in Gorilla Tag lead ahead like "
                        + "the teal dot, or feel different in any way, tell Claude exactly what "
                        + "changed.",
                14, MUTED, false);
        note.setPadding(0, dp(20), 0, 0);
        column.addView(note);

        ScrollView scroll = new ScrollView(this);
        scroll.addView(column);
        setContentView(scroll);

        handler.post(tick);
    }

    @Override
    protected void onResume() {
        super.onResume();
        visible = true;
        updateStatus();
    }

    @Override
    protected void onPause() {
        super.onPause();
        visible = false;
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        long now = SystemClock.elapsedRealtime();
        if (hasFocus && backgroundSince >= 0) {
            backgroundTotalMs += now - backgroundSince;
            backgroundSince = -1;
        } else if (!hasFocus && focused) {
            timesGameTookOver++;
            backgroundSince = now;
        }
        focused = hasFocus;
        updateStatus();
    }

    @Override
    public boolean dispatchGenericMotionEvent(MotionEvent event) {
        eventsThisSecond++;
        return super.dispatchGenericMotionEvent(event);
    }

    @Override
    public boolean dispatchTouchEvent(MotionEvent event) {
        eventsThisSecond++;
        return super.dispatchTouchEvent(event);
    }

    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        eventsThisSecond++;
        return super.dispatchKeyEvent(event);
    }

    @Override
    protected void onDestroy() {
        handler.removeCallbacks(tick);
        super.onDestroy();
    }

    private void showPrediction(int ms) {
        predictionLabel.setText("Prediction: " + ms + " ms");
        if (pad != null) {
            pad.setPredictionMs(ms);
        }
    }

    private void updateStatus() {
        if (status == null) {
            return;
        }
        long now = SystemClock.elapsedRealtime();
        long background = backgroundTotalMs + (backgroundSince >= 0 ? now - backgroundSince : 0);

        StringBuilder s = new StringBuilder();
        s.append("Running for:          ").append(duration(now - startedAt)).append('\n');
        s.append("Controllers are on:   ")
                .append(focused ? "this app (you're pointing at it)" : "something else (your game)")
                .append('\n');
        s.append("Panel showing:        ").append(visible ? "yes" : "no (paused by the Quest)")
                .append('\n');
        s.append("Times game took over: ").append(timesGameTookOver).append('\n');
        s.append("Time game had control:").append(' ').append(duration(background)).append('\n');
        s.append("Still ticking then:   ").append(ticksWhileInBackground > 0 ? "yes" : "not yet seen")
                .append('\n');
        s.append("Controller events this app got (last second): ").append(eventsLastSecond)
                .append("\n\n");
        s.append("Input devices Android shows this app:\n");
        int[] ids = InputDevice.getDeviceIds();
        if (ids.length == 0) {
            s.append("  (none)\n");
        }
        for (int id : ids) {
            InputDevice device = InputDevice.getDevice(id);
            if (device == null) {
                continue;
            }
            s.append("  • ").append(device.getName());
            if (device.isVirtual()) {
                s.append(" (virtual)");
            }
            s.append(" — ").append(sources(device.getSources())).append('\n');
        }
        status.setText(s.toString());
    }

    private static String sources(int sources) {
        StringBuilder s = new StringBuilder();
        append(s, sources, InputDevice.SOURCE_GAMEPAD, "gamepad");
        append(s, sources, InputDevice.SOURCE_JOYSTICK, "joystick");
        append(s, sources, InputDevice.SOURCE_TOUCHSCREEN, "touch");
        append(s, sources, InputDevice.SOURCE_MOUSE, "pointer");
        append(s, sources, InputDevice.SOURCE_KEYBOARD, "buttons");
        append(s, sources, InputDevice.SOURCE_DPAD, "d-pad");
        append(s, sources, InputDevice.SOURCE_SENSOR, "sensor");
        if (s.length() == 0) {
            s.append("other (0x").append(Integer.toHexString(sources)).append(')');
        }
        return s.toString();
    }

    private static void append(StringBuilder s, int sources, int source, String name) {
        if ((sources & source) == source) {
            if (s.length() > 0) {
                s.append(", ");
            }
            s.append(name);
        }
    }

    private static String duration(long ms) {
        long seconds = ms / 1000;
        return seconds >= 60 ? (seconds / 60) + "m " + (seconds % 60) + "s" : seconds + "s";
    }

    private TextView text(String value, float sizeSp, int color, boolean bold) {
        TextView view = new TextView(this);
        view.setText(value);
        view.setTextSize(sizeSp);
        view.setTextColor(color);
        if (bold) {
            view.setTypeface(Typeface.DEFAULT_BOLD);
        }
        view.setPadding(0, dp(4), 0, dp(4));
        return view;
    }

    private int dp(int value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }
}
