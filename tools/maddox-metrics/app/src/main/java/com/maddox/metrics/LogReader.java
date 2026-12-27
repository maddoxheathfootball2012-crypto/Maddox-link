package com.maddox.metrics;

import android.os.Handler;
import android.os.Looper;

import java.io.BufferedReader;
import java.io.InputStreamReader;

/**
 * Follows the Quest's performance log lines ("VrApi" tag, one per second while a VR app runs)
 * on a background thread and hands each parsed line to the UI thread.
 */
final class LogReader {
    interface Listener {
        void onStats(StatsLine stats, String rawLine);
    }

    private final Handler main = new Handler(Looper.getMainLooper());
    private final Listener listener;
    private volatile boolean running;
    private volatile Process process;
    private Thread thread;

    LogReader(Listener listener) {
        this.listener = listener;
    }

    void start() {
        if (running) {
            return;
        }
        running = true;
        thread = new Thread(this::loop, "maddox-metrics-log");
        thread.setDaemon(true);
        thread.start();
    }

    void stop() {
        running = false;
        Process current = process;
        if (current != null) {
            current.destroy();
        }
        if (thread != null) {
            thread.interrupt();
        }
    }

    private void loop() {
        while (running) {
            try {
                // -T 1: start at the newest line instead of replaying the whole log
                process = Runtime.getRuntime().exec(
                        new String[] {"logcat", "-v", "raw", "-T", "1", "-s", "VrApi:*"});
                try (BufferedReader reader = new BufferedReader(
                        new InputStreamReader(process.getInputStream()))) {
                    String line;
                    while (running && (line = reader.readLine()) != null) {
                        StatsLine stats = StatsLine.parse(line);
                        if (stats != null) {
                            final String raw = line;
                            main.post(() -> listener.onStats(stats, raw));
                        }
                    }
                }
            } catch (Exception ignored) {
                // logcat ended or couldn't start; try again shortly
            } finally {
                Process current = process;
                if (current != null) {
                    current.destroy();
                }
            }
            try {
                Thread.sleep(2000);
            } catch (InterruptedException e) {
                return;
            }
        }
    }
}
