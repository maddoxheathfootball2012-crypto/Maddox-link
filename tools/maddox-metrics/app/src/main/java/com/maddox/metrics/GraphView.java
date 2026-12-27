package com.maddox.metrics;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import android.view.View;

/** Last two minutes of frame rate and prediction time, one point per second. */
final class GraphView extends View {
    static final int SECONDS = 120;
    static final int FPS_COLOR = Color.rgb(0x46, 0xDE, 0xC6);
    static final int PRED_COLOR = Color.rgb(0xF5, 0xB4, 0x2A);

    private final float[] fps = new float[SECONDS];
    private final float[] pred = new float[SECONDS];
    private final float[] refresh = new float[SECONDS];
    private int count;
    private int head; // index of the next write

    private final Paint background = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint grid = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint fpsLine = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint predLine = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint label = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final RectF bounds = new RectF();
    private final Path path = new Path();
    private final float density;

    GraphView(Context context) {
        super(context);
        density = context.getResources().getDisplayMetrics().density;
        background.setColor(Color.rgb(0x1C, 0x22, 0x28));
        grid.setColor(Color.rgb(0x33, 0x3B, 0x44));
        grid.setStrokeWidth(density);
        fpsLine.setColor(FPS_COLOR);
        fpsLine.setStyle(Paint.Style.STROKE);
        fpsLine.setStrokeWidth(2.5f * density);
        fpsLine.setStrokeJoin(Paint.Join.ROUND);
        predLine.set(fpsLine);
        predLine.setColor(PRED_COLOR);
        label.setColor(Color.rgb(0x9A, 0xA4, 0xAE));
        label.setTextSize(12 * density);
    }

    void add(float framesPerSecond, float refreshRate, float predictionMs) {
        fps[head] = framesPerSecond;
        refresh[head] = refreshRate;
        pred[head] = predictionMs;
        head = (head + 1) % SECONDS;
        count = Math.min(count + 1, SECONDS);
        invalidate();
    }

    private float at(float[] values, int i) {
        // i = 0 is the oldest point
        return values[(head - count + i + SECONDS) % SECONDS];
    }

    @Override
    protected void onDraw(Canvas canvas) {
        float corner = 12 * density;
        bounds.set(0, 0, getWidth(), getHeight());
        canvas.drawRoundRect(bounds, corner, corner, background);

        float left = 12 * density;
        float right = getWidth() - 12 * density;
        float top = 26 * density;
        float bottom = getHeight() - 10 * density;
        for (int i = 0; i <= 4; i++) {
            float y = top + (bottom - top) * i / 4f;
            canvas.drawLine(left, y, right, y, grid);
        }

        // Scales: frame rate up to the display's refresh rate, prediction up to at least 100 ms
        float fpsMax = 72f;
        float predMax = 100f;
        for (int i = 0; i < count; i++) {
            fpsMax = Math.max(fpsMax, finite(at(refresh, i), 0f));
            fpsMax = Math.max(fpsMax, finite(at(fps, i), 0f));
            predMax = Math.max(predMax, finite(at(pred, i), 0f) * 1.1f);
        }

        label.setColor(FPS_COLOR);
        canvas.drawText("FPS (0–" + Math.round(fpsMax) + ")", left, 17 * density, label);
        label.setColor(PRED_COLOR);
        String predText = "PRED ms (0–" + Math.round(predMax) + ")";
        canvas.drawText(predText, right - label.measureText(predText), 17 * density, label);

        if (count < 2) {
            label.setColor(Color.rgb(0x9A, 0xA4, 0xAE));
            String wait = "Waiting for stats from a running VR app…";
            canvas.drawText(wait, (getWidth() - label.measureText(wait)) / 2f,
                    (top + bottom) / 2f, label);
            return;
        }

        drawSeries(canvas, fps, fpsMax, left, right, top, bottom, fpsLine);
        drawSeries(canvas, pred, predMax, left, right, top, bottom, predLine);
    }

    private void drawSeries(Canvas canvas, float[] values, float max, float left, float right,
                            float top, float bottom, Paint paint) {
        path.reset();
        boolean penDown = false;
        float step = (right - left) / (SECONDS - 1);
        int offset = SECONDS - count; // newest point sits on the right edge
        for (int i = 0; i < count; i++) {
            float v = at(values, i);
            if (Float.isNaN(v)) {
                penDown = false;
                continue;
            }
            float x = left + (offset + i) * step;
            float y = bottom - (bottom - top) * Math.min(1f, Math.max(0f, v / max));
            if (penDown) {
                path.lineTo(x, y);
            } else {
                path.moveTo(x, y);
                penDown = true;
            }
        }
        canvas.drawPath(path, paint);
    }

    private static float finite(float v, float fallback) {
        return Float.isNaN(v) || Float.isInfinite(v) ? fallback : v;
    }
}
